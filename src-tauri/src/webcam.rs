//! Webcam picture in recordings: a small window that lies on the recorded area,
//! so it gets into the picture by itself and looks the same while recording.
//! It can be dragged and resized at any time; its buttons are in a second window
//! that is never recorded.

use crate::{
    record::{keep_out_of_captures, place_exact, Rect},
    settings,
    state::{AppState, MonitorGeom},
    OVERLAY,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{atomic::Ordering, Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{
    ipc::{InvokeBody, Request},
    AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

pub const BUBBLE: &str = "webcam";
pub const CONTROLS: &str = "webcamctl";

/// Window of the buttons in CSS pixels, with room for the shadow. See webcamctl.css.
const CONTROLS_SIZE: (f64, f64) = (472.0, 64.0);
const SIZE: (f64, f64) = (90.0, 900.0);
/// The buttons stay this long after the mouse left.
const LINGER: Duration = Duration::from_millis(900);

/// Saved in the settings, changed by the commands here only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Webcam {
    pub on: bool,
    /// Name of the camera; empty = the first one.
    pub device: String,
    /// "circle", "square", "rect", "portrait", "hexagon" or "blob".
    pub shape: String,
    /// CSS pixels; a wide shape has the same surface as a square of this size.
    pub size: f64,
    /// Like a mirror, as people are used to.
    pub mirror: bool,
    pub border: bool,
    /// Place in the recorded area: 0 = left / top, 1 = right / bottom.
    pub x: f64,
    pub y: f64,
}

impl Default for Webcam {
    fn default() -> Self {
        Self {
            on: false,
            device: String::new(),
            shape: "circle".into(),
            size: 200.0,
            mirror: true,
            border: true,
            x: 0.97,
            y: 0.95,
        }
    }
}

/// Width : height.
fn aspect(shape: &str) -> Option<f64> {
    Some(match shape {
        "circle" | "square" | "blob" => 1.0,
        "hexagon" => 0.866,
        "rect" => 16.0 / 9.0,
        "portrait" => 3.0 / 4.0,
        _ => return None,
    })
}

fn fraction(v: f64, fallback: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { fallback }
}

impl Webcam {
    pub fn sanitized(mut self) -> Self {
        let fresh = Self::default();
        if aspect(&self.shape).is_none() {
            self.shape = fresh.shape;
        }
        self.size = if self.size.is_finite() { self.size.clamp(SIZE.0, SIZE.1) } else { fresh.size };
        self.x = fraction(self.x, fresh.x);
        self.y = fraction(self.y, fresh.y);
        self
    }

    /// Where the window belongs. Always completely inside the recorded area.
    fn rect(&self, stage: &Stage) -> Rect {
        let (bx, by, bw, bh) = stage.area;
        let side = aspect(&self.shape).unwrap_or(1.0).sqrt();
        let (w, h) = (self.size * stage.scale * side, self.size * stage.scale / side);
        let fit = (0.9 * f64::from(bw) / w).min(0.9 * f64::from(bh) / h).min(1.0);
        let (w, h) = (((w * fit).round() as i32).max(1), ((h * fit).round() as i32).max(1));
        let at = |from: i32, room: i32, part: f64| from + (f64::from(room.max(0)) * part).round() as i32;
        (at(bx, bw - w, self.x), at(by, bh - h, self.y), w, h)
    }

    /// Put the top left corner there, as far as the area allows.
    fn move_to(&mut self, stage: &Stage, left: i32, top: i32) {
        let (_, _, w, h) = self.rect(stage);
        let (bx, by, bw, bh) = stage.area;
        let part = |at: i32, from: i32, room: i32, old: f64| {
            if room > 0 { (f64::from(at - from) / f64::from(room)).clamp(0.0, 1.0) } else { old }
        };
        self.x = part(left, bx, bw - w, self.x);
        self.y = part(top, by, bh - h, self.y);
    }

    /// Grow or shrink around a point (normally the middle).
    fn resize_around(&mut self, stage: &Stage, size: f64, center: (i32, i32)) {
        self.size = size.clamp(SIZE.0, SIZE.1);
        let (_, _, w, h) = self.rect(stage);
        self.move_to(stage, center.0 - w / 2, center.1 - h / 2);
    }
}

fn middle((x, y, w, h): Rect) -> (i32, i32) {
    (x + w / 2, y + h / 2)
}

/// What is being recorded, or about to be.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stage {
    /// Absolute physical pixels.
    area: Rect,
    /// The whole screen, for the buttons.
    screen: Rect,
    scale: f64,
    /// The recording does not contain what lies on the screen here (it is of one
    /// window, or of several), so the page sends its pictures to be drawn into it.
    send: bool,
}

/// One picture of the webcam, cut to its shape.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct CamFrame {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    /// To notice a new one.
    pub number: u64,
    at: Instant,
}

#[cfg_attr(not(windows), allow(dead_code))]
/// The newest picture and its place as parts (0 to 1) of the recorded area.
pub struct CamPicture {
    pub frame: Arc<CamFrame>,
    pub place: (f64, f64, f64, f64),
}

#[derive(Debug, Clone, Copy)]
enum Grab {
    /// Cursor to top left corner.
    Move(i32, i32),
    /// Size, distance of the cursor from the middle, and the middle itself.
    Resize(f64, f64, (i32, i32)),
}

#[derive(Default)]
struct Inner {
    stage: Option<Stage>,
    grab: Option<Grab>,
    /// Counts mouse visits, so that only the last one hides the buttons.
    visit: u64,
    devices: Vec<String>,
    problem: String,
    frame: Option<Arc<CamFrame>>,
    frames: u64,
}

#[derive(Default)]
pub struct CamState(Mutex<Inner>);

/// What all pages with webcam controls need to know.
#[derive(Serialize, Clone)]
pub struct CamInfo {
    cam: Webcam,
    /// There is an area to show it on.
    staged: bool,
    /// The camera should be running.
    live: bool,
    /// Its pictures are wanted.
    send: bool,
    devices: Vec<String>,
    problem: String,
}

fn config(app: &AppHandle) -> Webcam {
    app.state::<AppState>().settings.lock().unwrap().webcam.clone()
}

fn stage(app: &AppHandle) -> Option<Stage> {
    app.state::<CamState>().0.lock().unwrap().stage
}

fn info(app: &AppHandle) -> CamInfo {
    let cam = config(app);
    let state = app.state::<CamState>();
    let inner = state.0.lock().unwrap();
    let staged = inner.stage.is_some();
    let send = cam.on && inner.stage.is_some_and(|s| s.send);
    CamInfo { staged, live: staged && cam.on, send, cam, devices: inner.devices.clone(), problem: inner.problem.clone() }
}

fn announce(app: &AppHandle) {
    let _ = app.emit("webcam:state", info(app));
}

fn save(app: &AppHandle) {
    let settings = app.state::<AppState>().settings.lock().unwrap().clone();
    if let Err(e) = settings::persist(app, &settings) {
        log::warn!("webcam settings: {e}");
    }
}

// ----------------------------------------------------------------- windows --

/// Never call this from a page's synchronous command: it may create the window.
fn window(app: &AppHandle, label: &str, page: &str, title: &str) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window(label) {
        return Some(w);
    }
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title(title)
        .inner_size(CONTROLS_SIZE.0, CONTROLS_SIZE.1)
        .decorations(false)
        // (GTK cannot give a fixed window another size.)
        .resizable(cfg!(not(windows)))
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .always_on_top(true)
        // Keys keep going to the app that is being recorded.
        .focusable(false)
        .focused(false)
        .visible(false);
    // Above the selection overlay, also after a click on that.
    #[cfg(windows)]
    let builder = match app.get_webview_window(OVERLAY) {
        Some(overlay) => builder.owner(&overlay).map_err(|e| log::warn!("{label} window: {e}")).ok()?,
        None => builder,
    };
    #[cfg(not(windows))]
    let _ = OVERLAY;
    builder.build().map_err(|e| log::warn!("{label} window: {e}")).ok()
}

/// Bring the windows in line with the settings and the recorded area.
fn refresh(app: &AppHandle) {
    let cam = config(app);
    let Some(stage) = stage(app).filter(|_| cam.on) else {
        for label in [BUBBLE, CONTROLS] {
            if let Some(w) = app.get_webview_window(label) {
                let _ = w.hide();
            }
        }
        announce(app); // the camera goes off
        return;
    };
    if let Some(w) = window(app, BUBBLE, "webcam.html", "OurSnip webcam") {
        let r = cam.rect(&stage);
        place_exact(&w, r);
        if !w.is_visible().unwrap_or(false) {
            let _ = w.show();
            place_exact(&w, r);
        }
    }
    // Created now, because showing it later must be quick.
    let _ = window(app, CONTROLS, "webcamctl.html", "OurSnip webcam controls");
    place_controls(app, &cam, &stage);
    announce(app);
}

/// The buttons go below the picture, or above it, or inside at the bottom.
fn controls_rect(bubble: Rect, screen: Rect, scale: f64) -> Rect {
    let (w, h) = ((CONTROLS_SIZE.0 * scale).round() as i32, (CONTROLS_SIZE.1 * scale).round() as i32);
    let (bx, by, bw, bh) = bubble;
    let (sx, sy, sw, sh) = screen;
    let x = (bx + (bw - w) / 2).clamp(sx, (sx + sw - w).max(sx));
    let y = if by + bh + h <= sy + sh {
        by + bh
    } else if by - h >= sy {
        by - h
    } else {
        by + bh - h
    };
    (x, y, w, h)
}

fn place_controls(app: &AppHandle, cam: &Webcam, stage: &Stage) {
    if let Some(w) = app.get_webview_window(CONTROLS) {
        place_exact(&w, controls_rect(cam.rect(stage), stage.screen, stage.scale));
    }
}

/// After a drag step: same screen, so only what changed is touched (no flicker).
fn follow(app: &AppHandle, cam: &Webcam, stage: &Stage, resized: bool) {
    let r = cam.rect(stage);
    let Some(w) = app.get_webview_window(BUBBLE) else { return };
    if resized {
        place_exact(&w, r);
    } else {
        let _ = w.set_position(PhysicalPosition::new(r.0, r.1));
    }
    if let Some(c) = app.get_webview_window(CONTROLS) {
        let (x, y, ..) = controls_rect(r, stage.screen, stage.scale);
        let _ = c.set_position(PhysicalPosition::new(x, y));
    }
}

// ------------------------------------------------------------------- stage --

/// The area (relative to the screen) that is or will be recorded.
pub fn set_stage(app: &AppHandle, geom: MonitorGeom, area: crate::record::Region) {
    let p = geom.position;
    stage_at(app, geom, (p.x + area.x as i32, p.y + area.y as i32, area.w as i32, area.h as i32), false);
}

/// The same for a place in absolute pixels. `send`: see `Stage`.
pub fn stage_at(app: &AppHandle, geom: MonitorGeom, area: Rect, send: bool) {
    let p = geom.position;
    let next = Stage {
        area,
        screen: (p.x, p.y, geom.size.width as i32, geom.size.height as i32),
        scale: geom.scale.max(0.5),
        send,
    };
    if app.state::<CamState>().0.lock().unwrap().stage.replace(next) != Some(next) {
        refresh(app);
    }
}

/// The recorded window moved or changed its size.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn follow_window(app: &AppHandle, geom: MonitorGeom, r: Rect) {
    match stage(app).filter(|s| s.send) {
        Some(s) if s.area == r => {}
        Some(s) if (s.area.2, s.area.3) == (r.2, r.3) => move_stage(app, r.0, r.1),
        Some(_) => stage_at(app, geom, r, true),
        None => {}
    }
}

/// For recordings that the picture has to be drawn into.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn picture(app: &AppHandle) -> Option<CamPicture> {
    let stage = stage(app).filter(|s| s.send)?;
    let cam = config(app);
    if !cam.on {
        return None;
    }
    let frame = app.state::<CamState>().0.lock().unwrap().frame.clone()?;
    if frame.at.elapsed() > Duration::from_secs(3) {
        return None; // the camera stopped
    }
    Some(CamPicture { frame, place: parts(cam.rect(&stage), stage.area) })
}

fn parts(r: Rect, area: Rect) -> (f64, f64, f64, f64) {
    let (w, h) = (f64::from(area.2.max(1)), f64::from(area.3.max(1)));
    (f64::from(r.0 - area.0) / w, f64::from(r.1 - area.1) / h, f64::from(r.2) / w, f64::from(r.3) / h)
}

/// The recorded area was dragged: the picture goes with it.
pub fn move_stage(app: &AppHandle, left: i32, top: i32) {
    let cam = config(app);
    let stage = {
        let state = app.state::<CamState>();
        let mut inner = state.0.lock().unwrap();
        let Some(stage) = inner.stage.as_mut() else { return };
        (stage.area.0, stage.area.1) = (left, top);
        *stage
    };
    if cam.on {
        follow(app, &cam, &stage, false);
    }
}

/// Nothing to record any more: hide it and switch the camera off.
pub fn clear_stage(app: &AppHandle) {
    let had = {
        let state = app.state::<CamState>();
        let mut inner = state.0.lock().unwrap();
        inner.grab = None;
        inner.frame = None;
        inner.stage.take().is_some()
    };
    if had {
        refresh(app);
    }
}

// ---------------------------------------------------------------- commands --

#[tauri::command]
pub fn webcam_state(app: AppHandle) -> CamInfo {
    info(&app)
}

#[derive(Deserialize, Default)]
pub struct Change {
    on: Option<bool>,
    device: Option<String>,
    shape: Option<String>,
    /// Factor, e.g. 1.15.
    grow: Option<f64>,
    mirror: Option<bool>,
    border: Option<bool>,
}

/// Change some of the webcam settings; the rest stays.
#[tauri::command]
pub async fn webcam_set(app: AppHandle, change: Change) -> CamInfo {
    let stage = stage(&app);
    {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        let mut cam = settings.webcam.clone();
        let center = stage.map(|s| middle(cam.rect(&s)));
        cam.on = change.on.unwrap_or(cam.on);
        cam.device = change.device.unwrap_or(cam.device);
        cam.shape = change.shape.unwrap_or(cam.shape);
        cam.mirror = change.mirror.unwrap_or(cam.mirror);
        cam.border = change.border.unwrap_or(cam.border);
        cam.size *= change.grow.unwrap_or(1.0);
        cam = cam.sanitized();
        if let (Some(stage), Some(center)) = (stage, center) {
            let size = cam.size;
            cam.resize_around(&stage, size, center); // stays where it is
        }
        settings.webcam = cam;
    }
    save(&app);
    refresh(&app);
    info(&app)
}

/// While the options bar is open: where the picture will be. None = no area.
#[tauri::command]
pub async fn webcam_stage(app: AppHandle, region: Option<crate::record::Region>) {
    let state = app.state::<AppState>();
    if state.rec_busy.load(Ordering::SeqCst) {
        return; // the recording decides
    }
    let geom = *state.capture_geometry.lock().unwrap();
    match (region, geom) {
        (Some(r), Some(geom)) => set_stage(&app, geom, r),
        _ => clear_stage(&app),
    }
}

/// Drag (`what` = "move") or resize ("size") with the real cursor. `phase`:
/// "start", "move" or "end". Runs on the UI thread, in order.
#[tauri::command]
pub fn webcam_drag(app: AppHandle, state: State<'_, CamState>, what: String, phase: String) {
    let Ok(cursor) = app.cursor_position() else { return };
    let cursor = (cursor.x.round() as i32, cursor.y.round() as i32);
    let Some(stage) = stage(&app) else { return };
    let distance = |c: (i32, i32)| f64::from(cursor.0 - c.0).hypot(f64::from(cursor.1 - c.1)).max(1.0);
    let mut cam = config(&app);

    if phase == "start" {
        let r = cam.rect(&stage);
        // A picture shrunk to fit starts from the size it really has.
        let shown = f64::from(r.2).hypot(f64::from(r.3));
        let full = cam.size * stage.scale * {
            let a = aspect(&cam.shape).unwrap_or(1.0);
            (a + 1.0 / a).sqrt()
        };
        let grab = if what == "size" {
            Grab::Resize(cam.size * (shown / full).min(1.0), distance(middle(r)), middle(r))
        } else {
            Grab::Move(cursor.0 - r.0, cursor.1 - r.1)
        };
        state.0.lock().unwrap().grab = Some(grab);
        return;
    }
    let grab = {
        let mut inner = state.0.lock().unwrap();
        if phase == "end" { inner.grab.take() } else { inner.grab }
    };
    let Some(grab) = grab else { return };
    let resized = match grab {
        Grab::Move(dx, dy) => {
            cam.move_to(&stage, cursor.0 - dx, cursor.1 - dy);
            false
        }
        Grab::Resize(size, from, center) => {
            cam.resize_around(&stage, size * distance(center) / from, center);
            true
        }
    };
    follow(&app, &cam, &stage, resized);
    app.state::<AppState>().settings.lock().unwrap().webcam = cam;
    if phase == "end" {
        std::thread::spawn(move || save(&app));
    }
}

/// The mouse is over the picture or its buttons, or has left them.
#[tauri::command]
pub fn webcam_hover(app: AppHandle, state: State<'_, CamState>, inside: bool) {
    let visit = {
        let mut inner = state.0.lock().unwrap();
        inner.visit += 1;
        inner.visit
    };
    std::thread::spawn(move || {
        let Some(w) = app.get_webview_window(CONTROLS) else { return };
        if !inside {
            std::thread::sleep(LINGER);
        }
        let state = app.state::<CamState>();
        {
            let inner = state.0.lock().unwrap();
            if inner.visit != visit || (!inside && inner.grab.is_some()) {
                return;
            }
        }
        let (cam, stage) = (config(&app), stage(&app));
        let Some(stage) = stage.filter(|_| inside && cam.on) else {
            let _ = w.hide();
            return;
        };
        if w.is_visible().unwrap_or(false) {
            return;
        }
        place_controls(&app, &cam, &stage);
        let _ = w.show();
        // On old Windows versions it cannot be kept out of a running recording.
        if !keep_out_of_captures(&w) && app.state::<AppState>().rec_busy.load(Ordering::SeqCst) {
            let _ = w.hide();
        }
    });
}

/// Body: [width u32 LE][height u32 LE][rgba...], the picture cut to its shape.
#[tauri::command]
pub async fn webcam_frame(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(data) = request.body() else { return Err("Expected a picture".into()) };
    let size = |i: usize| data.get(i..i + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (w, h) = (size(0), size(4));
    if w == 0 || h == 0 || w > 2000 || h > 2000 || data.len() != 8 + w as usize * h as usize * 4 {
        return Err("Broken picture".into());
    }
    let state = app.state::<CamState>();
    let mut inner = state.0.lock().unwrap();
    if inner.stage.is_some_and(|s| s.send) {
        inner.frames += 1;
        let number = inner.frames;
        inner.frame = Some(Arc::new(CamFrame { w, h, rgba: data[8..].to_vec(), number, at: Instant::now() }));
    }
    Ok(())
}

/// What the camera page found out.
#[tauri::command]
pub fn webcam_report(app: AppHandle, state: State<'_, CamState>, devices: Vec<String>, problem: String) {
    {
        let mut inner = state.0.lock().unwrap();
        if !devices.is_empty() {
            inner.devices = devices;
        }
        inner.problem = problem;
    }
    announce(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage() -> Stage {
        // An area on a second screen, left of the main one, at 150 %.
        Stage { area: (-2000, 100, 1200, 800), screen: (-2560, 0, 2560, 1440), scale: 1.5, send: false }
    }

    fn inside(r: Rect, s: &Stage) -> bool {
        let a = s.area;
        r.0 >= a.0 && r.1 >= a.1 && r.0 + r.2 <= a.0 + a.2 && r.1 + r.3 <= a.1 + a.3
    }

    #[test]
    fn stays_in_the_recorded_area() {
        for shape in ["circle", "square", "rect", "portrait", "hexagon", "blob"] {
            for size in [90.0, 200.0, 900.0] {
                let mut cam = Webcam { shape: shape.into(), size, ..Webcam::default() };
                assert!(inside(cam.rect(&stage()), &stage()), "{shape} {size}");
                cam.move_to(&stage(), 99_999, -99_999);
                assert!(inside(cam.rect(&stage()), &stage()), "{shape} {size}");
                assert_eq!((cam.x, cam.y), (1.0, 0.0));
            }
        }
    }

    #[test]
    fn follows_the_mouse_exactly() {
        let mut cam = Webcam::default();
        cam.move_to(&stage(), -1500, 300);
        assert_eq!(cam.rect(&stage()), (-1500, 300, 300, 300));
    }

    #[test]
    fn grows_around_its_middle() {
        let mut cam = Webcam::default();
        cam.move_to(&stage(), -1500, 300);
        cam.resize_around(&stage(), 300.0, (-1350, 450));
        assert_eq!(cam.rect(&stage()), (-1575, 225, 450, 450));
        // At the edge it moves inwards instead of leaving the picture.
        cam.resize_around(&stage(), 300.0, (-2000, 100));
        assert_eq!(cam.rect(&stage()), (-2000, 100, 450, 450));
    }

    #[test]
    fn same_place_in_another_area() {
        let cam = Webcam { x: 1.0, y: 1.0, ..Webcam::default() };
        let small = Stage { area: (0, 0, 200, 120), screen: (0, 0, 1920, 1080), scale: 1.0, send: false };
        let (x, y, w, h) = cam.rect(&small);
        assert_eq!((w, h, x + w, y + h), (108, 108, 200, 120));
    }

    #[test]
    fn same_place_in_the_video_as_on_the_window() {
        assert_eq!(parts((300, 250, 100, 100), (100, 50, 1000, 400)), (0.2, 0.5, 0.1, 0.25));
    }

    #[test]
    fn buttons_stay_on_the_screen() {
        let screen = (0, 0, 1920, 1080);
        assert_eq!(controls_rect((800, 300, 200, 200), screen, 1.0), (664, 500, 472, 64));
        // Bottom right corner: above, and pushed to the left.
        assert_eq!(controls_rect((1720, 880, 200, 200), screen, 1.0), (1448, 816, 472, 64));
        // As tall as the screen: on the picture.
        assert_eq!(controls_rect((500, 20, 900, 1040), screen, 1.0).1, 996);
    }

    #[test]
    fn repairs_broken_settings() {
        let cam: Webcam = serde_json::from_str(r#"{"shape":"star","size":5,"x":7}"#).unwrap();
        let cam = cam.sanitized();
        assert_eq!((cam.shape.as_str(), cam.size, cam.x), ("circle", 90.0, 1.0));
    }
}
