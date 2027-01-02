//! Screen capture + overlay lifecycle.

use crate::{
    output,
    state::{AppState, MonitorGeom},
    OVERLAY,
};
use std::{sync::atomic::Ordering, time::Duration};
use tauri::{AppHandle, Emitter, Manager};

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

struct Target {
    frame: Frame,
    geom: MonitorGeom,
}

/// Capture the monitor that currently contains the mouse cursor.
fn capture_monitor_under_cursor(app: &AppHandle) -> Result<Target, String> {
    let cursor = app.cursor_position().map_err(|e| e.to_string())?;
    let (cx, cy) = (cursor.x.round() as i32, cursor.y.round() as i32);

    // Tauri gives us the geometry we place the overlay window with (physical px).
    let monitor = app
        .monitor_from_point(cursor.x, cursor.y)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())
        .ok_or("No monitor found")?;

    // xcap does the pixel grab.
    let xmon = match xcap::Monitor::from_point(cx, cy) {
        Ok(m) => m,
        Err(_) => xcap::Monitor::all()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|m| m.is_primary().unwrap_or(false))
            .ok_or("No primary monitor")?,
    };
    let img = xmon.capture_image().map_err(|e| e.to_string())?;

    Ok(Target {
        frame: Frame {
            width: img.width(),
            height: img.height(),
            rgba: img.into_raw(),
        },
        geom: MonitorGeom {
            position: *monitor.position(),
            size: *monitor.size(),
            scale: monitor.scale_factor(),
        },
    })
}

/// Move/resize the overlay only when needed: resizing a WebView makes it
/// repaint, which showed up as a flicker every time the hotkey was pressed.
pub fn place_overlay(window: &tauri::WebviewWindow, geom: MonitorGeom) {
    if window.outer_position().ok() != Some(geom.position) {
        let _ = window.set_position(geom.position);
    }
    if window.inner_size().ok() != Some(geom.size) {
        let _ = window.set_size(geom.size);
    }
    // Windows moves a window that arrives on a screen with another scaling.
    if window.outer_position().ok() != Some(geom.position) {
        let _ = window.set_position(geom.position);
    }
}

/// Hotkey / tray entry point: grab the screen and open the selection overlay.
pub fn start_area_capture(app: &AppHandle) {
    start_with_intent(app, None);
}

/// Same, but with an `intent`: "gif", "video", "scroll" and "text" run as soon as an
/// area is selected, "full" opens the editor with the whole screen selected.
pub fn start_with_intent(app: &AppHandle, intent: Option<String>) {
    let state = app.state::<AppState>();
    // While recording, the capture hotkey means "stop recording".
    if state.rec_busy.load(Ordering::SeqCst) {
        if intent.is_none() {
            crate::record::request_stop(app);
        }
        return;
    }
    // Ignore repeated presses while the overlay is already up.
    if state.overlay_busy.swap(true, Ordering::SeqCst) {
        if let Some(w) = app.get_webview_window(OVERLAY) {
            let _ = w.set_focus();
        }
        return;
    }

    *state.intent.lock().unwrap() = intent;
    let target = match capture_monitor_under_cursor(app) {
        Ok(t) => t,
        Err(err) => {
            log::error!("capture failed: {err}");
            state.overlay_busy.store(false, Ordering::SeqCst);
            return;
        }
    };

    let Some(window) = app.get_webview_window(OVERLAY) else {
        state.overlay_busy.store(false, Ordering::SeqCst);
        return;
    };

    let (w, h) = (target.frame.width, target.frame.height);
    *state.frame.lock().unwrap() = Some(target.frame);
    *state.capture_geometry.lock().unwrap() = Some(target.geom);

    place_overlay(&window, target.geom);
    // The frontend pulls the pixels, paints, then calls `overlay_ready`
    // which shows the window. This avoids flashing a stale frame.
    let _ = window.emit("capture:new", (w, h));
    watch_overlay(app);
}

/// The overlay page waits hidden, sometimes for days. If it does not answer
/// (Windows put it to sleep, or it crashed), every later hotkey press would find
/// a capture "in progress" and do nothing. So: load the page again, which picks
/// up the waiting picture; if that does not help either, give up on this capture.
fn watch_overlay(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mine = state.capture_count.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let stuck = || {
            state.overlay_busy.load(Ordering::SeqCst)
                && state.capture_count.load(Ordering::SeqCst) == mine
                && !app.get_webview_window(OVERLAY).is_some_and(|w| w.is_visible().unwrap_or(false))
        };
        std::thread::sleep(Duration::from_millis(2500));
        if !stuck() {
            return;
        }
        log::warn!("the capture window did not answer; loading it again");
        if let Some(w) = app.get_webview_window(OVERLAY) {
            let _ = w.reload();
        }
        std::thread::sleep(Duration::from_secs(6));
        if stuck() {
            log::error!("the capture window still does not answer");
            release(&app);
        }
    });
}

/// Hotkey entry point: capture the screen under the cursor and save it silently.
pub fn instant_save(app: &AppHandle) {
    let target = match capture_monitor_under_cursor(app) {
        Ok(t) => t,
        Err(err) => {
            log::error!("instant capture failed: {err}");
            return;
        }
    };
    let settings = app.state::<AppState>().settings.lock().unwrap().clone();
    let mut f = target.frame;
    crate::mark::on_shot(app, &settings, &mut f.rgba, f.width, f.height);
    match output::encode_rgba(&f.rgba, f.width, f.height, &settings) {
        Ok(bytes) => {
            match output::save_into_folder(app, &bytes, &settings) {
                Ok(path) => crate::history::add(app, &path),
                Err(e) => log::error!("instant save failed: {e}"),
            }
        }
        Err(e) => log::error!("encode failed: {e}"),
    }
}

/// Called after the overlay hides: free the (potentially ~30 MB) frame.
pub fn release(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.frame.lock().unwrap().take();
    state.overlay_busy.store(false, Ordering::SeqCst);
}
