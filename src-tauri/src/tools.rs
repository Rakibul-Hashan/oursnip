//! Tools for use during a recording: hide parts of the picture, draw, write.
//!
//! - The *board* is a clear window over the recorded area. What is drawn on it is
//!   on the screen, so it gets into the recording by itself.
//! - *Hidden parts* are only pixelated in the recording; the user still sees
//!   everything. The *shield* window shows where they are and is never recorded.
//!   A hidden part belongs to the window under it and moves with it, or stays at
//!   its place on the screen.
//! - The *tools bar* has the buttons. It is never recorded either.

use crate::{
    record::{keep_out_of_captures, place_exact, raise, Rect, Region},
    settings,
    state::{AppState, MonitorGeom},
};
use serde::{Deserialize, Serialize};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const BOARD: &str = "recboard";
pub const SHIELD: &str = "recshield";
pub const BAR: &str = "rectools";

/// CSS pixels, with room for the shadow. The page asks for its real width (`tools_fit`).
const BAR_SIZE: (f64, f64) = (660.0, 68.0);
const MAX_PARTS: usize = 20;

/// A picture from the screen is a little older than the position Windows reports,
/// so a place stays hidden this long after the window has left it.
const LINGER: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Pixelate,
    Blur,
    /// Nothing can be guessed from it.
    Solid,
}

/// Saved in the settings, changed by the commands here only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ToolPrefs {
    pub color: String,
    pub width: u8,
    pub style: Style,
    /// New hidden parts move with the window under them.
    pub stick: bool,
}

impl Default for ToolPrefs {
    fn default() -> Self {
        Self { color: "#ff1e1e".into(), width: 4, style: Style::Pixelate, stick: true }
    }
}

impl ToolPrefs {
    pub fn sanitized(mut self) -> Self {
        if self.color.len() != 7 || !self.color.starts_with('#') || !self.color[1..].bytes().all(|c| c.is_ascii_hexdigit()) {
            self.color = Self::default().color;
        }
        self.width = self.width.clamp(2, 20);
        self
    }
}

// ------------------------------------------------------------ hidden parts --

/// A part that is hidden in the recording.
#[derive(Debug, Clone)]
struct Part {
    id: u32,
    /// Absolute physical pixels. For a part on a window: where it was last.
    at: Rect,
    /// The window it belongs to.
    window: Option<OnWindow>,
    style: Style,
    /// Where it was lately.
    trail: Vec<(Rect, Instant)>,
}

/// Place of a part on its window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnWindow {
    pub id: isize,
    /// Distance from the window's corner.
    pub x: i32,
    pub y: i32,
    /// Width of the window when it was last seen, to scale a picture of it.
    pub width: i32,
}

/// Something to hide in this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cover {
    /// Absolute physical pixels.
    pub at: Rect,
    /// False while its window is minimized or behind another one. A recording of
    /// that window alone still shows it, so there it must stay hidden.
    pub on_screen: bool,
    pub style: Style,
    pub window: Option<OnWindow>,
}

impl Cover {
    /// Where to hide it in a picture (`drawn` pixels wide) of window `id`.
    /// `absolute` is used for a part that does not belong to any window.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn in_window(&self, id: isize, drawn: u32, absolute: impl Fn(Rect) -> (f64, f64, f64, f64)) -> Option<(f64, f64, f64, f64)> {
        match self.window {
            None => Some(absolute(self.at)),
            Some(w) if w.id == id => {
                let k = f64::from(drawn) / f64::from(w.width.max(1));
                let n = |v: i32| f64::from(v) * k;
                Some((n(w.x), n(w.y), n(self.at.2), n(self.at.3)))
            }
            Some(_) => None, // on another window, so not in this picture
        }
    }
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.0.min(b.0), a.1.min(b.1));
    (x, y, (a.0 + a.2).max(b.0 + b.2) - x, (a.1 + a.3).max(b.1 + b.3) - y)
}

impl Part {
    /// `now_at`: where it is, or None if its window cannot be seen at the moment.
    /// Returns everything to hide: also the way from where it just was.
    fn step(&mut self, now_at: Option<Rect>, now: Instant) -> Option<Rect> {
        if let Some(at) = now_at {
            self.at = at;
            match self.trail.last_mut() {
                Some(last) if last.0 == at => last.1 = now,
                _ => self.trail.push((at, now)),
            }
        }
        self.trail.retain(|(_, t)| now.saturating_duration_since(*t) < LINGER);
        self.trail.iter().map(|(r, _)| *r).reduce(union)
    }
}

// ------------------------------------------------------------------- state --

/// The running recording.
#[derive(Debug, Clone, Copy)]
struct Session {
    geom: MonitorGeom,
    /// Recorded area in absolute physical pixels; for a window: its whole screen.
    area: Rect,
    /// What is drawn on the screen gets into the recording.
    can_draw: bool,
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    /// Counts recordings, so the pages know when to start afresh.
    number: u32,
    open: bool,
    tool: String,
    parts: Vec<Part>,
    next_id: u32,
    /// Things on the board.
    ink: u32,
}

#[derive(Default)]
pub struct ToolState(Mutex<Inner>);

#[derive(Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
struct PartInfo {
    id: u32,
    /// Physical pixels from the corner of the area.
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    on_window: bool,
}

/// What the pages need to know.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    session: u32,
    running: bool,
    open: bool,
    tool: String,
    can_draw: bool,
    prefs: ToolPrefs,
    parts: Vec<PartInfo>,
    ink: u32,
}

fn prefs(app: &AppHandle) -> ToolPrefs {
    app.state::<AppState>().settings.lock().unwrap().tools.clone()
}

fn info(app: &AppHandle) -> ToolInfo {
    let prefs = prefs(app);
    let state = app.state::<ToolState>();
    let inner = state.0.lock().unwrap();
    let corner = inner.session.map_or((0, 0), |s| (s.area.0, s.area.1));
    ToolInfo {
        session: inner.number,
        running: inner.session.is_some(),
        open: inner.open,
        tool: inner.tool.clone(),
        can_draw: inner.session.is_some_and(|s| s.can_draw),
        prefs,
        parts: inner
            .parts
            .iter()
            .map(|p| PartInfo {
                id: p.id,
                x: p.at.0 - corner.0,
                y: p.at.1 - corner.1,
                w: p.at.2,
                h: p.at.3,
                on_window: p.window.is_some(),
            })
            .collect(),
        ink: inner.ink,
    }
}

fn announce(app: &AppHandle) {
    let _ = app.emit("tools:state", info(app));
}

// ----------------------------------------------------------------- windows --

/// Never call this from a page's synchronous command: it may create the window.
fn window(app: &AppHandle, label: &str, page: &str, title: &str, takes_keys: bool) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window(label) {
        return Some(w);
    }
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title(title)
        .inner_size(BAR_SIZE.0, BAR_SIZE.1)
        .decorations(false)
        .resizable(cfg!(not(windows))) // GTK cannot give a fixed window another size
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .always_on_top(true)
        // Typing goes on in the app that is being recorded.
        .focusable(takes_keys)
        .focused(false)
        .visible(false)
        .content_protected(label != BOARD)
        .build()
        .map_err(|e| log::warn!("{label} window: {e}"))
        .ok()
}

fn hide(app: &AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.hide();
    }
}

fn draws(tool: &str) -> bool {
    matches!(tool, "pen" | "marker" | "arrow" | "rect" | "text")
}

fn show_over(w: &WebviewWindow, at: Rect, active: bool) {
    place_exact(w, at);
    if !w.is_visible().unwrap_or(false) {
        let _ = w.show();
        place_exact(w, at);
    }
    // Clicks go through to the apps below unless its tool is chosen.
    let _ = w.set_ignore_cursor_events(!active);
}

/// Bring the windows in line with the state.
fn refresh(app: &AppHandle) {
    let (session, open, tool, parts, ink) = {
        let state = app.state::<ToolState>();
        let i = state.0.lock().unwrap();
        (i.session, i.open, i.tool.clone(), i.parts.len(), i.ink)
    };
    let Some(session) = session else {
        for label in [BOARD, SHIELD, BAR] {
            hide(app, label);
        }
        return announce(app);
    };

    let drawing = draws(&tool) && session.can_draw;
    if drawing || ink > 0 {
        if let Some(w) = window(app, BOARD, "recboard.html", "OurSnip board", true) {
            show_over(&w, session.area, drawing);
        }
    } else {
        hide(app, BOARD);
    }

    let hiding = tool == "hide";
    if hiding || parts > 0 {
        if let Some(w) = window(app, SHIELD, "recshield.html", "OurSnip hidden parts", false) {
            show_over(&w, session.area, hiding);
            // Where Windows cannot leave it out, its frames would be recorded.
            if !keep_out_of_captures(&w) && !hiding {
                let _ = w.hide();
            }
        }
    } else {
        hide(app, SHIELD);
    }

    if open {
        if let Some(w) = window(app, BAR, "rectools.html", "OurSnip tools", false) {
            if !w.is_visible().unwrap_or(false) {
                let at = bar_rect(app, &session);
                place_exact(&w, at);
                let _ = w.show();
                place_exact(&w, at);
                keep_out_of_captures(&w);
            }
        }
    } else {
        hide(app, BAR);
    }
    raise(app, &[crate::webcam::BUBBLE, crate::webcam::CONTROLS, crate::record::RECBAR, BAR]);
    announce(app);
}

/// Above the recording toolbar, or below it when there is no room.
fn bar_rect(app: &AppHandle, session: &Session) -> Rect {
    let g = session.geom;
    let s = g.scale.max(0.5);
    let size = ((BAR_SIZE.0 * s).round() as i32, (BAR_SIZE.1 * s).round() as i32);
    let toolbar = app.get_webview_window(crate::record::RECBAR).and_then(|w| {
        let (p, z) = (w.outer_position().ok()?, w.outer_size().ok()?);
        Some((p.x, p.y, z.width as i32, z.height as i32))
    });
    next_to(toolbar, size, (g.position.x, g.position.y, g.size.width as i32, g.size.height as i32))
}

fn next_to(toolbar: Option<Rect>, (w, h): (i32, i32), screen: Rect) -> Rect {
    let (sx, sy, sw, sh) = screen;
    let (x, y, tw, th) = toolbar.unwrap_or((sx + sw / 2, sy + sh - h, 0, 0));
    let left = (x + (tw - w) / 2).clamp(sx, (sx + sw - w).max(sx));
    let top = if y - h >= sy { y - h } else { y + th };
    (left, top.clamp(sy, (sy + sh - h).max(sy)), w, h)
}

// ----------------------------------------------------------------- session --

/// A recording starts. `hide`: parts marked beforehand, relative to the screen.
/// `window`: only this window is recorded (drawings would not be in the picture).
pub fn begin(app: &AppHandle, geom: MonitorGeom, region: Region, can_draw: bool, hide: &[Region]) {
    let p = geom.position;
    let prefs = prefs(app);
    {
        let state = app.state::<ToolState>();
        let mut i = state.0.lock().unwrap();
        let number = i.number + 1;
        *i = Inner {
            session: Some(Session {
                geom,
                area: (p.x + region.x as i32, p.y + region.y as i32, region.w as i32, region.h as i32),
                can_draw,
            }),
            number,
            tool: "none".into(),
            ..Inner::default()
        };
        for r in hide.iter().take(MAX_PARTS) {
            let at = (p.x + r.x as i32, p.y + r.y as i32, r.w as i32, r.h as i32);
            i.next_id += 1;
            let id = i.next_id;
            i.parts.push(new_part(id, at, &prefs, !can_draw));
        }
    }
    if !hide.is_empty() {
        refresh(app);
    } else {
        announce(app);
    }
    watch(app);
}

/// `windows`: only windows are recorded, so a place on the screen means nothing.
fn new_part(id: u32, at: Rect, prefs: &ToolPrefs, windows: bool) -> Part {
    let window = (prefs.stick || windows).then(|| anchor(at)).flatten();
    Part { id, at, window, style: prefs.style, trail: Vec::new() }
}

pub fn end(app: &AppHandle) {
    {
        let state = app.state::<ToolState>();
        let mut i = state.0.lock().unwrap();
        *i = Inner { number: i.number, tool: "none".into(), ..Inner::default() };
    }
    refresh(app);
}

/// The toolbar collapses or hides: put the tools away. Drawings and hidden parts stay.
pub fn tuck(app: &AppHandle) {
    {
        let state = app.state::<ToolState>();
        let mut i = state.0.lock().unwrap();
        if !i.open && i.tool == "none" {
            return;
        }
        i.open = false;
        i.tool = "none".into();
    }
    refresh(app);
}

/// The recorded area was dragged. Drawings go with it; hidden parts belong to what
/// is on the screen and stay.
pub fn move_area(app: &AppHandle, left: i32, top: i32) {
    {
        let state = app.state::<ToolState>();
        let mut i = state.0.lock().unwrap();
        let Some(s) = i.session.as_mut() else { return };
        (s.area.0, s.area.1) = (left, top);
    }
    for label in [BOARD, SHIELD] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_position(tauri::PhysicalPosition::new(left, top));
        }
    }
    announce(app);
}

/// Where a part is now. None = its window is minimized, closed or behind another one.
fn locate(p: &mut Part) -> Option<Rect> {
    let Some(w) = p.window.as_mut() else { return Some(p.at) };
    let (x, y, width, _) = window_rect(w.id)?;
    w.width = width;
    let at = (x + w.x, y + w.y, p.at.2, p.at.3);
    (!covered(w.id, at)).then_some(at)
}

/// Everything to hide in the next frame. Called for every frame of a recording.
pub fn covers(app: &AppHandle) -> Vec<Cover> {
    let state = app.state::<ToolState>();
    let mut i = state.0.lock().unwrap();
    let now = Instant::now();
    i.parts
        .iter_mut()
        .map(|p| {
            let at = locate(p);
            let seen = p.step(at, now);
            Cover { at: seen.unwrap_or(p.at), on_screen: seen.is_some(), style: p.style, window: p.window }
        })
        .collect()
}

/// Moves the frames on the screen along with their windows, and keeps the bars
/// above the board, which comes to the front when it is clicked.
fn watch(app: &AppHandle) {
    let app = app.clone();
    let number = app.state::<ToolState>().0.lock().unwrap().number;
    std::thread::spawn(move || {
        let mut last: Vec<PartInfo> = Vec::new();
        for turn in 0u32.. {
            std::thread::sleep(Duration::from_millis(50));
            let active = {
                let state = app.state::<ToolState>();
                let mut i = state.0.lock().unwrap();
                if i.session.is_none() || i.number != number {
                    return;
                }
                for p in &mut i.parts {
                    if let Some(at) = locate(p) {
                        p.at = at;
                    }
                }
                i.tool != "none"
            };
            let parts = info(&app).parts;
            if parts != last {
                last = parts;
                announce(&app);
            }
            if active && turn % 6 == 0 {
                raise(&app, &[crate::record::RECBAR, BAR]);
            }
        }
    });
}

// ---------------------------------------------------------------- commands --

#[tauri::command]
pub fn tools_state(app: AppHandle) -> ToolInfo {
    info(&app)
}

#[derive(Deserialize, Default)]
pub struct Change {
    open: Option<bool>,
    tool: Option<String>,
    color: Option<String>,
    width: Option<u8>,
    style: Option<Style>,
    stick: Option<bool>,
}

#[tauri::command]
pub async fn tools_set(app: AppHandle, change: Change) {
    let saved = {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        let mut t = settings.tools.clone();
        t.color = change.color.unwrap_or(t.color);
        t.width = change.width.unwrap_or(t.width);
        t.style = change.style.unwrap_or(t.style);
        t.stick = change.stick.unwrap_or(t.stick);
        t = t.sanitized();
        let changed = t != settings.tools;
        settings.tools = t;
        changed.then(|| settings.clone())
    };
    if let Some(settings) = saved {
        if let Err(e) = settings::persist(&app, &settings) {
            log::warn!("tools settings: {e}");
        }
    }
    {
        let state = app.state::<ToolState>();
        let mut i = state.0.lock().unwrap();
        let Some(session) = i.session else { return };
        if let Some(tool) = change.tool {
            i.tool = if tool == "hide" || (session.can_draw && draws(&tool)) { tool } else { "none".into() };
            i.open = true;
        }
        if let Some(open) = change.open {
            i.open = open;
            if !open {
                i.tool = "none".into();
            }
        }
        // Another look for everything that is hidden.
        if let Some(style) = change.style {
            i.parts.iter_mut().for_each(|p| p.style = style);
        }
    }
    refresh(&app);
}

/// The bar is as wide as its buttons, so no clear part of its window catches clicks.
#[tauri::command]
pub async fn tools_fit(app: AppHandle, width: f64) {
    let session = app.state::<ToolState>().0.lock().unwrap().session;
    let (Some(session), Some(w)) = (session, app.get_webview_window(BAR)) else { return };
    let (Ok(at), Ok(size)) = (w.outer_position(), w.outer_size()) else { return };
    let scale = w.scale_factor().unwrap_or(1.0);
    let (sx, sw) = (session.geom.position.x, session.geom.size.width as i32);
    let wide = ((width.clamp(200.0, 1600.0) * scale).round() as i32).min(sw);
    let old = size.width as i32;
    if wide != old {
        let left = (at.x + (old - wide) / 2).clamp(sx, sx + sw - wide);
        place_exact(&w, (left, at.y, wide, size.height as i32));
    }
}

/// Undo or clear: "undo", "clear". Hidden parts when that tool is chosen, else drawings.
#[tauri::command]
pub async fn tools_do(app: AppHandle, what: String) {
    let hiding = {
        let state = app.state::<ToolState>();
        let mut i = state.0.lock().unwrap();
        let hiding = i.tool == "hide" || i.ink == 0;
        if hiding && what == "clear" {
            i.parts.clear();
        } else if hiding {
            i.parts.pop();
        }
        hiding
    };
    if hiding {
        refresh(&app);
    } else {
        let _ = app.emit_to(BOARD, "tools:do", what);
    }
}

/// How many things are on the board.
#[tauri::command]
pub async fn tools_ink(app: AppHandle, count: u32) {
    let before = std::mem::replace(&mut app.state::<ToolState>().0.lock().unwrap().ink, count);
    if (before == 0) == (count == 0) {
        announce(&app);
    } else {
        refresh(&app);
    }
}

/// Add (`id` 0), move or resize, or remove (`w` 0) a hidden part. The place is in
/// physical pixels from the corner of the area. `done`: the mouse was released.
#[tauri::command]
pub async fn tools_part(app: AppHandle, id: u32, x: i32, y: i32, w: i32, h: i32, done: bool) -> u32 {
    let prefs = prefs(&app);
    let (id, count_changed) = {
        let state = app.state::<ToolState>();
        let mut i = state.0.lock().unwrap();
        let Some(session) = i.session else { return 0 };
        let at = (session.area.0 + x, session.area.1 + y, w, h);
        if id == 0 {
            if w < 4 || h < 4 || i.parts.len() >= MAX_PARTS {
                return 0;
            }
            i.next_id += 1;
            let id = i.next_id;
            i.parts.push(new_part(id, at, &prefs, !session.can_draw));
            (id, true)
        } else if w <= 0 || h <= 0 {
            i.parts.retain(|p| p.id != id);
            (id, true)
        } else {
            let Some(p) = i.parts.iter_mut().find(|p| p.id == id) else { return 0 };
            // While it is dragged it belongs to the screen.
            p.at = at;
            p.window = if done && (prefs.stick || !session.can_draw) { anchor(at) } else { None };
            (id, false)
        }
    };
    if count_changed {
        refresh(&app);
    } else {
        announce(&app);
    }
    id
}

// ------------------------------------------------------------- the windows --

#[cfg(all(windows, feature = "video-recording"))]
mod desktop {
    use super::Rect;
    use windows::{
        core::BOOL,
        Win32::{
            Foundation::{HWND, LPARAM, RECT},
            Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
            UI::WindowsAndMessaging::{
                EnumWindows, GetClassNameW, GetWindowLongPtrW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
                GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_TRANSPARENT,
            },
        },
    };

    fn handle(id: isize) -> HWND {
        HWND(id as *mut std::ffi::c_void)
    }

    /// The visible frame, without the invisible resize borders. None = not on the screen.
    pub fn rect(id: isize) -> Option<Rect> {
        let hwnd = handle(id);
        let (mut r, mut cloaked) = (RECT::default(), 0u32);
        // SAFETY: each call writes one value of the size given; a closed window only makes them fail.
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return None;
            }
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
            if cloaked != 0 {
                return None; // on another virtual desktop
            }
            DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32).ok()?;
        }
        (r.right > r.left && r.bottom > r.top).then_some((r.left, r.top, r.right - r.left, r.bottom - r.top))
    }

    /// Windows of other apps from front to back, until `f` returns true.
    fn walk(mut f: impl FnMut(isize) -> bool) {
        unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
            // SAFETY: `data` is the closure below, which outlives the call.
            let f = unsafe { &mut *(data.0 as *mut &mut dyn FnMut(isize) -> bool) };
            let mut pid = 0;
            // SAFETY: plain queries.
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() {
                    return true.into();
                }
                GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
            }
            (pid == std::process::id() || !f(hwnd.0 as isize)).into()
        }
        let mut f: &mut dyn FnMut(isize) -> bool = &mut f;
        // SAFETY: EnumWindows returns before `f` goes away. (It reports an error when stopped early.)
        let _ = unsafe { EnumWindows(Some(each), LPARAM((&raw mut f) as isize)) };
    }

    fn style(id: isize) -> u32 {
        // SAFETY: plain query.
        unsafe { GetWindowLongPtrW(handle(id), GWL_EXSTYLE) as u32 }
    }

    /// The window at a point. None on the desktop itself.
    pub fn at(x: i32, y: i32) -> Option<isize> {
        let mut found = None;
        walk(|id| {
            let hit = style(id) & WS_EX_TRANSPARENT.0 == 0
                && rect(id).is_some_and(|r| x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3);
            if hit {
                found = Some(id);
            }
            hit
        });
        let mut name = [0u16; 32];
        // SAFETY: the buffer's length is passed along.
        let n = unsafe { GetClassNameW(handle(found?), &mut name) } as usize;
        let name = String::from_utf16_lossy(&name[..n]);
        found.filter(|_| !matches!(name.as_str(), "Progman" | "WorkerW"))
    }

    /// Another window lies completely over this place.
    pub fn covered(id: isize, r: Rect) -> bool {
        let mut yes = false;
        walk(|other| {
            if other == id {
                return true;
            }
            yes = style(other) & (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0) == 0
                && rect(other).is_some_and(|o| o.0 <= r.0 && o.1 <= r.1 && o.0 + o.2 >= r.0 + r.2 && o.1 + o.3 >= r.1 + r.3);
            yes
        });
        yes
    }
}

#[cfg(all(windows, feature = "video-recording"))]
pub use desktop::rect as window_rect;
#[cfg(all(windows, feature = "video-recording"))]
use desktop::covered;

/// The window under the middle of a part, and the part's place on it.
fn anchor(at: Rect) -> Option<OnWindow> {
    #[cfg(all(windows, feature = "video-recording"))]
    {
        let id = desktop::at(at.0 + at.2 / 2, at.1 + at.3 / 2)?;
        let r = desktop::rect(id)?;
        Some(OnWindow { id, x: at.0 - r.0, y: at.1 - r.1, width: r.2 })
    }
    #[cfg(not(all(windows, feature = "video-recording")))]
    {
        let _ = at;
        None
    }
}

#[cfg(not(all(windows, feature = "video-recording")))]
pub fn window_rect(_: isize) -> Option<Rect> {
    None
}

#[cfg(not(all(windows, feature = "video-recording")))]
fn covered(_: isize, _: Rect) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(at: Rect) -> Part {
        Part { id: 1, at, window: None, style: Style::Pixelate, trail: Vec::new() }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_still_part_is_hidden_exactly() {
        let (mut p, t) = (part((10, 20, 100, 30)), Instant::now());
        for i in 0..100 {
            assert_eq!(p.step(Some((10, 20, 100, 30)), t + ms(i * 16)), Some((10, 20, 100, 30)));
        }
        assert_eq!(p.trail.len(), 1, "memory does not grow");
    }

    #[test]
    fn a_moving_window_leaves_no_gap() {
        let (mut p, t) = (part((0, 0, 100, 30)), Instant::now());
        p.step(Some((0, 0, 100, 30)), t);
        // The picture may still show the old place, or anything on the way.
        assert_eq!(p.step(Some((400, 50, 100, 30)), t + ms(16)), Some((0, 0, 500, 80)));
        assert_eq!(p.step(Some((400, 50, 100, 30)), t + ms(200)), Some((0, 0, 500, 80)));
        // Later only the new place.
        assert_eq!(p.step(Some((400, 50, 100, 30)), t + ms(400)), Some((400, 50, 100, 30)));
    }

    #[test]
    fn a_window_that_disappears_stays_hidden_for_a_moment() {
        let (mut p, t) = (part((0, 0, 100, 30)), Instant::now());
        p.step(Some((0, 0, 100, 30)), t);
        assert!(p.step(None, t + ms(100)).is_some());
        assert_eq!(p.step(None, t + ms(400)), None);
        // And is hidden again in the very first frame after it came back.
        assert_eq!(p.step(Some((5, 5, 100, 30)), t + ms(900)), Some((5, 5, 100, 30)));
    }

    #[test]
    fn a_recorded_window_keeps_its_hidden_parts_while_minimized() {
        let on = OnWindow { id: 7, x: 100, y: 40, width: 800 };
        let c = Cover { at: (600, 340, 200, 30), on_screen: false, style: Style::Solid, window: Some(on) };
        // The picture of the window is twice as large as the window (another scaling).
        let never = |_| unreachable!();
        assert_eq!(c.in_window(7, 1600, never), Some((200.0, 80.0, 400.0, 60.0)));
        assert_eq!(c.in_window(8, 1600, never), None);
        let free = Cover { window: None, ..c };
        assert_eq!(free.in_window(8, 1600, |r| (f64::from(r.0), 0.0, 1.0, 1.0)), Some((600.0, 0.0, 1.0, 1.0)));
    }

    #[test]
    fn the_bar_finds_room() {
        let screen = (0, 0, 1920, 1080);
        // Normal: right above the toolbar.
        assert_eq!(next_to(Some((697, 940, 526, 92)), (660, 68), screen), (630, 872, 660, 68));
        // Toolbar dragged to the top left: below it, and on the screen.
        assert_eq!(next_to(Some((0, 10, 526, 92)), (660, 68), screen), (0, 102, 660, 68));
    }
}
