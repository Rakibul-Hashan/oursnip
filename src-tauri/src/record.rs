//! Shared plumbing for GIF/video recording and scrolling capture:
//! the recording bar + frame windows, status events, start/stop.

// In a build without both optional modules the worker-facing helpers go unused.
#![cfg_attr(
    not(any(feature = "gif-recording", feature = "scrolling-capture", feature = "video-recording")),
    allow(dead_code)
)]

use crate::{
    settings::Settings,
    state::{AppState, MonitorGeom},
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::atomic::Ordering, time::Duration};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const RECBAR: &str = "recbar";
/// The red outline is four thin windows placed *outside* the recorded area,
/// so it can never block clicks or mouse-wheel events meant for the app below.
const EDGE_PREFIX: &str = "recedge-";

/// Recording-bar size in logical (CSS) pixels — keep in sync with recbar.css.
const BAR_FULL: (f64, f64) = (444.0, 60.0);
const BAR_MINI: (f64, f64) = (124.0, 36.0);

/// How much of the toolbar is visible while recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarMode {
    Full,
    Mini,
    /// Nothing on screen; stop with the hotkey or from the tray.
    Hidden,
}

impl BarMode {
    pub fn parse(s: &str) -> Self {
        match s {
            "mini" => BarMode::Mini,
            "hidden" => BarMode::Hidden,
            _ => BarMode::Full,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            BarMode::Full => "full",
            BarMode::Mini => "mini",
            BarMode::Hidden => "hidden",
        }
    }
}

/// Where the toolbar and outline of the running recording belong.
#[derive(Debug, Clone, Copy)]
pub struct BarPlace {
    pub geom: MonitorGeom,
    pub region: Region,
    /// Area recordings have an outline, window recordings do not.
    pub outline: bool,
}

/// Area to record, in physical pixels relative to the captured monitor.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Gif,
    Scroll,
    Video,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Gif => "gif",
            Kind::Scroll => "scroll",
            Kind::Video => "video",
        }
    }
}

/// What the recording bar shows. `state`: countdown | recording | paused | processing | done | error.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecStatus {
    pub state: &'static str,
    pub kind: &'static str,
    pub label: String,
    pub path: Option<String>,
    pub max_seconds: u32,
}

/// A finished recording: where it was saved and an optional remark for the user.
pub struct Outcome {
    pub path: PathBuf,
    pub note: String,
}

/// Passed to the GIF / scrolling workers.
pub struct Job {
    pub app: AppHandle,
    pub geom: MonitorGeom,
    pub region: Region,
    pub settings: Settings,
    /// Video of one window (HWND) instead of a screen region.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub window: Option<isize>,
}

impl Job {
    pub fn should_stop(&self) -> bool {
        let s = self.app.state::<AppState>();
        s.rec_stop.load(Ordering::SeqCst) || s.rec_cancel.load(Ordering::SeqCst)
    }

    pub fn paused(&self) -> bool {
        self.app.state::<AppState>().rec_pause.load(Ordering::SeqCst)
    }

    pub fn cancelled(&self) -> bool {
        self.app.state::<AppState>().rec_cancel.load(Ordering::SeqCst)
    }

    pub fn status(&self, state: &'static str, label: impl Into<String>) {
        emit(&self.app, RecStatus {
            state,
            kind: "",
            label: label.into(),
            path: None,
            max_seconds: 0,
        });
    }

    /// The xcap monitor the region belongs to.
    pub fn monitor(&self) -> Result<xcap::Monitor, String> {
        let p = self.geom.position;
        xcap::Monitor::from_point(p.x, p.y).map_err(|e| e.to_string())
    }
}

fn emit(app: &AppHandle, mut status: RecStatus) {
    let state = app.state::<AppState>();
    let mut slot = state.rec_status.lock().unwrap();
    // Workers may not know the kind or limit; inherit them from the running job.
    if status.kind.is_empty() {
        status.kind = slot.as_ref().map(|s| s.kind).unwrap_or("");
        status.max_seconds = slot.as_ref().map(|s| s.max_seconds).unwrap_or(0);
    }
    *slot = Some(status.clone());
    drop(slot);
    let _ = app.emit_to(RECBAR, "rec:status", status);
}

pub fn last_status(app: &AppHandle) -> Option<RecStatus> {
    app.state::<AppState>().rec_status.lock().unwrap().clone()
}

pub fn feature_enabled(kind: Kind) -> bool {
    match kind {
        Kind::Gif => cfg!(feature = "gif-recording"),
        Kind::Scroll => cfg!(feature = "scrolling-capture"),
        Kind::Video => cfg!(all(windows, feature = "video-recording")),
    }
}

pub fn is_edge(label: &str) -> bool {
    label.starts_with(EDGE_PREFIX)
}

/// Create the four outline strips around the region (physical px, absolute).
fn show_edges(app: &AppHandle, geom: MonitorGeom, r: Region) {
    let s = geom.scale.max(0.5);
    let t = (2.0 * s).ceil() as i32; // thickness
    let g = (2.0 * s).ceil() as i32; // gap between area and outline
    let (x, y) = (geom.position.x + r.x as i32, geom.position.y + r.y as i32);
    let (w, h) = (r.w as i32, r.h as i32);
    let rects = [
        (x - g - t, y - g - t, w + 2 * (g + t), t), // top
        (x - g - t, y + h + g, w + 2 * (g + t), t), // bottom
        (x - g - t, y - g, t, h + 2 * g),           // left
        (x + w + g, y - g, t, h + 2 * g),           // right
    ];
    for (i, (ex, ey, ew, eh)) in rects.into_iter().enumerate() {
        let label = format!("{EDGE_PREFIX}{i}");
        let window = match app.get_webview_window(&label) {
            Some(win) => win,
            None => match WebviewWindowBuilder::new(app, &label, WebviewUrl::App("recframe.html".into()))
                .title("OurSnip outline")
                .decorations(false)
                .resizable(false)
                .shadow(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .focused(false)
                .visible(false)
                .content_protected(true)
                .background_color(tauri::window::Color(255, 59, 48, 255))
                .build()
            {
                Ok(win) => win,
                Err(e) => {
                    log::warn!("outline window: {e}");
                    continue;
                }
            },
        };
        let _ = window.set_position(PhysicalPosition::new(ex, ey));
        let _ = window.set_size(PhysicalSize::new(ew.max(1) as u32, eh.max(1) as u32));
        let _ = window.set_ignore_cursor_events(true);
        let _ = window.show();
    }
}

/// Place the bar below the area (or above it, or inside it for full-screen areas).
fn show_bar(app: &AppHandle, geom: MonitorGeom, r: Region) {
    let s = geom.scale.max(0.5);
    let (ox, oy) = (geom.position.x, geom.position.y);
    let (mw, mh) = (geom.size.width as i32, geom.size.height as i32);
    let (rx, ry, rw, rh) = (r.x as i32, r.y as i32, r.w as i32, r.h as i32);
    let m = (4.0 * s).ceil() as i32;

    let bw = (BAR_FULL.0 * s).round() as i32;
    let bh = (BAR_FULL.1 * s).round() as i32;
    let gap = (8.0 * s).round() as i32;
    let bx = (ox + rx + (rw - bw) / 2).clamp(ox, (ox + mw - bw).max(ox));
    let below = oy + ry + rh + m + gap;
    let above = oy + ry - m - gap - bh;
    let by = if below + bh <= oy + mh {
        below
    } else if above >= oy {
        above
    } else {
        // Full-screen area: sit inside it (the bar is excluded from capture).
        oy + ry + rh - bh - gap
    };
    if let Some(bar) = app.get_webview_window(RECBAR) {
        let _ = bar.emit_to(RECBAR, "rec:mode", BarMode::Full.as_str());
        let _ = bar.set_size(PhysicalSize::new(bw as u32, bh as u32));
        let _ = bar.set_position(PhysicalPosition::new(bx, by));
        let _ = bar.set_always_on_top(true);
        let _ = bar.show();
    }
}

/// Shrink, hide or bring back the toolbar. The recording is not affected.
pub fn set_bar_mode(app: &AppHandle, mode: BarMode) {
    let Some(place) = *app.state::<AppState>().bar_place.lock().unwrap() else { return };
    let Some(bar) = app.get_webview_window(RECBAR) else { return };
    let busy = app.state::<AppState>().rec_busy.load(Ordering::SeqCst);
    if mode == BarMode::Hidden {
        let _ = bar.hide();
        hide_frame(app); // vanish completely
        return;
    }
    let _ = bar.emit_to(RECBAR, "rec:mode", mode.as_str());
    let s = place.geom.scale.max(0.5);
    let (w, h) = if mode == BarMode::Mini { BAR_MINI } else { BAR_FULL };
    let (w, h) = ((w * s).round() as i32, (h * s).round() as i32);
    // Keep the middle of the bar where it is (the user may have dragged it).
    if let (Ok(p), Ok(old)) = (bar.outer_position(), bar.outer_size()) {
        let g = place.geom;
        let x = p.x + (old.width as i32 - w) / 2;
        let y = p.y + (old.height as i32 - h) / 2;
        let (max_x, max_y) =
            (g.position.x + g.size.width as i32 - w, g.position.y + g.size.height as i32 - h);
        let _ = bar.set_size(PhysicalSize::new(w as u32, h as u32));
        let _ = bar.set_position(PhysicalPosition::new(
            x.clamp(g.position.x, max_x.max(g.position.x)),
            y.clamp(g.position.y, max_y.max(g.position.y)),
        ));
    }
    let _ = bar.show();
    if busy && place.outline {
        show_edges(app, place.geom, place.region);
    }
}

/// Count down in the toolbar. Returns false when stopped or cancelled meanwhile.
fn count_down(app: &AppHandle, kind: &'static str, seconds: u8) -> bool {
    let state = app.state::<AppState>();
    for left in (1..=seconds).rev() {
        emit(app, RecStatus {
            state: "countdown",
            kind,
            label: left.to_string(),
            path: None,
            max_seconds: u32::from(seconds),
        });
        for _ in 0..20 {
            if state.rec_stop.load(Ordering::SeqCst) || state.rec_cancel.load(Ordering::SeqCst) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    true
}

/// Delayed screenshot: time to open a menu or hover something first.
pub fn countdown_for_shot(app: &AppHandle, seconds: u8) -> bool {
    let state = app.state::<AppState>();
    if state.rec_busy.swap(true, Ordering::SeqCst) {
        return false;
    }
    state.rec_stop.store(false, Ordering::SeqCst);
    state.rec_cancel.store(false, Ordering::SeqCst);
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|c| app.monitor_from_point(c.x, c.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let geom = MonitorGeom { position: *m.position(), size: *m.size(), scale: m.scale_factor() };
        let region = Region { x: 0, y: 0, w: geom.size.width, h: geom.size.height };
        *state.bar_place.lock().unwrap() = Some(BarPlace { geom, region, outline: false });
        show_bar(app, geom, region);
    }
    let go = count_down(app, "shot", seconds);
    hide_all(app);
    state.rec_busy.store(false, Ordering::SeqCst);
    // Give the bar a moment to leave the screen.
    std::thread::sleep(Duration::from_millis(120));
    go
}

/// Outline windows are created on first use and then only hidden/shown.
/// (Destroying WebView windows blocks the UI thread for a moment on Windows,
/// which made the bar's buttons unresponsive right after a capture.)
pub fn hide_frame(app: &AppHandle) {
    for i in 0..4 {
        if let Some(w) = app.get_webview_window(&format!("{EDGE_PREFIX}{i}")) {
            let _ = w.hide();
        }
    }
}

pub fn hide_all(app: &AppHandle) {
    hide_frame(app);
    if let Some(w) = app.get_webview_window(RECBAR) {
        let _ = w.hide();
    }
}

pub fn request_stop(app: &AppHandle) {
    app.state::<AppState>().rec_stop.store(true, Ordering::SeqCst);
}

/// Toggle pause (GIF and video). Returns the new paused state.
pub fn toggle_pause(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    if !state.rec_busy.load(Ordering::SeqCst) {
        return false;
    }
    let paused = !state.rec_pause.load(Ordering::SeqCst);
    state.rec_pause.store(paused, Ordering::SeqCst);
    paused
}

pub fn request_cancel(app: &AppHandle) {
    app.state::<AppState>().rec_cancel.store(true, Ordering::SeqCst);
}

fn feature_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Gif => "GIF recording",
        Kind::Scroll => "scrolling capture",
        Kind::Video => "video recording",
    }
}

/// Record a region of the monitor the overlay was shown on.
pub fn start(app: &AppHandle, kind: Kind, region: Region) -> Result<(), String> {
    if !feature_enabled(kind) {
        return Err(format!("This build does not include {}", feature_name(kind)));
    }
    let state = app.state::<AppState>();
    let geom = state.capture_geometry.lock().unwrap().ok_or("No capture to record from")?;
    let (mw, mh) = (geom.size.width, geom.size.height);
    let min = if kind == Kind::Scroll { 48 } else { 16 };
    if region.w < min || region.h < min {
        return Err(format!("Select an area of at least {min}×{min} px"));
    }
    if region.x.saturating_add(region.w) > mw || region.y.saturating_add(region.h) > mh {
        return Err("Selected area is outside the screen".into());
    }
    launch(app, kind, geom, region, None)
}

/// Video of a whole monitor or of one window, started without the overlay.
/// `geom` is the monitor (for a window: the one it is on, to place the bar).
pub fn start_video(app: &AppHandle, geom: MonitorGeom, window: Option<isize>) -> Result<(), String> {
    if !feature_enabled(Kind::Video) {
        return Err(format!("This build does not include {}", feature_name(Kind::Video)));
    }
    let full = Region { x: 0, y: 0, w: geom.size.width, h: geom.size.height };
    launch(app, Kind::Video, geom, full, window)
}

fn launch(app: &AppHandle, kind: Kind, geom: MonitorGeom, region: Region, window: Option<isize>) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.rec_busy.swap(true, Ordering::SeqCst) {
        return Err("A recording is already running".into());
    }
    state.rec_stop.store(false, Ordering::SeqCst);
    state.rec_cancel.store(false, Ordering::SeqCst);
    state.rec_pause.store(false, Ordering::SeqCst);
    let settings = state.settings.lock().unwrap().clone();

    let place = BarPlace { geom, region, outline: window.is_none() };
    *state.bar_place.lock().unwrap() = Some(place);
    // Scrolling capture starts at once: the area must not be touched anyway.
    let countdown = if kind == Kind::Scroll { 0 } else { settings.rec_countdown };
    let recording = RecStatus {
        state: "recording",
        kind: kind.as_str(),
        label: String::new(),
        path: None,
        max_seconds: match kind {
            Kind::Gif => u32::from(settings.gif_max_seconds),
            Kind::Video => u32::from(settings.video_max_minutes) * 60,
            Kind::Scroll => 0,
        },
    };
    if countdown == 0 {
        emit(app, recording.clone());
    }
    show_bar(app, geom, region);
    // A window recording follows the window, so there is no fixed area to outline.
    if place.outline {
        show_edges(app, geom, region);
    }
    crate::tray::set_recording(app, true);
    let bar_mode = if kind == Kind::Scroll { BarMode::Full } else { BarMode::parse(&settings.rec_bar) };

    let job = Job { app: app.clone(), geom, region, settings, window };
    std::thread::spawn(move || {
        let app = job.app.clone();
        let go = if countdown > 0 {
            count_down(&app, kind.as_str(), countdown)
        } else {
            // Let the selection overlay finish hiding before the first frame.
            std::thread::sleep(Duration::from_millis(350));
            true
        };
        let result = if go {
            if countdown > 0 {
                emit(&app, recording);
            }
            if bar_mode != BarMode::Full {
                set_bar_mode(&app, bar_mode);
            }
            run(kind, &job)
        } else {
            Ok(None)
        };
        app.state::<AppState>().rec_busy.store(false, Ordering::SeqCst);
        crate::tray::set_recording(&app, false);
        hide_frame(&app);
        if !matches!(result, Ok(None)) {
            // Saved or failed: the full bar comes back to say so.
            set_bar_mode(&app, BarMode::Full);
        }
        match result {
            Ok(Some(Outcome { path, note })) => emit(&app, RecStatus {
                state: "done",
                kind: kind.as_str(),
                label: format!(
                    "{}{note}",
                    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                ),
                path: Some(path.to_string_lossy().into_owned()),
                max_seconds: 0,
            }),
            Ok(None) => hide_all(&app), // cancelled
            Err(message) => emit(&app, RecStatus {
                state: "error",
                kind: kind.as_str(),
                label: message,
                path: None,
                max_seconds: 0,
            }),
        }
    });
    Ok(())
}

#[allow(unused_variables)]
fn run(kind: Kind, job: &Job) -> Result<Option<Outcome>, String> {
    match kind {
        #[cfg(feature = "gif-recording")]
        Kind::Gif => crate::gif_rec::run(job),
        #[cfg(feature = "scrolling-capture")]
        Kind::Scroll => crate::scroll_cap::run(job),
        #[cfg(all(windows, feature = "video-recording"))]
        Kind::Video => crate::video_rec::run(job),
        #[allow(unreachable_patterns)]
        _ => Err("Not available in this build".into()),
    }
}
