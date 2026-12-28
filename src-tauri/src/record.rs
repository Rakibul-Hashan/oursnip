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
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const RECBAR: &str = "recbar";
/// The red outline is four thin windows placed *outside* the recorded area,
/// so it can never block clicks or mouse-wheel events meant for the app below.
const EDGE_PREFIX: &str = "recedge-";

/// Recording-bar size in logical (CSS) pixels — keep in sync with recbar.css.
/// They include a transparent margin for the shadow: 12 px, for the circle 6 px.
const BAR_FULL: (f64, f64) = (480.0, 92.0);
const BAR_DOT: (f64, f64) = (56.0, 56.0);

/// "Move" grip on top of the outline.
pub const GRIP: &str = "recgrip";
const GRIP_SIZE: (f64, f64) = (104.0, 32.0);

/// How much of the toolbar is visible while recording.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BarMode {
    #[default]
    Full,
    /// A small circle that can lie anywhere, also on the taskbar or another screen.
    Dot,
    /// Nothing on screen; stop with the hotkey or from the tray.
    Hidden,
}

impl BarMode {
    pub fn parse(s: &str) -> Self {
        match s {
            "dot" => BarMode::Dot,
            "hidden" => BarMode::Hidden,
            _ => BarMode::Full,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            BarMode::Full => "full",
            BarMode::Dot => "dot",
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

/// How the toolbar is shown. Positions are centres in physical pixels.
#[derive(Debug, Clone, Copy, Default)]
pub struct BarView {
    /// `Full` or `Dot`; stays when the toolbar is hidden.
    mode: BarMode,
    hidden: bool,
    /// Where the user left the circle.
    dot_at: Option<(i32, i32)>,
    /// Cursor to circle centre while dragging.
    grab: Option<(i32, i32)>,
    /// A thread is keeping the circle above the taskbar.
    guarded: bool,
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

    /// Where the area is now: it can be dragged while recording.
    pub fn live_region(&self) -> Region {
        self.app.state::<AppState>().bar_place.lock().unwrap().map_or(self.region, |p| p.region)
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
    let _ = app.emit_to(crate::panels::LAUNCHER, "rec:status", status.clone());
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

/// The four outline strips around the region (physical px, absolute).
fn edge_rects(geom: MonitorGeom, r: Region) -> [(i32, i32, i32, i32); 4] {
    let s = geom.scale.max(0.5);
    let t = (2.0 * s).ceil() as i32; // thickness
    let g = (2.0 * s).ceil() as i32; // gap between area and outline
    let (x, y) = (geom.position.x + r.x as i32, geom.position.y + r.y as i32);
    let (w, h) = (r.w as i32, r.h as i32);
    [
        (x - g - t, y - g - t, w + 2 * (g + t), t), // top
        (x - g - t, y + h + g, w + 2 * (g + t), t), // bottom
        (x - g - t, y - g, t, h + 2 * g),           // left
        (x + w + g, y - g, t, h + 2 * g),           // right
    ]
}

/// The grip sits centred above the area; below it, or inside, when there is no room.
fn grip_position(geom: MonitorGeom, r: Region) -> PhysicalPosition<i32> {
    let s = geom.scale.max(0.5);
    let (w, h) = ((GRIP_SIZE.0 * s) as i32, (GRIP_SIZE.1 * s) as i32);
    let gap = (7.0 * s) as i32;
    let (left, top) = (geom.position.x, geom.position.y);
    let (right, bottom) = (left + geom.size.width as i32, top + geom.size.height as i32);
    let x = left + r.x as i32 + (r.w as i32 - w) / 2;
    let (area_top, area_bottom) = (top + r.y as i32, top + (r.y + r.h) as i32);
    let y = if area_top - gap - h >= top {
        area_top - gap - h
    } else if area_bottom + gap + h <= bottom {
        area_bottom + gap
    } else {
        area_top + gap // never recorded, so it may lie on top of the area
    };
    PhysicalPosition::new(x.clamp(left, (right - w).max(left)), y)
}

fn show_grip(app: &AppHandle, geom: MonitorGeom, r: Region) {
    // Nothing to move when the whole screen is recorded.
    if r.w >= geom.size.width && r.h >= geom.size.height {
        return;
    }
    let window = app.get_webview_window(GRIP).or_else(|| {
        WebviewWindowBuilder::new(app, GRIP, WebviewUrl::App("recgrip.html".into()))
            .title("OurSnip move")
            .inner_size(GRIP_SIZE.0, GRIP_SIZE.1)
            .decorations(false)
            .resizable(false)
            .shadow(false)
            .transparent(true)
            .skip_taskbar(true)
            .always_on_top(true)
            .focused(false)
            .visible(false)
            .content_protected(true)
            .build()
            .map_err(|e| log::warn!("grip window: {e}"))
            .ok()
    });
    if let Some(w) = window {
        let s = geom.scale.max(0.5);
        let _ = w.set_position(grip_position(geom, r));
        let _ = w.set_size(PhysicalSize::new((GRIP_SIZE.0 * s) as u32, (GRIP_SIZE.1 * s) as u32));
        let _ = w.show();
    }
}

/// Drag the recorded area. `start` remembers where it was; later calls give the
/// distance from there in physical pixels. The area stays on its screen.
pub fn move_area(app: &AppHandle, start: bool, dx: i32, dy: i32) {
    let state = app.state::<AppState>();
    let mut slot = state.bar_place.lock().unwrap();
    let Some(place) = slot.as_mut().filter(|p| p.outline) else { return };
    let mut origin = state.drag_origin.lock().unwrap();
    if start {
        *origin = Some((place.region.x, place.region.y));
        return;
    }
    let Some((ox, oy)) = *origin else { return };
    let max_x = place.geom.size.width.saturating_sub(place.region.w) as i32;
    let max_y = place.geom.size.height.saturating_sub(place.region.h) as i32;
    place.region.x = (ox as i32 + dx).clamp(0, max_x) as u32;
    place.region.y = (oy as i32 + dy).clamp(0, max_y) as u32;
    let place = *place;
    drop(origin);
    drop(slot);
    for (i, (x, y, _, _)) in edge_rects(place.geom, place.region).into_iter().enumerate() {
        if let Some(w) = app.get_webview_window(&format!("{EDGE_PREFIX}{i}")) {
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
    }
    if let Some(w) = app.get_webview_window(GRIP) {
        let _ = w.set_position(grip_position(place.geom, place.region));
    }
}

/// Create the four outline strips around the region.
fn show_edges(app: &AppHandle, geom: MonitorGeom, r: Region) {
    let rects = edge_rects(geom, r);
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

/// Position first: arriving on a screen with another scaling makes Windows
/// resize the window, so the size (and the final position) come after that.
fn place_bar(bar: &WebviewWindow, x: i32, y: i32, w: i32, h: i32) {
    let _ = bar.set_position(PhysicalPosition::new(x, y));
    let _ = bar.set_size(PhysicalSize::new(w as u32, h as u32));
    let _ = bar.set_position(PhysicalPosition::new(x, y));
}

fn scaled(size: (f64, f64), scale: f64) -> (i32, i32) {
    let s = scale.max(0.5);
    ((size.0 * s).round() as i32, (size.1 * s).round() as i32)
}

/// Keep `size` px around the centre `c` inside `origin .. origin + len`.
fn keep_inside(c: i32, size: i32, origin: i32, len: i32) -> i32 {
    let min = origin + size / 2;
    c.clamp(min, (origin + len - size + size / 2).max(min))
}

/// Place the toolbar at the bottom centre of the screen, above the taskbar.
fn show_bar(app: &AppHandle, geom: MonitorGeom) {
    let (w, h) = scaled(BAR_FULL, geom.scale);
    // Usable part of the screen (without the taskbar).
    let bottom = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .find(|m| *m.position() == geom.position)
        .map(|m| m.work_area().position.y + m.work_area().size.height as i32)
        .unwrap_or(geom.position.y + geom.size.height as i32);
    let x = geom.position.x + (geom.size.width as i32 - w) / 2;
    {
        let state = app.state::<AppState>();
        let mut view = state.bar_view.lock().unwrap();
        view.mode = BarMode::Full;
        view.hidden = false;
        view.grab = None;
    }
    if let Some(bar) = app.get_webview_window(RECBAR) {
        let _ = bar.emit_to(RECBAR, "rec:mode", BarMode::Full.as_str());
        place_bar(&bar, x, bottom - h, w, h);
        let _ = bar.set_always_on_top(true);
        let _ = bar.show();
    }
}

pub fn bar_visible(app: &AppHandle) -> bool {
    app.get_webview_window(RECBAR).is_some_and(|w| w.is_visible().unwrap_or(false))
}

/// `Full` or `Dot`: how the toolbar looked before it was hidden.
pub fn last_bar_mode(app: &AppHandle) -> BarMode {
    app.state::<AppState>().bar_view.lock().unwrap().mode
}

fn bar_center(bar: &WebviewWindow) -> Option<(i32, i32)> {
    let (p, s) = (bar.outer_position().ok()?, bar.outer_size().ok()?);
    Some((p.x + s.width as i32 / 2, p.y + s.height as i32 / 2))
}

/// Collapse, hide or bring back the toolbar. The recording is not affected.
pub fn set_bar_mode(app: &AppHandle, mode: BarMode) {
    let state = app.state::<AppState>();
    let Some(place) = *state.bar_place.lock().unwrap() else { return };
    let Some(bar) = app.get_webview_window(RECBAR) else { return };
    let busy = state.rec_busy.load(Ordering::SeqCst);
    let dot_at = {
        let mut view = state.bar_view.lock().unwrap();
        view.hidden = mode == BarMode::Hidden;
        view.grab = None;
        if mode != BarMode::Hidden {
            view.mode = mode;
        }
        view.dot_at
    };
    if mode == BarMode::Hidden {
        let _ = bar.hide();
        hide_frame(app); // vanish completely
        return;
    }
    let _ = bar.emit_to(RECBAR, "rec:mode", mode.as_str());

    // The circle returns to where it was left, if that screen is still there.
    // Otherwise the new shape takes the middle of the old one.
    let monitor_at = |c: (i32, i32)| app.monitor_from_point(f64::from(c.0), f64::from(c.1)).ok().flatten();
    let target = dot_at
        .filter(|_| mode == BarMode::Dot)
        .and_then(|c| monitor_at(c).map(|m| (c, m)))
        .or_else(|| bar_center(&bar).and_then(|c| monitor_at(c).map(|m| (c, m))));
    if let Some((c, m)) = target {
        let (w, h) = scaled(if mode == BarMode::Dot { BAR_DOT } else { BAR_FULL }, m.scale_factor());
        // The circle may use the whole screen, the toolbar stays off the taskbar.
        let (o, s) = if mode == BarMode::Dot {
            (*m.position(), *m.size())
        } else {
            (m.work_area().position, m.work_area().size)
        };
        let x = keep_inside(c.0, w, o.x, s.width as i32) - w / 2;
        let y = keep_inside(c.1, h, o.y, s.height as i32) - h / 2;
        place_bar(&bar, x, y, w, h);
    }
    let _ = bar.show();
    if mode == BarMode::Dot {
        hide_frame(app); // only the circle stays
        guard_dot(app);
    } else if busy && place.outline {
        show_edges(app, place.geom, place.region);
        if last_status(app).is_none_or(|s| s.kind != Kind::Scroll.as_str()) {
            show_grip(app, place.geom, place.region);
        }
    }
}

/// Drag the small circle with the cursor, over all screens and the taskbar.
pub fn move_bar(app: &AppHandle, phase: &str) {
    let state = app.state::<AppState>();
    let Some(bar) = app.get_webview_window(RECBAR) else { return };
    let (Ok(cursor), Some(center), Ok(size)) = (app.cursor_position(), bar_center(&bar), bar.outer_size()) else {
        return;
    };
    let cursor = (cursor.x.round() as i32, cursor.y.round() as i32);
    let mut view = state.bar_view.lock().unwrap();
    if view.mode != BarMode::Dot {
        return;
    }
    if phase == "start" {
        view.grab = Some((cursor.0 - center.0, cursor.1 - center.1));
        return;
    }
    let Some((gx, gy)) = view.grab else { return };
    let (w, h) = (size.width as i32, size.height as i32);
    let mut c = (cursor.0 - gx, cursor.1 - gy);
    if phase == "end" {
        view.grab = None;
        // Dropped half outside: pull it back onto the screen under the cursor.
        if let Ok(Some(m)) = app.monitor_from_point(f64::from(cursor.0), f64::from(cursor.1)) {
            c.0 = keep_inside(c.0, w, m.position().x, m.size().width as i32);
            c.1 = keep_inside(c.1, h, m.position().y, m.size().height as i32);
        }
        view.dot_at = Some(c);
    }
    drop(view);
    let _ = bar.set_position(PhysicalPosition::new(c.0 - w / 2, c.1 - h / 2));
}

/// The taskbar is "always on top" too and comes to the front when it is used,
/// so put the circle back on top regularly while it is shown.
fn guard_dot(app: &AppHandle) {
    if std::mem::replace(&mut app.state::<AppState>().bar_view.lock().unwrap().guarded, true) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(500));
        let state = app.state::<AppState>();
        let hidden = {
            let mut view = state.bar_view.lock().unwrap();
            if view.mode != BarMode::Dot || !state.rec_busy.load(Ordering::SeqCst) {
                view.guarded = false;
                return;
            }
            view.hidden
        };
        // Never cover our own panel or question.
        let covered = [crate::panels::LAUNCHER, crate::panels::ALERT]
            .iter()
            .any(|l| app.get_webview_window(l).is_some_and(|w| w.is_visible().unwrap_or(false)));
        if !hidden && !covered {
            raise(&app);
        }
    });
}

#[cfg(all(windows, feature = "video-recording"))]
fn raise(app: &AppHandle) {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        },
    };
    let Some(hwnd) = app.get_webview_window(RECBAR).and_then(|w| w.hwnd().ok()) else { return };
    // SAFETY: plain window call; a handle that is gone only makes it fail.
    let _ = unsafe {
        SetWindowPos(
            HWND(hwnd.0 as _),
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        )
    };
}

#[cfg(not(all(windows, feature = "video-recording")))]
fn raise(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(RECBAR) {
        let _ = w.set_always_on_top(true);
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
        show_bar(app, geom);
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
    if let Some(w) = app.get_webview_window(GRIP) {
        let _ = w.hide();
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
    show_bar(app, geom);
    // A window recording follows the window, so there is no fixed area to outline.
    if place.outline {
        show_edges(app, geom, region);
        // Scrolling capture must stay where it is.
        if kind != Kind::Scroll {
            show_grip(app, geom, region);
        }
    }
    crate::tray::set_recording(app, true);
    crate::hotkeys::set_recording(app, true);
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
        crate::hotkeys::set_recording(&app, false);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_stays_on_its_screen() {
        // A 56 px circle on a second screen left of the main one (-1920..0).
        assert_eq!(keep_inside(-2000, 56, -1920, 1920), -1892);
        assert_eq!(keep_inside(10, 56, -1920, 1920), -28);
        assert_eq!(keep_inside(-500, 56, -1920, 1920), -500);
        // Taskbar strip at the bottom of a 1080 px screen is allowed.
        assert_eq!(keep_inside(1052, 56, 0, 1080), 1052);
    }
}
