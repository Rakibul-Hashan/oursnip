//! Records the screen, part of it, or one window to an MP4 file (Windows only).
//!
//! Pipeline:
//! - Windows.Graphics.Capture (via `windows-capture`) delivers frames of a
//!   monitor or of a single window. A window keeps recording while it is
//!   covered by other windows (but not while minimized: Windows stops drawing it).
//! - Each frame is copied 1:1 into one shared canvas. It is only resampled when
//!   a smaller output resolution was chosen (or a window grows mid-recording).
//! - A clock thread sends the canvas to the encoder at a constant frame rate,
//!   so a still screen still produces frames and pausing simply stops the clock.
//! - System sound (WASAPI loopback) and the microphone are mixed to
//!   48 kHz stereo and sent alongside.
//! - Encoding (crate `oursnip-media`) uses Windows' own Media Foundation encoders
//!   at constant quality: the graphics card when it has one, else the processor.
//!   The simpler WinRT transcoder is kept as a last resort.

use crate::{
    effects::{click_sound, Effects, Look, Pixels, Snapshot, View},
    input::Watcher,
    output,
    record::{Job, Outcome, Region},
};
use fast_image_resize::{
    images::{Image, ImageRef},
    FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer,
};
use std::{
    collections::VecDeque,
    fs,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use windows_capture::{
    capture::{Context, GraphicsCaptureApiHandler},
    encoder::{
        AudioSettingsBuilder, ContainerSettingsBuilder, VideoEncoder, VideoSettingsBuilder, VideoSettingsSubType,
    },
    frame::Frame,
    graphics_capture_api::InternalCaptureControl,
    monitor::Monitor,
    settings::{
        ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings, MinimumUpdateIntervalSettings,
        SecondaryWindowSettings, Settings as CaptureSettings,
    },
    window::Window,
};

use crate::video_math::{
    blit, fit_area, flip_rows, layout, output_size, plan, resolution_of, Converter, Layout, Plan, AUDIO_RATE,
};
use oursnip_media::{EncoderConfig, Mp4Encoder};

const HNS_PER_SEC: i64 = 10_000_000; // Media Foundation time unit: 100 ns

// ---------------------------------------------------------------- the canvas --

/// The picture sent to the encoder (top-down BGRA) and what is needed to draw it.
struct Canvas {
    px: Vec<u8>,
    resizer: Resizer,
    scaled: Vec<u8>,
    last: Layout,
}

/// Area recordings keep the last whole screen, so that moving the area gives a
/// new picture at once, even when nothing on the screen changes.
#[derive(Default)]
struct Screen {
    px: Vec<u8>,
    w: u32,
    h: u32,
}

struct Shared {
    /// Target resolution setting, applied to the size of the first real frame.
    /// (Window APIs report sizes that include invisible borders, so planning
    /// from those made every frame of a window slightly resampled and soft.)
    resolution: String,
    /// (source size, canvas size), known once the first frame is in.
    size: OnceLock<((u32, u32), (u32, u32))>,
    canvas: Mutex<Canvas>,
    /// Bumped with every new picture; an unchanged one is not converted again.
    version: AtomicU64,
    /// Part of the screen to record; None = everything (screen or window).
    area: Option<Mutex<Region>>,
    /// Size of the screen that `area` was chosen on.
    chosen_on: (u32, u32),
    screen: Mutex<Screen>,
    has_frame: AtomicBool,
    closed: AtomicBool,
    /// With effects the canvas is drawn by the clock thread (`render`) from the
    /// last screen, because it changes without the screen changing.
    effects: bool,
    /// Counts screens, for `effects`.
    screens: AtomicU64,
}

impl Shared {
    fn new(resolution: &str, area: Option<Region>, chosen_on: (u32, u32), effects: bool) -> Self {
        Self {
            resolution: resolution.to_string(),
            size: OnceLock::new(),
            canvas: Mutex::new(Canvas {
                px: Vec::new(),
                resizer: Resizer::new(),
                scaled: Vec::new(),
                last: Layout::default(),
            }),
            version: AtomicU64::new(0),
            area: area.map(Mutex::new),
            chosen_on,
            screen: Mutex::new(Screen::default()),
            has_frame: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            effects,
            screens: AtomicU64::new(0),
        }
    }

    /// Draw `src` (`fw`×`fh`, no padding), or just `area` of it, on the canvas.
    /// `view` enlarges a part of that area to fill it. Returns the picture's place.
    fn compose(&self, src: &[u8], fw: u32, fh: u32, area: Option<Region>, view: Option<View>) -> Result<Layout, String> {
        let (x, y, sw, sh) = match area {
            Some(r) => {
                let (x, y, w, h) = fit_area((r.x, r.y, r.w, r.h), self.chosen_on, (fw, fh));
                let (x, y) = (x.min(fw.saturating_sub(1)), y.min(fh.saturating_sub(1)));
                (x, y, w.min(fw - x), h.min(fh - y))
            }
            None => (0, 0, fw, fh),
        };
        if sw == 0 || sh == 0 {
            return Err("empty frame".into());
        }
        let (_, (cw, ch)) = *self.size.get_or_init(|| ((sw, sh), output_size(sw, sh, &self.resolution)));
        let place = layout(sw, sh, cw, ch);
        let (vx, vy, vw, vh) = view.unwrap_or((0.0, 0.0, f64::from(sw), f64::from(sh)));
        // Rounding must never reach outside the picture.
        let (vw, vh) = (vw.min(f64::from(sw) - vx), vh.min(f64::from(sh) - vy));

        let mut guard = self.canvas.lock().unwrap();
        let c = &mut *guard;
        if place != c.last {
            // First frame, or the window changed shape: start from black.
            c.px.clear();
            c.px.resize(cw as usize * ch as usize * 4, 0);
            c.last = place;
        }
        if place.scaled || view.is_some() {
            c.scaled.resize(place.w as usize * place.h as usize * 4, 0);
            let from = ImageRef::new(fw, fh, src, PixelType::U8x4).map_err(|e| e.to_string())?;
            let mut to =
                Image::from_slice_u8(place.w, place.h, &mut c.scaled, PixelType::U8x4).map_err(|e| e.to_string())?;
            // Lanczos keeps small text readable where bilinear smears it.
            let options = ResizeOptions::new()
                .resize_alg(ResizeAlg::Convolution(if view.is_some() {
                    FilterType::CatmullRom // moving picture: speed matters
                } else {
                    FilterType::Lanczos3
                }))
                .crop(f64::from(x) + vx, f64::from(y) + vy, vw, vh)
                .use_alpha(false);
            c.resizer.resize(&from, &mut to, &options).map_err(|e| e.to_string())?;
            blit(&mut c.px, cw, &c.scaled, place.w, (0, 0), place);
        } else {
            blit(&mut c.px, cw, src, fw, (x, y), place);
        }
        drop(guard);
        self.version.fetch_add(1, Ordering::SeqCst);
        self.has_frame.store(true, Ordering::SeqCst);
        Ok(place)
    }

    /// Size of the recorded part in screen pixels.
    fn picture_size(&self) -> (f64, f64) {
        let screen = self.screen.lock().unwrap();
        match &self.area {
            Some(a) => {
                let r = a.lock().unwrap();
                let (_, _, w, h) = fit_area((r.x, r.y, r.w, r.h), self.chosen_on, (screen.w, screen.h));
                (f64::from(w), f64::from(h))
            }
            None => (f64::from(screen.w), f64::from(screen.h)),
        }
    }

    /// Draw the last screen with zoom and effects.
    fn render(&self, fx: &Effects, input: &Snapshot, now: Instant) -> Result<(), String> {
        let size = self.picture_size();
        let view = fx.view(size);
        let place = {
            let screen = self.screen.lock().unwrap();
            let area = self.area.as_ref().map(|a| *a.lock().unwrap());
            self.compose(&screen.px, screen.w, screen.h, area, view)?
        };
        let (_, (w, h)) = *self.size.get().ok_or("no size")?;
        let mut canvas = self.canvas.lock().unwrap();
        let to = (f64::from(place.x), f64::from(place.y), f64::from(place.w), f64::from(place.h));
        let shown = view.unwrap_or((0.0, 0.0, size.0, size.1));
        fx.paint(&mut Pixels { px: &mut canvas.px, w, h, bgra: true }, input, shown, to, now);
        Ok(())
    }

    /// Follow the area when the user drags it while recording.
    fn follow(&self, now: Region) {
        let Some(area) = &self.area else { return };
        {
            let mut r = area.lock().unwrap();
            if (r.x, r.y) == (now.x, now.y) {
                return;
            }
            (r.x, r.y) = (now.x, now.y);
        }
        if self.effects {
            self.screens.fetch_add(1, Ordering::SeqCst);
            return;
        }
        let screen = self.screen.lock().unwrap();
        if screen.w > 0 {
            let _ = self.compose(&screen.px, screen.w, screen.h, Some(now), None);
        }
    }
}

/// Receives frames from Windows.Graphics.Capture.
struct Grabber {
    shared: Arc<Shared>,
    unpadded: Vec<u8>,
}

impl GraphicsCaptureApiHandler for Grabber {
    type Flags = Arc<Shared>;
    type Error = String;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self { shared: ctx.flags, unpadded: Vec::new() })
    }

    fn on_frame_arrived(&mut self, frame: &mut Frame, _control: InternalCaptureControl) -> Result<(), Self::Error> {
        // A bad frame (e.g. mid-resize) is skipped; the previous one stays on screen.
        if let Err(e) = self.take(frame) {
            log::debug!("video frame skipped: {e}");
        }
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        self.shared.closed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

impl Grabber {
    fn take(&mut self, frame: &mut Frame) -> Result<(), String> {
        let mut buffer = frame.buffer().map_err(|e| e.to_string())?;
        let (w, h) = (buffer.width(), buffer.height());
        let src: &[u8] = if buffer.has_padding() {
            buffer.as_nopadding_buffer(&mut self.unpadded)
        } else {
            buffer.as_raw_buffer()
        };
        if self.shared.area.is_none() && !self.shared.effects {
            return self.shared.compose(src, w, h, None, None).map(drop);
        }
        let mut screen = self.shared.screen.lock().unwrap();
        screen.px.clear();
        screen.px.extend_from_slice(src);
        (screen.w, screen.h) = (w, h);
        self.shared.screens.fetch_add(1, Ordering::SeqCst);
        // With effects only the first picture is drawn here: it sets the size.
        if self.shared.effects && self.shared.has_frame.load(Ordering::SeqCst) {
            return Ok(());
        }
        let area = self.shared.area.as_ref().map(|a| *a.lock().unwrap());
        self.shared.compose(&screen.px, w, h, area, None).map(drop)
    }
}

// --------------------------------------------------------------------- audio --

/// One audio source, already converted to 48 kHz stereo f32.
#[derive(Default)]
struct Track {
    samples: Mutex<VecDeque<f32>>,
}

impl Track {
    const MAX: usize = AUDIO_RATE as usize * 2; // keep at most 1 s buffered

    fn push(&self, stereo: &[f32]) {
        let mut q = self.samples.lock().unwrap();
        q.extend(stereo.iter().copied());
        let over = q.len().saturating_sub(Self::MAX);
        q.drain(..over);
    }

    fn clear(&self) {
        self.samples.lock().unwrap().clear();
    }
}

fn open_track(device: &cpal::Device, loopback: bool, track: Arc<Track>) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, StreamTrait};
    let supported = if loopback { device.default_output_config() } else { device.default_input_config() }
        .map_err(|e| e.to_string())?;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let err = |e: cpal::Error| log::warn!("audio stream: {e}");

    fn build<T>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        track: Arc<Track>,
        err: impl FnMut(cpal::Error) + Send + 'static,
    ) -> Result<cpal::Stream, cpal::Error>
    where
        T: cpal::SizedSample,
        f32: cpal::FromSample<T>,
    {
        use cpal::traits::DeviceTrait;
        let mut conv = Converter::new(config.channels, config.sample_rate);
        let mut floats: Vec<f32> = Vec::new();
        device.build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                floats.clear();
                floats.extend(data.iter().map(|s| <f32 as cpal::FromSample<T>>::from_sample_(*s)));
                track.push(conv.process(&floats));
            },
            err,
            None,
        )
    }

    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(device, config, track, err),
        cpal::SampleFormat::I16 => build::<i16>(device, config, track, err),
        cpal::SampleFormat::I32 => build::<i32>(device, config, track, err),
        cpal::SampleFormat::U8 => build::<u8>(device, config, track, err),
        other => return Err(format!("unsupported audio format {other}")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn device_name(device: &cpal::Device) -> Option<String> {
    use cpal::traits::DeviceTrait;
    device.description().ok().map(|d| d.name().trim().to_string())
}

fn find_microphone(host: &cpal::Host, name: &str) -> Option<cpal::Device> {
    use cpal::traits::HostTrait;
    if name.is_empty() {
        return None;
    }
    host.input_devices().ok()?.find(|d| device_name(d).as_deref() == Some(name))
}

pub fn microphones() -> Vec<String> {
    use cpal::traits::HostTrait;
    let mut names: Vec<String> = cpal::default_host()
        .input_devices()
        .map(|list| list.filter_map(|d| device_name(&d)).filter(|n| !n.is_empty()).collect())
        .unwrap_or_default();
    names.sort();
    names.dedup();
    names
}

/// Mixes the open tracks into 16-bit stereo PCM for the encoder.
struct Mixer {
    tracks: Vec<Arc<Track>>,
    _streams: Vec<cpal::Stream>,
    /// Problems opening a source, shown to the user after recording.
    pub notes: Vec<String>,
}

impl Mixer {
    /// `mic_name`: empty = the default microphone.
    fn open(system: bool, mic: bool, mic_name: &str) -> Self {
        use cpal::traits::HostTrait;
        let host = cpal::default_host();
        let mut mixer = Mixer { tracks: Vec::new(), _streams: Vec::new(), notes: Vec::new() };
        let mut add = |device: Option<cpal::Device>, loopback: bool, name: &str| {
            let Some(device) = device else {
                mixer.notes.push(format!("no {name} found"));
                return;
            };
            let track = Arc::new(Track::default());
            match open_track(&device, loopback, track.clone()) {
                Ok(stream) => {
                    mixer.tracks.push(track);
                    mixer._streams.push(stream);
                }
                Err(e) => mixer.notes.push(format!("{name}: {e}")),
            }
        };
        if system {
            // On WASAPI, opening an *output* device for input records what it plays.
            add(host.default_output_device(), true, "system sound");
        }
        if mic {
            let chosen = find_microphone(&host, mic_name);
            let missing = chosen.is_none() && !mic_name.is_empty();
            add(chosen.or_else(|| host.default_input_device()), false, "microphone");
            if missing {
                mixer.notes.push(format!("“{mic_name}” is not connected, so the default microphone was used"));
            }
        }
        mixer
    }

    /// A source filled by the app itself.
    fn add_track(&mut self) -> Arc<Track> {
        let track = Arc::new(Track::default());
        self.tracks.push(track.clone());
        track
    }

    fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    fn clear(&self) {
        self.tracks.iter().for_each(|t| t.clear());
    }

    /// `frames` stereo frames as little-endian i16 bytes. Missing input is silence
    /// (loopback delivers nothing while nothing plays).
    fn take(&self, frames: usize, out: &mut Vec<u8>) {
        let n = frames * 2;
        let mut mix = vec![0.0f32; n];
        for track in &self.tracks {
            let mut q = track.samples.lock().unwrap();
            let have = q.len().min(n);
            for (m, s) in mix.iter_mut().zip(q.drain(..have)) {
                *m += s;
            }
            // Device clocks drift from ours: never let a track lag more than 0.25 s.
            // (Kept even, so left and right never swap.)
            let excess = q.len().saturating_sub(AUDIO_RATE as usize / 2) & !1;
            q.drain(..excess);
        }
        out.clear();
        out.reserve(n * 2);
        for s in mix {
            let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
}

// ------------------------------------------------------------------- encoder --

enum Encoder {
    Main(Box<Mp4Encoder>),
    /// WinRT transcoder: always works, but decides on the quality by itself.
    Basic(Box<VideoEncoder>, Vec<u8>),
}

impl Encoder {
    /// Best first: HEVC (if asked for), H.264, then the basic encoder.
    /// Also returns whether HEVC had to be given up.
    fn open(plan: &Plan, path: &Path) -> Result<(Self, bool), String> {
        let cfg = |hevc| EncoderConfig {
            width: plan.width,
            height: plan.height,
            fps: plan.fps,
            qp: plan.qp,
            video_bps: plan.video_bps,
            audio_bps: plan.audio_bps,
            hevc,
        };
        for hevc in [true, false] {
            if hevc && !plan.hevc {
                continue;
            }
            match Mp4Encoder::new(path, cfg(hevc)) {
                Ok(e) => {
                    log::info!("video encoder: {} (hevc: {hevc})", e.describe());
                    return Ok((Encoder::Main(Box::new(e)), plan.hevc && !hevc));
                }
                Err(e) => log::warn!("encoder (hevc: {hevc}): {e}"),
            }
        }
        Ok((Self::basic(plan, path)?, plan.hevc))
    }

    fn basic(plan: &Plan, path: &Path) -> Result<Self, String> {
        let _ = fs::remove_file(path);
        let video = VideoSettingsBuilder::new(plan.width, plan.height)
            .sub_type(VideoSettingsSubType::H264)
            .bitrate(plan.video_bps)
            .frame_rate(plan.fps);
        let audio = if plan.audio_bps == 0 {
            AudioSettingsBuilder::default().disabled(true)
        } else {
            AudioSettingsBuilder::default()
                .bitrate(plan.audio_bps)
                .sample_rate(AUDIO_RATE)
                .channel_count(2)
                .bit_per_sample(16)
        };
        VideoEncoder::new(video, audio, ContainerSettingsBuilder::default(), path)
            .map(|e| Encoder::Basic(Box::new(e), Vec::new()))
            .map_err(|e| e.to_string())
    }

    /// Send the canvas as frame number `index`. `changed`: it differs from last time.
    fn video(&mut self, canvas: &Mutex<Canvas>, changed: bool, index: i64, plan: &Plan) -> Result<(), String> {
        match self {
            Encoder::Main(e) => {
                let guard = changed.then(|| canvas.lock().unwrap());
                e.video(guard.as_ref().map(|c| c.px.as_slice()), index as u64)
            }
            Encoder::Basic(e, flipped) => {
                if changed {
                    flip_rows(&canvas.lock().unwrap().px, plan.width, flipped);
                }
                e.send_frame_buffer(flipped, index * HNS_PER_SEC / i64::from(plan.fps)).map_err(|e| e.to_string())
            }
        }
    }

    fn audio(&mut self, pcm: &[u8]) -> Result<(), String> {
        match self {
            Encoder::Main(e) => e.audio(pcm),
            Encoder::Basic(e, _) => e.send_audio_buffer(pcm, 0).map_err(|e| e.to_string()),
        }
    }

    fn finish(self) -> Result<(), String> {
        match self {
            Encoder::Main(e) => e.finish(),
            Encoder::Basic(e, _) => e.finish().map_err(|e| e.to_string()),
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Encoder::Main(e) if e.is_hardware() => "GPU",
            Encoder::Main(_) => "CPU",
            Encoder::Basic(..) => "basic encoder",
        }
    }
}

enum Target {
    Monitor(Monitor),
    Window(Window),
}

fn monitor_at(x: i32, y: i32) -> Result<Monitor, String> {
    use windows::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST},
    };
    let handle = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    if handle.is_invalid() {
        return Err("Monitor not found".into());
    }
    Ok(Monitor::from_raw_hmonitor(handle.0))
}

fn start_capture(
    target: Target,
    shared: Arc<Shared>,
    fps: u32,
    cursor: bool,
) -> Result<windows_capture::capture::CaptureControl<Grabber, String>, String> {
    use windows_capture::graphics_capture_api::GraphicsCaptureApi as Api;
    // Windows 10 misses some of these settings, and asking for a missing one makes
    // the start fail: cursor needs 2004+, border and update interval Windows 11.
    // Without an interval Windows sends every change; the encoder keeps the frame rate.
    let has = |supported: Result<bool, _>| supported.unwrap_or(false);
    let interval = if has(Api::is_minimum_update_interval_supported()) {
        MinimumUpdateIntervalSettings::Custom(Duration::from_micros(1_000_000 / u64::from(fps)))
    } else {
        MinimumUpdateIntervalSettings::Default
    };
    let wanted_cursor = match (has(Api::is_cursor_settings_supported()), cursor) {
        (false, _) => CursorCaptureSettings::Default,
        (true, true) => CursorCaptureSettings::WithCursor,
        (true, false) => CursorCaptureSettings::WithoutCursor,
    };
    // If the system still refuses, try again with nothing but its defaults.
    let attempts = [
        (wanted_cursor, has(Api::is_border_settings_supported()), interval),
        (CursorCaptureSettings::Default, false, MinimumUpdateIntervalSettings::Default),
    ];
    let mut last_error = String::new();
    for (cursor, choose_border, interval) in attempts {
        let border = |preferred| if choose_border { preferred } else { DrawBorderSettings::Default };
        let result = match &target {
            // Our own red outline marks the area, so no yellow system border.
            Target::Monitor(m) => Grabber::start_free_threaded(CaptureSettings::new(
                *m,
                cursor,
                border(DrawBorderSettings::WithoutBorder),
                SecondaryWindowSettings::Default,
                interval,
                DirtyRegionSettings::Default,
                ColorFormat::Bgra8,
                shared.clone(),
            )),
            // For a window, the system border shows what is being recorded.
            Target::Window(w) => Grabber::start_free_threaded(CaptureSettings::new(
                *w,
                cursor,
                DrawBorderSettings::Default,
                SecondaryWindowSettings::Default,
                interval,
                DirtyRegionSettings::Default,
                ColorFormat::Bgra8,
                shared.clone(),
            )),
        };
        match result {
            Ok(control) => return Ok(control),
            Err(e) => {
                last_error = e.to_string();
                log::warn!("capture start failed ({last_error}); retrying with system defaults");
            }
        }
    }
    Err(format!("Could not start screen capture: {last_error}"))
}

/// Mouse position in physical screen pixels.
fn cursor_position() -> Option<(f64, f64)> {
    let mut p = windows::Win32::Foundation::POINT::default();
    // SAFETY: writes one POINT.
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&raw mut p) }.ok()?;
    Some((f64::from(p.x), f64::from(p.y)))
}

/// Turns screen coordinates into coordinates of the recorded picture.
fn picture_map(job: &Job, shared: &Shared) -> impl Fn(f64, f64) -> (f64, f64) {
    let (mut left, mut top, mut scale) = (0.0, 0.0, 1.0);
    if let Some(hwnd) = job.window {
        // The visible frame, without the invisible resize borders.
        let mut r = windows::Win32::Foundation::RECT::default();
        // SAFETY: writes one RECT; a closed window only makes it fail.
        let ok = unsafe {
            windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(
                windows::Win32::Foundation::HWND(hwnd as *mut std::ffi::c_void),
                windows::Win32::Graphics::Dwm::DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut r).cast(),
                size_of::<windows::Win32::Foundation::RECT>() as u32,
            )
        };
        if ok.is_ok() && r.right > r.left {
            (left, top) = (f64::from(r.left), f64::from(r.top));
            scale = shared.picture_size().0 / f64::from(r.right - r.left);
        }
    } else {
        let p = job.geom.position;
        let r = job.live_region();
        (left, top) = (f64::from(p.x) + f64::from(r.x), f64::from(p.y) + f64::from(r.y));
    }
    move |x, y| ((x - left) * scale, (y - top) * scale)
}

// ----------------------------------------------------------------------- run --

pub fn run(job: &Job) -> Result<Option<Outcome>, String> {
    // Media Foundation and WinRT need COM on this thread.
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
    }
    let s = &job.settings;

    let (target, title, area) = match job.window {
        Some(hwnd) => {
            let window = Window::from_raw_hwnd(hwnd as *mut std::ffi::c_void);
            if !window.is_valid() {
                return Err("That window is no longer open".into());
            }
            let title = window.title().unwrap_or_default();
            (Target::Window(window), Some(title), None)
        }
        None => {
            let r = job.region;
            let p = job.geom.position;
            let monitor = monitor_at(p.x + (job.geom.size.width / 2) as i32, p.y + (job.geom.size.height / 2) as i32)?;
            let full = r.x == 0 && r.y == 0 && r.w == job.geom.size.width && r.h == job.geom.size.height;
            (Target::Monitor(monitor), None, (!full).then(|| job.live_region()))
        }
    };

    let mut mixer = Mixer::open(s.video_system_audio, s.video_mic, &s.video_mic_device);

    let dir = s.resolved_video_dir(&job.app);
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let final_path = output::unique_path(&dir, &output::prefixed_name("Video", "mp4"));
    let part_path = final_path.with_extension("mp4.part");

    let look = Look::from_settings(s);
    let shared = Arc::new(Shared::new(
        resolution_of(s),
        area,
        (job.geom.size.width, job.geom.size.height),
        look.visible(),
    ));
    let control = start_capture(target, shared.clone(), u32::from(s.video_fps), s.video_show_cursor)?;

    // Wait for the first picture so the video does not start with black frames.
    let waited = Instant::now();
    while !shared.has_frame.load(Ordering::SeqCst) {
        if job.should_stop() || waited.elapsed() > Duration::from_secs(4) {
            let _ = control.stop();
            if job.cancelled() || job.should_stop() {
                return Ok(None);
            }
            return Err(if job.window.is_some() {
                "No picture from that window. Is it minimized?".into()
            } else {
                "No picture from the screen".into()
            });
        }
        std::thread::sleep(Duration::from_millis(15));
    }

    let watcher = Watcher::start(look);
    let mut effects = look.visible().then(|| Effects::new(look));
    let mut last_screen = 0u64;
    // Clicks are mixed in as one more sound source.
    let clicks = look.click_sound.then(|| (mixer.add_track(), click_sound()));

    let ((src_w, src_h), _) = *shared.size.get().ok_or("No picture size")?;
    let plan = plan(s, src_w, src_h, !mixer.is_empty());
    mixer.clear(); // sound from before the first picture

    let mut part_path = part_path;
    let (mut encoder, no_hevc) = match Encoder::open(&plan, &part_path) {
        Ok(opened) => opened,
        Err(e) => {
            let _ = control.stop();
            let _ = fs::remove_file(&part_path);
            return Err(format!("Could not start the video encoder: {e}"));
        }
    };
    if let Some(t) = &title {
        job.status("recording", t.clone());
    }

    let frame_dur = Duration::from_secs_f64(1.0 / f64::from(plan.fps));
    let started = Instant::now();
    let mut paused_total = Duration::ZERO;
    let mut paused_since: Option<Instant> = None;
    let mut last_index: i64 = -1;
    let mut frames_sent: u64 = 0;
    let mut audio_sent: u64 = 0; // stereo frames
    let mut last_version = 0u64;
    let mut pcm = Vec::new();
    let mut failure: Option<String> = None;
    let max_len = (s.video_max_minutes > 0).then(|| Duration::from_secs(u64::from(s.video_max_minutes) * 60));

    while !job.should_stop() && !shared.closed.load(Ordering::SeqCst) {
        if job.paused() {
            if paused_since.is_none() {
                paused_since = Some(Instant::now());
                job.status("paused", "");
            }
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        if let Some(since) = paused_since.take() {
            paused_total += since.elapsed();
            mixer.clear(); // drop sound captured while paused
            if let Some(w) = &watcher {
                w.take_clicks();
            }
            job.status("recording", title.clone().unwrap_or_default());
        }

        let recorded = started.elapsed().saturating_sub(paused_total);
        if max_len.is_some_and(|m| recorded >= m) {
            break; // auto-stop timer
        }
        let index = (recorded.as_secs_f64() * f64::from(plan.fps)).floor() as i64;
        if index <= last_index {
            let next = Duration::from_secs_f64((last_index + 1) as f64 / f64::from(plan.fps));
            std::thread::sleep(next.saturating_sub(recorded).min(frame_dur));
            continue;
        }
        last_index = index;
        shared.follow(job.live_region());

        if let (Some(watcher), Some((track, sound))) = (&watcher, &clicks) {
            for _ in 0..watcher.take_clicks() {
                track.push(sound);
            }
        }
        if let (Some(fx), Some(watcher)) = (&mut effects, &watcher) {
            let input = watcher.snapshot(cursor_position(), picture_map(job, &shared));
            let now = Instant::now();
            let screen = shared.screens.load(Ordering::SeqCst);
            let moved = fx.advance(&input, shared.picture_size(), now);
            if moved || screen != last_screen {
                last_screen = screen;
                if let Err(e) = shared.render(fx, &input, now) {
                    log::debug!("effects: {e}");
                }
            }
        }

        let version = shared.version.load(Ordering::SeqCst);
        let changed = version != last_version;
        last_version = version;
        let sent = encoder.video(&shared.canvas, changed, index, &plan);
        let sent = sent.and_then(|()| {
            if plan.audio_bps == 0 {
                return Ok(());
            }
            let due = (recorded.as_secs_f64() * f64::from(AUDIO_RATE)) as u64;
            let frames = due.saturating_sub(audio_sent) as usize;
            if frames == 0 {
                return Ok(());
            }
            mixer.take(frames, &mut pcm);
            audio_sent += frames as u64;
            encoder.audio(&pcm)
        });

        match sent {
            Ok(()) => frames_sent += 1,
            // An encoder that gives up right away: start over with the basic one.
            Err(e) if matches!(encoder, Encoder::Main(_)) && frames_sent < u64::from(plan.fps) * 3 => {
                log::warn!("encoder failed ({e}); using the basic one");
                // A fresh file, in case the failed encoder still holds the old one.
                let old = std::mem::replace(&mut part_path, final_path.with_extension("2.mp4.part"));
                encoder = match Encoder::basic(&plan, &part_path) {
                    Ok(next) => {
                        let _ = std::mem::replace(&mut encoder, next).finish();
                        let _ = fs::remove_file(&old);
                        last_version = 0;
                        encoder
                    }
                    Err(e) => {
                        let _ = control.stop();
                        let _ = fs::remove_file(&old);
                        let _ = fs::remove_file(&part_path);
                        return Err(format!("Video encoder failed: {e}"));
                    }
                };
                frames_sent = 0;
                audio_sent = 0;
                mixer.clear();
                // Restart the clock so timestamps begin at zero again.
                last_index = -1;
                paused_total = started.elapsed();
            }
            Err(e) => {
                failure = Some(e);
                break;
            }
        }
    }

    let _ = control.stop();
    drop(mixer);

    if job.cancelled() {
        let _ = encoder.finish();
        let _ = fs::remove_file(&part_path);
        return Ok(None);
    }
    job.status("processing", "Saving video…");
    let label = encoder.label();
    let finished = encoder.finish();
    if let Some(err) = failure.or(finished.err()) {
        let _ = fs::remove_file(&part_path);
        return Err(format!("Video encoder failed: {err}"));
    }
    if frames_sent == 0 {
        let _ = fs::remove_file(&part_path);
        return Err("Nothing was recorded".into());
    }
    fs::rename(&part_path, &final_path).map_err(|e| e.to_string())?;

    let size_mb = fs::metadata(&final_path).map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);
    let mut note = format!(" · {}×{} · {size_mb:.1} MB · {label}", plan.width, plan.height);
    if no_hevc {
        note.push_str(" · HEVC not supported here, used H.264");
    }
    if shared.closed.load(Ordering::SeqCst) && job.window.is_some() {
        note.push_str(" · window was closed");
    }
    Ok(Some(Outcome { path: final_path, note }))
}

// ------------------------------------------------------------------- windows --

/// A window the user can pick for recording.
#[derive(serde::Serialize)]
pub struct WindowInfo {
    pub id: isize,
    pub title: String,
    pub app: String,
}

/// Centre of a window in screen pixels (to find the monitor it is on).
pub fn window_center(id: isize) -> Option<(i32, i32)> {
    let window = Window::from_raw_hwnd(id as *mut std::ffi::c_void);
    if !window.is_valid() {
        return None;
    }
    let r = window.rect().ok()?;
    Some(((r.left + r.right) / 2, (r.top + r.bottom) / 2))
}

pub fn list_windows() -> Vec<WindowInfo> {
    let own = std::process::id();
    let mut list: Vec<WindowInfo> = Window::enumerate()
        .unwrap_or_default()
        .into_iter()
        .filter(|w| w.process_id().map(|p| p != own).unwrap_or(true))
        .filter_map(|w| {
            let title = w.title().ok()?.trim().to_string();
            if title.is_empty() {
                return None;
            }
            let app = w.process_name().unwrap_or_default().trim_end_matches(".exe").to_string();
            Some(WindowInfo { id: w.as_raw_hwnd() as isize, title, app })
        })
        .collect();
    list.sort_by(|a, b| a.app.to_lowercase().cmp(&b.app.to_lowercase()).then(a.title.cmp(&b.title)));
    list
}
