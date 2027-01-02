//! Shared plumbing for GIF/video recording and scrolling capture:
//! the recording bar + frame windows, status events, start/stop.

// In a build without both optional modules the worker-facing helpers go unused.
#![cfg_attr(
    not(any(feature = "gif-recording", feature = "scrolling-capture", feature = "video-recording")),
    allow(dead_code)
)]

use crate::{
    scene::{Scene, Source},
    settings::Settings,
    state::{AppState, MonitorGeom},
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::atomic::Ordering, time::Duration};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const RECBAR: &str = "recbar";
/// The outline is four thin windows placed *outside* the recorded area, so it
/// never blocks clicks meant for the app below. Dragging any of them moves the area.
const EDGE_PREFIX: &str = "recedge-";

/// Recording-bar size in logical (CSS) pixels — keep in sync with recbar.css.
/// They include a transparent margin for the shadow: 12 px, for the circle 6 px.
const BAR_FULL: (f64, f64) = (570.0, 92.0);
const BAR_DOT: (f64, f64) = (56.0, 56.0);

/// Big 3-2-1 in the middle of the area.
pub const COUNTDOWN: &str = "countdown";
const COUNTDOWN_SIZE: f64 = 240.0;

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
    /// Usable part of the screen, without the taskbar.
    pub work: Rect,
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

/// x, y, width, height in absolute physical pixels.
pub type Rect = (i32, i32, i32, i32);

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
    /// Video of several windows and screens.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub scene: Option<Scene>,
}

/// What a recording shows.
enum What {
    /// An area of a screen, or all of it.
    Area,
    Window(isize),
    Scene(Scene),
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
    // Toolbar, launcher, outline and countdown all follow it.
    let _ = app.emit("rec:status", status);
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

fn screen_rect(geom: MonitorGeom) -> Rect {
    (geom.position.x, geom.position.y, geom.size.width as i32, geom.size.height as i32)
}

/// The screen without the taskbar.
fn work_area(app: &AppHandle, geom: MonitorGeom) -> Rect {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .find(|m| *m.position() == geom.position)
        .map(|m| {
            let a = m.work_area();
            (a.position.x, a.position.y, a.size.width as i32, a.size.height as i32)
        })
        .unwrap_or_else(|| screen_rect(geom))
}

/// The four outline strips around the region: top, bottom, left, right. They are
/// wide enough to grab. Where the area touches the edge of the screen there is no
/// room outside, so that strip is thin and lies inside (it is never recorded).
fn edge_rects(geom: MonitorGeom, r: Region) -> [Rect; 4] {
    let s = geom.scale.max(0.5);
    let grab = (12.0 * s).round() as i32;
    let thin = (5.0 * s).round() as i32;
    let (sx, sy, sw, sh) = screen_rect(geom);
    let (x, y) = (sx + r.x as i32, sy + r.y as i32);
    let (w, h) = (r.w as i32, r.h as i32);
    let side = |room: i32| if room >= grab { (grab, grab) } else { (thin, 0) }; // (thickness, offset)
    let (top, top_off) = side(y - sy);
    let (bottom, bottom_off) = side(sy + sh - (y + h));
    let (left, left_off) = side(x - sx);
    let (right, right_off) = side(sx + sw - (x + w));
    let bottom_y = if bottom_off > 0 { y + h } else { y + h - bottom };
    let right_x = if right_off > 0 { x + w } else { x + w - right };
    [
        (x - left_off, y - top_off, w + left_off + right_off, top),
        (x - left_off, bottom_y, w + left_off + right_off, bottom),
        (x - left_off, y, left, h),
        (right_x, y, right, h),
    ]
}

/// The grip sits centred above the area; below it, or inside, when there is no
/// room. Always on the usable part of the screen, so never under the taskbar.
fn grip_position(place: &BarPlace) -> PhysicalPosition<i32> {
    let (geom, r) = (place.geom, place.region);
    let s = geom.scale.max(0.5);
    let (w, h) = ((GRIP_SIZE.0 * s) as i32, (GRIP_SIZE.1 * s) as i32);
    let gap = (14.0 * s) as i32; // clear of the outline
    let (left, top, width, height) = place.work;
    let (right, bottom) = (left + width, top + height);
    let x = geom.position.x + r.x as i32 + (r.w as i32 - w) / 2;
    let area_top = geom.position.y + r.y as i32;
    let area_bottom = area_top + r.h as i32;
    let y = if area_top - gap - h >= top {
        area_top - gap - h
    } else if area_bottom + gap + h <= bottom {
        area_bottom + gap
    } else {
        area_top + gap // never recorded, so it may lie on top of the area
    };
    PhysicalPosition::new(x.clamp(left, (right - w).max(left)), y.clamp(top, (bottom - h).max(top)))
}

/// The whole screen has nowhere to go, and scrolling capture must stay put.
fn movable(app: &AppHandle, place: &BarPlace) -> bool {
    let (r, size) = (place.region, place.geom.size);
    (r.w < size.width || r.h < size.height)
        && last_status(app).is_none_or(|s| s.kind != Kind::Scroll.as_str())
}

fn show_grip(app: &AppHandle, place: &BarPlace) {
    if !movable(app, place) || !app.state::<AppState>().settings.lock().unwrap().rec_grip {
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
        let s = place.geom.scale.max(0.5);
        let p = grip_position(place);
        show_exact(&w, (p.x, p.y, (GRIP_SIZE.0 * s) as i32, (GRIP_SIZE.1 * s) as i32), place);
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
    let p = place.geom.position;
    crate::webcam::move_stage(app, p.x + place.region.x as i32, p.y + place.region.y as i32);
    crate::tools::move_area(app, p.x + place.region.x as i32, p.y + place.region.y as i32);
    for (i, (x, y, w, h)) in edge_rects(place.geom, place.region).into_iter().enumerate() {
        if let Some(edge) = app.get_webview_window(&format!("{EDGE_PREFIX}{i}")) {
            let _ = edge.set_position(PhysicalPosition::new(x, y));
            // A strip changes its size at the edge of the screen.
            let size = PhysicalSize::new(w.max(1) as u32, h.max(1) as u32);
            if edge.outer_size().ok() != Some(size) {
                let _ = edge.set_size(size);
            }
        }
    }
    if let Some(w) = app.get_webview_window(GRIP) {
        let _ = w.set_position(grip_position(&place));
    }
}

/// Create the four outline strips around the region.
fn show_edges(app: &AppHandle, place: &BarPlace) {
    let rects = edge_rects(place.geom, place.region);
    let fixed = !movable(app, place);
    for (i, (ex, ey, ew, eh)) in rects.into_iter().enumerate() {
        let label = format!("{EDGE_PREFIX}{i}");
        let window = match app.get_webview_window(&label) {
            Some(win) => win,
            None => match WebviewWindowBuilder::new(app, &label, WebviewUrl::App("recframe.html".into()))
                .title("OurSnip outline")
                .inner_size(12.0, 12.0)
                .decorations(false)
                .resizable(cfg!(not(windows))) // GTK cannot give a fixed window another size
                .shadow(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .focused(false)
                .visible(false)
                .content_protected(true)
                .transparent(true)
                .build()
            {
                Ok(win) => win,
                Err(e) => {
                    log::warn!("outline window: {e}");
                    continue;
                }
            },
        };
        show_exact(&window, (ex, ey, ew, eh), place);
        let _ = window.set_ignore_cursor_events(fixed);
    }
}

/// Position first: arriving on a screen with another scaling makes Windows
/// resize the window, so the size (and the final position) come after that.
fn place_bar(bar: &WebviewWindow, x: i32, y: i32, w: i32, h: i32) {
    let _ = bar.set_position(PhysicalPosition::new(x, y));
    let _ = bar.set_size(PhysicalSize::new(w as u32, h as u32));
    let _ = bar.set_position(PhysicalPosition::new(x, y));
}

/// Like `place_bar`, and checks that the window really arrived: between screens
/// with different scaling Windows changes position and size by itself, which put
/// the outline somewhere else than the recorded area.
pub fn place_exact(window: &WebviewWindow, (x, y, w, h): Rect) {
    let (w, h) = (w.max(1), h.max(1));
    let wanted = (PhysicalPosition::new(x, y), PhysicalSize::new(w as u32, h as u32));
    for _ in 0..3 {
        if window.outer_position().ok() == Some(wanted.0) && window.outer_size().ok() == Some(wanted.1) {
            return;
        }
        place_bar(window, x, y, w, h);
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// Show an outline window. If this Windows cannot keep it out of the recording,
/// it must not lie on the recorded area.
fn show_exact(window: &WebviewWindow, r: Rect, place: &BarPlace) {
    place_exact(window, r);
    let _ = window.show();
    place_exact(window, r);
    let p = place.geom.position;
    let area = (p.x + place.region.x as i32, p.y + place.region.y as i32, place.region.w as i32, place.region.h as i32);
    if !keep_out_of_captures(window) && overlaps(r, area) {
        let _ = window.hide();
    }
}

/// Keep a window out of screenshots and recordings. To be repeated after showing
/// it: Windows can forget it for hidden windows. Returns false if it is not possible
/// (before Windows 10 version 2004).
#[cfg(all(windows, feature = "video-recording"))]
pub fn keep_out_of_captures(window: &WebviewWindow) -> bool {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE},
    };
    // (Asking for the handle also waits until the window has been shown.)
    let Ok(hwnd) = window.hwnd() else { return false };
    // SAFETY: plain call on one of our own windows; a handle that is gone only makes it fail.
    unsafe { SetWindowDisplayAffinity(HWND(hwnd.0 as _), WDA_EXCLUDEFROMCAPTURE) }.is_ok()
}

#[cfg(not(all(windows, feature = "video-recording")))]
pub fn keep_out_of_captures(window: &WebviewWindow) -> bool {
    window.set_content_protected(true).is_ok()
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
    let (_, top, _, height) = work_area(app, geom);
    let bottom = top + height;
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
        crate::tools::tuck(app);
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
        crate::tools::tuck(app);
        guard_dot(app);
    } else if busy && place.outline {
        show_edges(app, &place);
        show_grip(app, &place);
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
            raise(&app, &[RECBAR]);
        }
    });
}

/// Put these windows in front of the other ones that are always on top, in this
/// order, without giving them the keyboard.
#[cfg(all(windows, feature = "video-recording"))]
pub fn raise(app: &AppHandle, labels: &[&str]) {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        },
    };
    for label in labels {
        let Some(hwnd) = app
            .get_webview_window(label)
            .filter(|w| w.is_visible().unwrap_or(false))
            .and_then(|w| w.hwnd().ok())
        else {
            continue;
        };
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
}

#[cfg(not(all(windows, feature = "video-recording")))]
pub fn raise(app: &AppHandle, labels: &[&str]) {
    for label in labels {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_always_on_top(true);
        }
    }
}

/// Big number over the middle of what will be recorded. It lets clicks through.
/// `center` differs from the area's middle when one window is recorded.
fn show_big_countdown(app: &AppHandle, place: &BarPlace, center: Option<(i32, i32)>) {
    if !app.state::<AppState>().settings.lock().unwrap().rec_big_countdown {
        return;
    }
    let window = app.get_webview_window(COUNTDOWN).or_else(|| {
        WebviewWindowBuilder::new(app, COUNTDOWN, WebviewUrl::App("countdown.html".into()))
            .title("OurSnip countdown")
            .inner_size(COUNTDOWN_SIZE, COUNTDOWN_SIZE)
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
            .map_err(|e| log::warn!("countdown window: {e}"))
            .ok()
    });
    let Some(w) = window else { return };
    let (g, r) = (place.geom, place.region);
    let s = g.scale.max(0.5);
    let size = ((COUNTDOWN_SIZE * s) as i32).min(r.w.min(r.h) as i32).max((90.0 * s) as i32);
    let (cx, cy) = center.unwrap_or((
        g.position.x + r.x as i32 + r.w as i32 / 2,
        g.position.y + r.y as i32 + r.h as i32 / 2,
    ));
    place_bar(&w, cx - size / 2, cy - size / 2, size, size);
    let _ = w.show();
    let _ = w.set_ignore_cursor_events(true);
}

fn hide_big_countdown(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(COUNTDOWN) {
        let _ = w.hide();
    }
}

/// Count down on screen and in the toolbar. Returns false when stopped or cancelled meanwhile.
fn count_down(app: &AppHandle, kind: &'static str, seconds: u8, center: Option<(i32, i32)>) -> bool {
    let place = *app.state::<AppState>().bar_place.lock().unwrap();
    if let Some(place) = place {
        show_big_countdown(app, &place, center);
    }
    let go = run_countdown(app, kind, seconds);
    hide_big_countdown(app);
    go
}

fn run_countdown(app: &AppHandle, kind: &'static str, seconds: u8) -> bool {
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
        *state.bar_place.lock().unwrap() = Some(BarPlace { geom, region, work: work_area(app, geom), outline: false });
        show_bar(app, geom);
    }
    let go = count_down(app, "shot", seconds, None);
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
pub fn start(app: &AppHandle, kind: Kind, region: Region, hide: &[Region]) -> Result<(), String> {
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
    launch(app, kind, geom, region, What::Area, hide)
}

/// Video of a whole monitor or of one window, started without the overlay.
/// `geom` is the monitor (for a window: the one it is on, to place the bar).
pub fn start_video(app: &AppHandle, geom: MonitorGeom, window: Option<isize>) -> Result<(), String> {
    if !feature_enabled(Kind::Video) {
        return Err(format!("This build does not include {}", feature_name(Kind::Video)));
    }
    let full = Region { x: 0, y: 0, w: geom.size.width, h: geom.size.height };
    launch(app, Kind::Video, geom, full, window.map_or(What::Area, What::Window), &[])
}

/// One video of several windows and screens. `geom`: the screen for the toolbar.
pub fn start_scene(app: &AppHandle, geom: MonitorGeom, scene: Scene) -> Result<(), String> {
    if !feature_enabled(Kind::Video) {
        return Err(format!("This build does not include {}", feature_name(Kind::Video)));
    }
    let full = Region { x: 0, y: 0, w: geom.size.width, h: geom.size.height };
    launch(app, Kind::Video, geom, full, What::Scene(scene), &[])
}

fn launch(
    app: &AppHandle,
    kind: Kind,
    geom: MonitorGeom,
    region: Region,
    what: What,
    hide: &[Region],
) -> Result<(), String> {
    let (window, scene) = match what {
        What::Area => (None, None),
        What::Window(id) => (Some(id), None),
        What::Scene(scene) => (None, Some(scene)),
    };
    let on_screen = window.is_none() && scene.is_none();
    if kind == Kind::Video {
        crate::system::check_video()?;
    }
    let state = app.state::<AppState>();
    if state.rec_busy.swap(true, Ordering::SeqCst) {
        return Err("A recording is already running".into());
    }
    state.rec_stop.store(false, Ordering::SeqCst);
    state.rec_cancel.store(false, Ordering::SeqCst);
    state.rec_pause.store(false, Ordering::SeqCst);
    let settings = state.settings.lock().unwrap().clone();

    let place = BarPlace { geom, region, work: work_area(app, geom), outline: on_screen };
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
    } else {
        // The windows below read the kind from it.
        emit(app, RecStatus { state: "countdown", label: countdown.to_string(), ..recording.clone() });
    }
    show_bar(app, geom);
    // A window recording follows the window, so there is no fixed area to outline.
    if place.outline {
        show_edges(app, &place);
        show_grip(app, &place);
    }
    // The webcam lies on what is recorded. A recording of windows does not contain
    // what lies on them, so there it is drawn in.
    let screen = screen_rect(geom);
    match (&scene, window) {
        _ if kind == Kind::Scroll => crate::webcam::clear_stage(app),
        (None, None) => crate::webcam::set_stage(app, geom, region),
        (Some(s), _) => {
            let has_screen = s.sources.iter().any(|s| matches!(s, Source::Monitor(_)));
            crate::webcam::stage_at(app, geom, screen, !has_screen);
        }
        (None, Some(id)) => {
            let at = crate::tools::window_rect(id).unwrap_or(screen);
            crate::webcam::stage_at(app, geom, at, true);
        }
    }
    // With several sources a place on the screen has no fixed place in the picture, so
    // hiding would not be reliable: there are no tools then.
    if kind != Kind::Scroll && scene.is_none() {
        crate::tools::begin(app, geom, region, on_screen, hide);
    }
    crate::tray::set_recording(app, true);
    crate::hotkeys::set_recording(app, true);
    let bar_mode = if kind == Kind::Scroll { BarMode::Full } else { BarMode::parse(&settings.rec_bar) };

    let job = Job { app: app.clone(), geom, region, settings, window, scene };
    std::thread::spawn(move || {
        let app = job.app.clone();
        let go = if countdown > 0 {
            count_down(&app, kind.as_str(), countdown, window_center(window))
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
        crate::webcam::clear_stage(&app);
        crate::tools::end(&app);
        if !matches!(result, Ok(None)) {
            // Saved or failed: the full bar comes back to say so.
            set_bar_mode(&app, BarMode::Full);
        }
        match result {
            Ok(Some(Outcome { path, note })) => {
                crate::history::add(&app, &path);
                emit(&app, RecStatus {
                state: "done",
                kind: kind.as_str(),
                label: format!(
                    "{}{note}",
                    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                ),
                path: Some(path.to_string_lossy().into_owned()),
                max_seconds: 0,
            });
            }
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

/// Middle of the recorded window.
fn window_center(window: Option<isize>) -> Option<(i32, i32)> {
    #[cfg(all(windows, feature = "video-recording"))]
    {
        window.and_then(crate::video_rec::window_center)
    }
    #[cfg(not(all(windows, feature = "video-recording")))]
    {
        let _ = window;
        None
    }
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

    fn geom() -> MonitorGeom {
        MonitorGeom { position: PhysicalPosition::new(0, 0), size: PhysicalSize::new(1920, 1080), scale: 1.0 }
    }

    #[test]
    fn grip_is_never_under_the_taskbar() {
        // Area from the very top down to the taskbar's height: no room above, and
        // below it only the taskbar.
        let region = Region { x: 100, y: 10, w: 800, h: 1020 };
        let place = BarPlace { geom: geom(), region, work: (0, 0, 1920, 1032), outline: true };
        let p = grip_position(&place);
        assert!(p.y >= 0 && p.y + GRIP_SIZE.1 as i32 <= 1032, "{p:?}");
    }

    #[test]
    fn outline_moves_inside_at_the_screen_edge() {
        let full = edge_rects(geom(), Region { x: 0, y: 0, w: 1920, h: 1080 });
        for (x, y, w, h) in full {
            assert!(x >= 0 && y >= 0 && x + w <= 1920 && y + h <= 1080);
        }
        // Elsewhere it stays outside the recorded area.
        let [top, bottom, left, right] = edge_rects(geom(), Region { x: 300, y: 200, w: 400, h: 300 });
        assert_eq!((top.1 + top.3, bottom.1), (200, 500));
        assert_eq!((left.0 + left.2, right.0), (300, 700));
    }

    #[test]
    fn outline_outside_the_area_never_overlaps_it() {
        let r = Region { x: 300, y: 200, w: 400, h: 300 };
        let area = (300, 200, 400, 300);
        assert!(edge_rects(geom(), r).iter().all(|e| !overlaps(*e, area)));
        let full = Region { x: 0, y: 0, w: 1920, h: 1080 };
        assert!(edge_rects(geom(), full).iter().all(|e| overlaps(*e, (0, 0, 1920, 1080))));
    }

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
