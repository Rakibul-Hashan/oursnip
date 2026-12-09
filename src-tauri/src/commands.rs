//! IPC commands called from the overlay and settings windows.

use crate::{
    capture, hotkeys, output,
    record::{self, Kind, RecStatus, Region},
    updater::{self, UpdateStatus},
    settings::{self, Settings},
    state::AppState,
    SETTINGS,
};
use serde::Serialize;
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Manager, State, WebviewWindow,
};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

fn raw_body<'a>(request: &'a Request<'_>) -> Result<&'a [u8], String> {
    match request.body() {
        InvokeBody::Raw(data) => Ok(data),
        _ => Err("Expected a binary payload".into()),
    }
}

/// Header-prefixed raw RGBA: [width u32 LE][height u32 LE][pixels...].
/// The frame is moved out of state so the memory is freed once sent.
#[tauri::command]
pub fn get_capture(state: State<'_, AppState>) -> Result<Response, String> {
    let frame = state.frame.lock().unwrap().take().ok_or("No capture pending")?;
    let mut buf = Vec::with_capacity(8 + frame.rgba.len());
    buf.extend_from_slice(&frame.width.to_le_bytes());
    buf.extend_from_slice(&frame.height.to_le_bytes());
    buf.extend_from_slice(&frame.rgba);
    Ok(Response::new(buf))
}

#[tauri::command]
pub fn overlay_ready(window: WebviewWindow, state: State<'_, AppState>) {
    if let Some(geom) = *state.capture_geometry.lock().unwrap() {
        capture::place_overlay(&window, geom);
    }
    let _ = window.set_always_on_top(true);
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command]
pub fn close_overlay(app: AppHandle, window: WebviewWindow) {
    let _ = window.hide();
    capture::release(&app);
}

/// Body: [width u32 LE][height u32 LE][rgba...]
#[tauri::command]
pub fn copy_image(request: Request<'_>) -> Result<(), String> {
    let data = raw_body(&request)?;
    if data.len() < 8 {
        return Err("Payload too short".into());
    }
    let w = u32::from_le_bytes(data[0..4].try_into().unwrap());
    let h = u32::from_le_bytes(data[4..8].try_into().unwrap());
    output::copy_rgba(&data[8..], w, h)
}

#[tauri::command]
pub fn copy_text(text: String) -> Result<(), String> {
    output::copy_text(&text)
}

/// Body: already-encoded PNG/JPG bytes from the editor.
/// Returns the saved path, or `None` if the user cancelled the dialog.
/// ("Copy after save" is done by the editor with raw pixels — no decoder needed here.)
#[tauri::command]
pub async fn save_image(
    app: AppHandle,
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<Option<String>, String> {
    let bytes = raw_body(&request)?.to_vec();
    let settings = app.state::<AppState>().settings.lock().unwrap().clone();

    let path = if settings.ask_save_location {
        let dir = settings.resolved_save_dir(&app);
        let _ = std::fs::create_dir_all(&dir);
        let ext = settings.extension();
        let filter_name = if ext == "jpg" { "JPEG image" } else { "PNG image" };
        // Drop always-on-top so the native dialog can never end up hidden.
        let _ = window.set_always_on_top(false);
        let picked = app
            .dialog()
            .file()
            .set_parent(&window)
            .set_directory(&dir)
            .set_file_name(output::timestamp_name(ext))
            .add_filter(filter_name, &[ext])
            .blocking_save_file();
        let _ = window.set_always_on_top(true);
        let Some(picked) = picked else { return Ok(None) };
        let path = picked.into_path().map_err(|e| e.to_string())?;
        std::fs::write(&path, &bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
        path
    } else {
        output::save_into_folder(&app, &bytes, &settings)?
    };
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Only http(s) links leave the app (upload results, search pages).
#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only web links can be opened".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Optional modules compiled into this build.
#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct Features {
    gif: bool,
    scrolling: bool,
    auto_update: bool,
}

fn features() -> Features {
    Features {
        gif: record::feature_enabled(Kind::Gif),
        scrolling: record::feature_enabled(Kind::Scroll),
        auto_update: cfg!(feature = "auto-update"),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    settings: Settings,
    features: Features,
    resolved_save_dir: String,
    settings_file: String,
    hotkey_errors: Vec<String>,
    version: String,
}

#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, AppState>) -> SettingsPayload {
    let settings = state.settings.lock().unwrap().clone();
    SettingsPayload {
        resolved_save_dir: settings.resolved_save_dir(&app).to_string_lossy().into_owned(),
        settings_file: settings::settings_path(&app)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        hotkey_errors: state.hotkey_errors.lock().unwrap().clone(),
        version: app.package_info().version.to_string(),
        features: features(),
        settings,
    }
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<SettingsPayload, String> {
    let settings = settings.sanitized();
    let errors = hotkeys::apply(&app, &settings);

    let autolaunch = app.autolaunch();
    let currently = autolaunch.is_enabled().unwrap_or(false);
    if settings.autostart != currently {
        let res = if settings.autostart { autolaunch.enable() } else { autolaunch.disable() };
        res.map_err(|e| format!("Start with system: {e}"))?;
    }

    settings::persist(&app, &settings)?;
    *state.settings.lock().unwrap() = settings;
    *state.hotkey_errors.lock().unwrap() = errors;
    Ok(get_settings(app.clone(), state))
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle, window: WebviewWindow) -> Option<String> {
    app.dialog()
        .file()
        .set_parent(&window)
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn open_save_folder(app: AppHandle) -> Result<(), String> {
    let dir = app.state::<AppState>().settings.lock().unwrap().resolved_save_dir(&app);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_settings(app: AppHandle) {
    show_settings(&app);
}

pub fn show_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(SETTINGS) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[derive(Serialize)]
pub struct OverlayConfig {
    settings: Settings,
    features: Features,
}

/// Settings + compiled-in modules, so the overlay shows the right buttons.
#[tauri::command]
pub fn overlay_config(state: State<'_, AppState>) -> OverlayConfig {
    OverlayConfig {
        settings: state.settings.lock().unwrap().clone(),
        features: features(),
    }
}

// ------------------------------------------------- GIF / scrolling capture --

// async: these create windows, which must not happen inside a sync command on Windows.
#[tauri::command]
pub async fn start_gif(app: AppHandle, region: Region) -> Result<(), String> {
    record::start(&app, Kind::Gif, region)
}

#[tauri::command]
pub async fn start_scroll(app: AppHandle, region: Region) -> Result<(), String> {
    record::start(&app, Kind::Scroll, region)
}

/// Returns true when the recording is now paused.
#[tauri::command]
pub async fn toggle_pause(app: AppHandle) -> bool {
    record::toggle_pause(&app)
}

#[tauri::command]
pub async fn stop_recording(app: AppHandle) {
    record::request_stop(&app);
}

#[tauri::command]
pub async fn cancel_recording(app: AppHandle) {
    record::request_cancel(&app);
}

/// async: runs off the UI thread so the click is handled even while the UI
/// thread is still busy finishing up a capture.
#[tauri::command]
pub async fn close_recbar(app: AppHandle) {
    if !app.state::<AppState>().rec_busy.load(std::sync::atomic::Ordering::SeqCst) {
        record::hide_all(&app);
    }
}

#[tauri::command]
pub fn rec_status(app: AppHandle) -> Option<RecStatus> {
    record::last_status(&app)
}

/// Only the file the last recording produced may be opened from the bar.
fn last_result_path(app: &AppHandle) -> Result<String, String> {
    record::last_status(app)
        .and_then(|s| s.path)
        .ok_or_else(|| "No recording to open".into())
}

#[tauri::command]
pub async fn open_result(app: AppHandle) -> Result<(), String> {
    let path = last_result_path(&app)?;
    app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reveal_result(app: AppHandle) -> Result<(), String> {
    let path = last_result_path(&app)?;
    tauri_plugin_opener::reveal_item_in_dir(path).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ updates --

#[tauri::command]
pub async fn check_update(app: AppHandle) -> UpdateStatus {
    updater::check(&app, true).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    updater::install(&app).await
}

#[tauri::command]
pub fn update_status(app: AppHandle) -> UpdateStatus {
    updater::current(&app)
}
