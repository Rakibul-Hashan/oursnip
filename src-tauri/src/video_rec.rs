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
//! - Encoding uses Windows' own Media Foundation encoders (hardware when the
//!   GPU has one): H.264, or HEVC for smaller files with fallback to H.264.

use crate::{
    output,
    record::{Job, Outcome},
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
        atomic::{AtomicBool, Ordering},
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

use crate::video_math::{blit_flipped, layout, output_size, plan, resolution_of, Converter, Layout, Plan, AUDIO_RATE};

const HNS_PER_SEC: i64 = 10_000_000; // Media Foundation time unit: 100 ns

// ---------------------------------------------------------------- the canvas --

/// Where the capture thread puts the newest picture (bottom-up BGRA, the
/// layout Media Foundation expects for raw RGB32 samples).
struct Shared {
    /// Target resolution setting, applied to the size of the first real frame.
    /// (Window APIs report sizes that include invisible borders, so planning
    /// from those made every frame of a window slightly resampled and soft.)
    resolution: String,
    /// (source size, canvas size), known once the first frame is in.
    size: OnceLock<((u32, u32), (u32, u32))>,
    canvas: Mutex<Vec<u8>>,
    has_frame: AtomicBool,
    closed: AtomicBool,
}

struct GrabberFlags {
    shared: Arc<Shared>,
    /// Part of the monitor to keep (x, y, w, h), or None for the whole item.
    crop: Option<(u32, u32, u32, u32)>,
}

/// Receives frames from Windows.Graphics.Capture.
struct Grabber {
    shared: Arc<Shared>,
    crop: Option<(u32, u32, u32, u32)>,
    resizer: Resizer,
    unpadded: Vec<u8>,
    scaled: Vec<u8>,
    last_layout: Layout,
}

impl GraphicsCaptureApiHandler for Grabber {
    type Flags = GrabberFlags;
    type Error = String;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self {
            shared: ctx.flags.shared,
            crop: ctx.flags.crop,
            resizer: Resizer::new(),
            unpadded: Vec::new(),
            scaled: Vec::new(),
            last_layout: Layout::default(),
        })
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
        let (fw, fh) = (frame.width(), frame.height());
        let mut buffer = match self.crop {
            Some((x, y, w, h)) => {
                let (x1, y1) = ((x + w).min(fw), (y + h).min(fh));
                frame.buffer_crop(x.min(x1.saturating_sub(1)), y.min(y1.saturating_sub(1)), x1, y1)
            }
            None => frame.buffer(),
        }
        .map_err(|e| e.to_string())?;
        let (sw, sh) = (buffer.width(), buffer.height());
        if sw == 0 || sh == 0 {
            return Err("empty frame".into());
        }
        let src: &[u8] = if buffer.has_padding() {
            buffer.as_nopadding_buffer(&mut self.unpadded)
        } else {
            buffer.as_raw_buffer()
        };

        let shared = &self.shared;
        let (_, (cw, ch)) = *shared.size.get_or_init(|| ((sw, sh), output_size(sw, sh, &shared.resolution)));
        let place = layout(sw, sh, cw, ch);
        let (rows, stride): (&[u8], u32) = if place.scaled {
            self.scaled.resize(place.w as usize * place.h as usize * 4, 0);
            let src_img = ImageRef::new(sw, sh, src, PixelType::U8x4).map_err(|e| e.to_string())?;
            let mut dst_img =
                Image::from_slice_u8(place.w, place.h, &mut self.scaled, PixelType::U8x4).map_err(|e| e.to_string())?;
            // Lanczos keeps small text readable where bilinear smears it.
            let options = ResizeOptions::new()
                .resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3))
                .use_alpha(false);
            self.resizer.resize(&src_img, &mut dst_img, &options).map_err(|e| e.to_string())?;
            (&self.scaled, place.w)
        } else {
            (src, sw)
        };

        let mut canvas = shared.canvas.lock().unwrap();
        if place != self.last_layout {
            // First frame, or the window changed shape: start from black.
            canvas.clear();
            canvas.resize(cw as usize * ch as usize * 4, 0);
            for px in canvas.chunks_exact_mut(4) {
                px[3] = 255;
            }
            self.last_layout = place;
        }
        blit_flipped(&mut canvas, cw, ch, rows, stride, place);
        drop(canvas);
        shared.has_frame.store(true, Ordering::SeqCst);
        Ok(())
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

/// Mixes the open tracks into 16-bit stereo PCM for the encoder.
struct Mixer {
    tracks: Vec<Arc<Track>>,
    _streams: Vec<cpal::Stream>,
    /// Problems opening a source, shown to the user after recording.
    pub notes: Vec<String>,
}

impl Mixer {
    fn open(system: bool, mic: bool) -> Self {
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
            add(host.default_input_device(), false, "microphone");
        }
        mixer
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

fn open_encoder(plan: &Plan, hevc: bool, path: &Path) -> Result<VideoEncoder, String> {
    let video = VideoSettingsBuilder::new(plan.width, plan.height)
        .sub_type(if hevc { VideoSettingsSubType::HEVC } else { VideoSettingsSubType::H264 })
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
    VideoEncoder::new(video, audio, ContainerSettingsBuilder::default(), path).map_err(|e| e.to_string())
}

/// The window/monitor to capture, plus the part of it to keep.
enum Target {
    Monitor(Monitor, Option<(u32, u32, u32, u32)>),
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
    let interval = MinimumUpdateIntervalSettings::Custom(Duration::from_micros(1_000_000 / u64::from(fps)));
    // Choosing the cursor/border needs Windows 10 2004+ (border: Windows 11).
    // If the system refuses, try again with its defaults.
    let wanted_cursor = if cursor { CursorCaptureSettings::WithCursor } else { CursorCaptureSettings::WithoutCursor };
    let attempts = [(wanted_cursor, true), (CursorCaptureSettings::Default, false)];
    let mut last_error = String::new();
    for (cursor, choose_border) in attempts {
        let border = |preferred| if choose_border { preferred } else { DrawBorderSettings::Default };
        let flags = |crop| GrabberFlags { shared: shared.clone(), crop };
        let result = match &target {
            // Our own red outline marks the area, so no yellow system border.
            Target::Monitor(m, crop) => Grabber::start_free_threaded(CaptureSettings::new(
                *m,
                cursor,
                border(DrawBorderSettings::WithoutBorder),
                SecondaryWindowSettings::Default,
                interval,
                DirtyRegionSettings::Default,
                ColorFormat::Bgra8,
                flags(*crop),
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
                flags(None),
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

// ----------------------------------------------------------------------- run --

pub fn run(job: &Job) -> Result<Option<Outcome>, String> {
    // Media Foundation and WinRT need COM on this thread.
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
    }
    let s = &job.settings;

    let (target, title) = match job.window {
        Some(hwnd) => {
            let window = Window::from_raw_hwnd(hwnd as *mut std::ffi::c_void);
            if !window.is_valid() {
                return Err("That window is no longer open".into());
            }
            let title = window.title().unwrap_or_default();
            (Target::Window(window), Some(title))
        }
        None => {
            let r = job.region;
            let p = job.geom.position;
            let monitor = monitor_at(p.x + (job.geom.size.width / 2) as i32, p.y + (job.geom.size.height / 2) as i32)?;
            let full = r.x == 0 && r.y == 0 && r.w == job.geom.size.width && r.h == job.geom.size.height;
            let crop = if full { None } else { Some((r.x, r.y, r.w, r.h)) };
            (Target::Monitor(monitor, crop), None)
        }
    };

    let mixer = Mixer::open(s.video_system_audio, s.video_mic);

    let dir = s.resolved_video_dir(&job.app);
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let final_path = output::unique_path(&dir, &output::prefixed_name("Video", "mp4"));
    let part_path = final_path.with_extension("mp4.part");

    let shared = Arc::new(Shared {
        resolution: resolution_of(s).to_string(),
        size: OnceLock::new(),
        canvas: Mutex::new(Vec::new()),
        has_frame: AtomicBool::new(false),
        closed: AtomicBool::new(false),
    });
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

    let ((src_w, src_h), _) = *shared.size.get().ok_or("No picture size")?;
    let plan = plan(s, src_w, src_h, !mixer.is_empty());
    mixer.clear(); // sound from before the first picture

    // HEVC needs an encoder for it (most GPUs have one); otherwise use H.264.
    let mut hevc = plan.hevc;
    let mut fell_back = false;
    let mut part_path = part_path;
    let mut encoder = match open_encoder(&plan, hevc, &part_path) {
        Ok(e) => e,
        Err(e) if hevc => {
            log::warn!("HEVC unavailable ({e}); using H.264");
            let _ = fs::remove_file(&part_path);
            hevc = false;
            fell_back = true;
            open_encoder(&plan, false, &part_path)?
        }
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
        let ts = index * HNS_PER_SEC / i64::from(plan.fps);

        let sent = {
            let canvas = shared.canvas.lock().unwrap();
            encoder.send_frame_buffer(&canvas, ts)
        };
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
            encoder.send_audio_buffer(&pcm, 0)
        });

        match sent {
            Ok(()) => frames_sent += 1,
            // HEVC needs encoder support (most GPUs have it); start over with H.264.
            Err(e) if hevc && frames_sent < u64::from(plan.fps) * 3 => {
                log::warn!("HEVC failed ({e}); switching to H.264");
                let _ = encoder.finish();
                let _ = fs::remove_file(&part_path);
                // A fresh file, in case the failed encoder still holds the old one.
                part_path = final_path.with_extension("h264.mp4.part");
                hevc = false;
                fell_back = true;
                encoder = match open_encoder(&plan, false, &part_path) {
                    Ok(e) => e,
                    Err(e) => {
                        let _ = control.stop();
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
                failure = Some(e.to_string());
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
    let finished = encoder.finish().map_err(|e| e.to_string());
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
    let mut note = format!(" · {}×{} · {size_mb:.1} MB", plan.width, plan.height);
    if fell_back {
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
