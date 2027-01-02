//! Small helper windows: the quick-access launcher (tray left-click) and the
//! alert dialog. Both are created on first use and then hidden/shown.
//!
//! Never call the `show_*` functions on the UI thread: building a WebView
//! window inside an event handler dead-locks on Windows.

use crate::{capture, commands, record, state::{AppState, MonitorGeom}, SETTINGS};
use std::{
    sync::{atomic::Ordering, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const LAUNCHER: &str = "launcher";
pub const ALERT: &str = "alert";

/// Sizes include a 14 px transparent margin for the shadow.
const LAUNCHER_SIZE: (f64, f64) = (400.0, 560.0);
const ALERT_SIZE: (f64, f64) = (340.0, 330.0);

#[derive(Default)]
pub struct PanelState {
    /// Clicking the tray icon first takes focus from the open launcher (which
    /// hides it), then reports the click. This stops it from popping up again.
    launcher_hidden_at: Mutex<Option<Instant>>,
    /// The tray icon was double-clicked: its single clicks must not open the launcher.
    double_click_at: Mutex<Option<Instant>>,
    alert_kind: Mutex<&'static str>,
}

pub fn note_double_click(app: &AppHandle) {
    *app.state::<PanelState>().double_click_at.lock().unwrap() = Some(Instant::now());
    hide_launcher(app);
}

fn double_clicked(app: &AppHandle) -> bool {
    let at = *app.state::<PanelState>().double_click_at.lock().unwrap();
    at.is_some_and(|t| t.elapsed() < Duration::from_millis(1200))
}

fn panel(app: &AppHandle, label: &str, page: &str, title: &str, size: (f64, f64)) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window(label) {
        return Some(w);
    }
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title(title)
        .inner_size(size.0, size.1)
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        // Never part of a screenshot or recording.
        .content_protected(true)
        .build()
        .map_err(|e| log::warn!("{label} window: {e}"))
        .ok()
}

// ---------------------------------------------------------------- launcher --

/// Hotkey: same panel, in the bottom right corner of the current screen.
pub fn toggle_launcher_from_keyboard(app: &AppHandle) {
    if app.get_webview_window(LAUNCHER).is_some_and(|w| w.is_visible().unwrap_or(false)) {
        return hide_launcher(app);
    }
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|c| app.monitor_from_point(c.x, c.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let (p, s) = (m.position(), m.size());
        toggle_launcher(app, PhysicalPosition::new(
            f64::from(p.x + s.width as i32 - 1),
            f64::from(p.y + s.height as i32 - 1),
        ));
    }
}

/// How long a click on the tray icon waits for a second one. Opening the panel at
/// once took the focus, which closed Windows' list of hidden icons (most people
/// have the icon there), so a second click never reached the icon.
fn double_click_wait() -> Duration {
    #[cfg(all(windows, feature = "video-recording"))]
    // SAFETY: no arguments; gives the speed chosen in Windows' mouse settings.
    let ms = u64::from(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() });
    #[cfg(not(all(windows, feature = "video-recording")))]
    let ms = 500;
    // Nearly everyone is much faster than the limit, and the panel should not feel slow.
    Duration::from_millis((ms * 6 / 10).clamp(200, 600))
}

/// Single click on the tray icon: open the panel next to it, or close it.
pub fn tray_click(app: &AppHandle, at: PhysicalPosition<f64>) {
    // The click that closes the open panel first takes its focus away.
    let closed_it = app
        .state::<PanelState>()
        .launcher_hidden_at
        .lock()
        .unwrap()
        .is_some_and(|t| t.elapsed() < Duration::from_millis(350));
    if closed_it {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(double_click_wait());
        toggle_launcher(&app, at);
    });
}

/// Open the panel near `at`, unless a double-click came in between.
pub fn toggle_launcher(app: &AppHandle, at: PhysicalPosition<f64>) {
    if double_clicked(app) {
        return;
    }
    let Some(w) = panel(app, LAUNCHER, "launcher.html", crate::APP_NAME, LAUNCHER_SIZE) else { return };
    let monitor = app.monitor_from_point(at.x, at.y).ok().flatten().or_else(|| app.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let s = m.scale_factor();
        let (pw, ph) = ((LAUNCHER_SIZE.0 * s) as i32, (LAUNCHER_SIZE.1 * s) as i32);
        let area = m.work_area();
        let gap = 0; // the window has its own margin
        let (left, top) = (area.position.x + gap, area.position.y + gap);
        let right = area.position.x + area.size.width as i32 - pw - gap;
        let bottom = area.position.y + area.size.height as i32 - ph - gap;
        let x = (at.x as i32 - pw / 2).clamp(left, right.max(left));
        // Taskbar at the top → open below it, otherwise above.
        let y = if (at.y as i32) < area.position.y + area.size.height as i32 / 2 { top } else { bottom.max(top) };
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    // Building the window takes a moment, in which the second click may have come.
    if double_clicked(app) {
        return;
    }
    let _ = w.show();
    let _ = w.set_focus();
    let _ = w.emit_to(LAUNCHER, "launcher:open", ());
    crate::updater::check_soon(app);
}

pub fn hide_launcher(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LAUNCHER) {
        if w.is_visible().unwrap_or(false) {
            *app.state::<PanelState>().launcher_hidden_at.lock().unwrap() = Some(Instant::now());
            let _ = w.hide();
        }
    }
}

/// Run a launcher tile. `delay` (seconds) applies to the screenshot actions.
#[tauri::command]
pub async fn launcher_run(app: AppHandle, window: WebviewWindow, action: String, delay: u8) -> Result<(), String> {
    hide_launcher(&app);
    match action.as_str() {
        "capture" | "instant" | "scroll" | "text" | "gif" | "videoArea" => {
            // Started from Settings: get that window out of the picture.
            if window.label() == SETTINGS {
                let _ = window.hide();
            }
            std::thread::spawn(move || {
                // Let the panel disappear before the screen is grabbed.
                std::thread::sleep(Duration::from_millis(220));
                if delay > 0 && !record::countdown_for_shot(&app, delay.min(30)) {
                    return;
                }
                match action.as_str() {
                    // Opens in the editor first; the hotkey saves at once.
                    "instant" if !app.state::<AppState>().rec_busy.load(Ordering::SeqCst) => {
                        capture::start_with_intent(&app, Some("full".into()));
                    }
                    "instant" => capture::instant_save(&app),
                    "scroll" | "text" | "gif" => capture::start_with_intent(&app, Some(action)),
                    "videoArea" => capture::start_with_intent(&app, Some("video".into())),
                    _ => capture::start_area_capture(&app),
                }
            });
            Ok(())
        }
        "video" => {
            commands::show_picker(&app);
            Ok(())
        }
        "screenshots" => commands::open_save_folder(app),
        "videos" => commands::open_video_folder(app).await,
        "quit" => {
            request_quit(&app);
            Ok(())
        }
        // Everything else is a page of the app window: "home", "recent", "updates"…
        page => {
            commands::show_settings(&app);
            let _ = app.emit_to(SETTINGS, "settings:pane", page.to_string());
            Ok(())
        }
    }
}

#[tauri::command]
pub fn close_launcher(app: AppHandle) {
    hide_launcher(&app);
}

// ------------------------------------------------------------------- alert --

/// `kind`: "discard" (throw the recording away?) or "quit" (while recording).
fn show_alert(app: &AppHandle, kind: &'static str) {
    *app.state::<PanelState>().alert_kind.lock().unwrap() = kind;
    let Some(w) = panel(app, ALERT, "alert.html", crate::APP_NAME, ALERT_SIZE) else {
        // Never leave the user stuck without an answer.
        return perform(app, kind);
    };
    let geom: Option<MonitorGeom> = app.state::<AppState>().bar_place.lock().unwrap().as_ref().map(|p| p.geom);
    if let Some(g) = geom {
        let (pw, ph) = ((ALERT_SIZE.0 * g.scale) as i32, (ALERT_SIZE.1 * g.scale) as i32);
        let _ = w.set_position(PhysicalPosition::new(
            g.position.x + (g.size.width as i32 - pw) / 2,
            g.position.y + (g.size.height as i32 - ph) / 2,
        ));
    }
    let _ = w.emit_to(ALERT, "alert:show", kind);
    let _ = w.show();
    let _ = w.set_focus();
}

fn perform(app: &AppHandle, kind: &str) {
    match kind {
        "discard" => {
            record::request_cancel(app);
            record::hide_all(app);
        }
        "quit" => app.exit(0),
        _ => {}
    }
}

#[tauri::command]
pub fn alert_kind(app: AppHandle) -> String {
    app.state::<PanelState>().alert_kind.lock().unwrap().to_string()
}

#[tauri::command]
pub async fn alert_answer(app: AppHandle, confirmed: bool, suppress: bool) {
    let kind = *app.state::<PanelState>().alert_kind.lock().unwrap();
    if let Some(w) = app.get_webview_window(ALERT) {
        let _ = w.hide();
    }
    if !confirmed {
        return;
    }
    if suppress && kind == "discard" {
        let mut settings = app.state::<AppState>().settings.lock().unwrap().clone();
        settings.confirm_discard = false;
        if let Err(e) = crate::settings::persist(&app, &settings) {
            log::warn!("{e}");
        }
        *app.state::<AppState>().settings.lock().unwrap() = settings;
        let _ = app.emit_to(SETTINGS, "settings:changed", ());
    }
    perform(&app, kind);
}

/// ✕ on the recording toolbar: ask first (unless switched off or counting down).
pub fn request_discard(app: &AppHandle) {
    let state = app.state::<AppState>();
    let running = state.rec_busy.load(Ordering::SeqCst);
    let ask = state.settings.lock().unwrap().confirm_discard;
    let live = record::last_status(app).is_some_and(|s| s.state == "recording" || s.state == "paused");
    if running && ask && live {
        show_alert(app, "discard");
    } else {
        perform(app, "discard");
    }
}

pub fn request_quit(app: &AppHandle) {
    if app.state::<AppState>().rec_busy.load(Ordering::SeqCst) {
        show_alert(app, "quit");
    } else {
        app.exit(0);
    }
}
