//! IPC commands called from the overlay and settings windows.

use crate::{
    capture, hotkeys, output,
    record::{self, Kind, RecStatus, Region},
    scene::{Layout, Scene, Source},
    updater::{self, UpdateStatus},
    settings::{self, Settings},
    state::{AppState, MonitorGeom},
    PICKER, SETTINGS,
};
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Emitter, Manager, State, WebviewWindow,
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
    if !app.state::<AppState>().rec_busy.load(Ordering::SeqCst) {
        crate::webcam::clear_stage(&app); // cancelled
    }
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
    crate::history::add(&app, &path);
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
    video: bool,
    auto_update: bool,
}

fn features() -> Features {
    Features {
        gif: record::feature_enabled(Kind::Gif),
        scrolling: record::feature_enabled(Kind::Scroll),
        video: record::feature_enabled(Kind::Video),
        auto_update: cfg!(feature = "auto-update"),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    settings: Settings,
    features: Features,
    resolved_save_dir: String,
    resolved_video_dir: String,
    settings_file: String,
    hotkey_errors: Vec<String>,
    version: String,
    just_updated: bool,
}

#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, AppState>) -> SettingsPayload {
    let settings = state.settings.lock().unwrap().clone();
    SettingsPayload {
        resolved_save_dir: settings.resolved_save_dir(&app).to_string_lossy().into_owned(),
        resolved_video_dir: settings.resolved_video_dir(&app).to_string_lossy().into_owned(),
        settings_file: settings::settings_path(&app)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        hotkey_errors: state.hotkey_errors.lock().unwrap().clone(),
        version: app.package_info().version.to_string(),
        features: features(),
        just_updated: state.just_updated.load(Ordering::Relaxed),
        settings,
    }
}

/// "What's new" was closed.
#[tauri::command]
pub fn dismiss_whats_new(state: State<'_, AppState>) {
    state.just_updated.store(false, Ordering::Relaxed);
}

/// Simple or detailed settings.
#[tauri::command]
pub async fn set_advanced(app: AppHandle, advanced: bool) -> Result<(), String> {
    let settings = {
        let state = app.state::<AppState>();
        let mut s = state.settings.lock().unwrap();
        s.advanced = advanced;
        s.clone()
    };
    settings::persist(&app, &settings)
}

/// Names of the connected microphones.
#[tauri::command]
pub async fn microphones() -> Vec<String> {
    #[cfg(all(windows, feature = "video-recording"))]
    {
        crate::video_rec::microphones()
    }
    #[cfg(not(all(windows, feature = "video-recording")))]
    {
        Vec::new()
    }
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<SettingsPayload, String> {
    let mut settings = settings.sanitized();
    settings.keep_switches(&state.settings.lock().unwrap());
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
pub fn get_theme(state: State<'_, AppState>) -> String {
    state.settings.lock().unwrap().theme.clone()
}

/// Light or dark, for all windows at once.
#[tauri::command]
pub async fn set_theme(app: AppHandle, theme: String) -> Result<(), String> {
    let settings = {
        let state = app.state::<AppState>();
        let mut s = state.settings.lock().unwrap();
        s.theme = if theme == "light" { "light".into() } else { "dark".into() };
        s.clone()
    };
    apply_theme(&app, &settings.theme);
    settings::persist(&app, &settings)
}

/// Title bars and window backgrounds (what shows before a page has painted),
/// then the pages themselves.
pub fn apply_theme(app: &AppHandle, theme: &str) {
    app.set_theme(Some(if theme == "light" { tauri::Theme::Light } else { tauri::Theme::Dark }));
    for label in [SETTINGS, crate::PICKER] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_background_color(Some(page_color(theme)));
        }
    }
    let _ = app.emit("theme:changed", theme);
}

fn page_color(theme: &str) -> tauri::window::Color {
    if theme == "light" {
        tauri::window::Color(244, 245, 247, 255)
    } else {
        tauri::window::Color(29, 31, 35, 255)
    }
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
pub async fn open_video_folder(app: AppHandle) -> Result<(), String> {
    let dir = app.state::<AppState>().settings.lock().unwrap().resolved_video_dir(&app);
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
    updater::check_soon(app);
}

#[derive(Serialize)]
pub struct OverlayConfig {
    settings: Settings,
    features: Features,
    /// Run this action right after the first selection (from the launcher).
    intent: Option<String>,
}

/// Settings + compiled-in modules, so the overlay shows the right buttons.
#[tauri::command]
pub fn overlay_config(state: State<'_, AppState>) -> OverlayConfig {
    OverlayConfig {
        settings: state.settings.lock().unwrap().clone(),
        features: features(),
        intent: state.intent.lock().unwrap().take(),
    }
}

// ------------------------------------------------- GIF / scrolling capture --

// async: these create windows, which must not happen inside a sync command on Windows.
#[tauri::command]
pub async fn start_gif(app: AppHandle, region: Region, hide: Option<Vec<Region>>) -> Result<(), String> {
    record::start(&app, Kind::Gif, region, &hide.unwrap_or_default())
}

#[tauri::command]
pub async fn start_scroll(app: AppHandle, region: Region) -> Result<(), String> {
    record::start(&app, Kind::Scroll, region, &[])
}

#[tauri::command]
pub async fn start_video(app: AppHandle, region: Region, hide: Option<Vec<Region>>) -> Result<(), String> {
    record::start(&app, Kind::Video, region, &hide.unwrap_or_default())
}

// ------------------------------------------------------------ video sources --

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    index: usize,
    name: String,
    width: u32,
    height: u32,
    primary: bool,
}

#[derive(Serialize)]
pub struct VideoSources {
    monitors: Vec<MonitorInfo>,
    #[cfg(all(windows, feature = "video-recording"))]
    windows: Vec<crate::video_rec::WindowInfo>,
    #[cfg(not(all(windows, feature = "video-recording")))]
    windows: Vec<()>,
}

fn geom_of(m: &tauri::Monitor) -> MonitorGeom {
    MonitorGeom { position: *m.position(), size: *m.size(), scale: m.scale_factor() }
}

/// Monitors and open windows, for the "Record video" picker.
#[tauri::command]
pub async fn video_sources(app: AppHandle) -> VideoSources {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    let monitors = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(index, m)| MonitorInfo {
            index,
            name: m.name().cloned().unwrap_or_else(|| format!("Screen {}", index + 1)),
            width: m.size().width,
            height: m.size().height,
            primary: Some(*m.position()) == primary,
        })
        .collect();
    VideoSources {
        monitors,
        #[cfg(all(windows, feature = "video-recording"))]
        windows: crate::video_rec::list_windows(),
        #[cfg(not(all(windows, feature = "video-recording")))]
        windows: Vec::new(),
    }
}

fn close_picker(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(PICKER) {
        let _ = w.close();
    }
}

#[tauri::command]
pub async fn start_video_monitor(app: AppHandle, index: usize) -> Result<(), String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let m = monitors.get(index).ok_or("That screen is no longer connected")?;
    let geom = geom_of(m);
    close_picker(&app);
    record::start_video(&app, geom, None)
}

#[tauri::command]
pub async fn start_video_window(app: AppHandle, id: isize) -> Result<(), String> {
    #[cfg(all(windows, feature = "video-recording"))]
    {
        let (x, y) = crate::video_rec::window_center(id).ok_or("That window is no longer open")?;
        let monitor = app
            .monitor_from_point(f64::from(x), f64::from(y))
            .ok()
            .flatten()
            .or_else(|| app.primary_monitor().ok().flatten())
            .ok_or("No screen found")?;
        let geom = geom_of(&monitor);
        close_picker(&app);
        record::start_video(&app, geom, Some(id))
    }
    #[cfg(not(all(windows, feature = "video-recording")))]
    {
        let _ = (app, id);
        Err("This build does not include video recording".into())
    }
}

/// Several windows and screens in one video.
#[tauri::command]
pub async fn start_video_scene(app: AppHandle, sources: Vec<Source>, layout: Layout) -> Result<(), String> {
    if sources.len() < 2 || sources.len() > crate::scene::MAX_SOURCES {
        return Err(format!("Choose 2 to {} windows or screens", crate::scene::MAX_SOURCES));
    }
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let mut shown = None;
    for s in &sources {
        match *s {
            Source::Monitor(i) => {
                let m = monitors.get(i).ok_or("One of the screens is no longer connected")?;
                shown = shown.or(Some(geom_of(m)));
            }
            Source::Window(id) => {
                crate::tools::window_rect(id).ok_or("One of the windows is closed or minimized. Open it and choose again.")?;
            }
        }
    }
    let geom = match shown {
        Some(g) => g,
        None => geom_of(&app.primary_monitor().ok().flatten().ok_or("No screen found")?),
    };
    close_picker(&app);
    record::start_scene(&app, geom, Scene { sources, layout })
}

/// The "Record video" window: created when first needed, destroyed when closed.
pub fn show_picker(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(PICKER) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.emit("picker:refresh", ());
        return;
    }
    let theme = app.state::<AppState>().settings.lock().unwrap().theme.clone();
    let built = tauri::WebviewWindowBuilder::new(app, PICKER, tauri::WebviewUrl::App("picker.html".into()))
        .title(format!("{} · Record video", crate::APP_NAME))
        .inner_size(560.0, 720.0)
        .min_inner_size(460.0, 520.0)
        .background_color(page_color(&theme))
        // The page draws its own title bar.
        .decorations(false)
        .center()
        .visible(true)
        .build();
    if let Err(e) = built {
        log::warn!("record picker: {e}");
    }
}

#[tauri::command]
pub async fn open_video_picker(app: AppHandle) {
    show_picker(&app);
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

/// ✕ on the toolbar: asks "Discard this recording?" first.
#[tauri::command]
pub async fn cancel_recording(app: AppHandle) {
    crate::panels::request_discard(&app);
}

/// Drag the recorded area (outline or "Move" pill). Runs on the UI thread, in order.
#[tauri::command]
pub fn move_area(app: AppHandle, start: bool, dx: i32, dy: i32) {
    record::move_area(&app, start, dx, dy);
}

/// Drag the small circle. `phase`: "start", "move" or "end". Follows the real
/// cursor. Runs on the UI thread, in order.
#[tauri::command]
pub fn move_bar(app: AppHandle, phase: String) {
    record::move_bar(&app, &phase);
}

/// "full", "dot" or "hidden". Recording goes on either way.
#[tauri::command]
pub async fn set_bar_mode(app: AppHandle, mode: String) {
    record::set_bar_mode(&app, record::BarMode::parse(&mode));
}

/// async: runs off the UI thread so the click is handled even while the UI
/// thread is still busy finishing up a capture.
#[tauri::command]
pub async fn close_recbar(app: AppHandle) {
    if !app.state::<AppState>().rec_busy.load(Ordering::SeqCst) {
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
