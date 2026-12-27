//! System tray icon. Left-click opens the quick-access launcher, right-click a
//! plain menu (which also works when a WebView cannot be shown).

use crate::{capture, commands, panels, record, updater::UpdateState, APP_NAME};
use std::sync::Mutex;
use tauri::{
    Emitter,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Wry,
};

/// Menu items that only work while something is being recorded.
#[derive(Default)]
pub struct TrayState {
    recording_items: Mutex<Vec<MenuItem<Wry>>>,
}

/// Enable "Stop recording" / "Show toolbar" and mark the tooltip.
pub fn set_recording(app: &AppHandle, on: bool) {
    for item in app.state::<TrayState>().recording_items.lock().unwrap().iter() {
        let _ = item.set_enabled(on);
    }
    if let Some(tray) = app.tray_by_id("main") {
        let tip = if on { format!("{APP_NAME} is recording") } else { APP_NAME.to_string() };
        let _ = tray.set_tooltip(Some(tip));
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let capture_item = MenuItem::with_id(app, "capture", "Take screenshot", true, None::<&str>)?;
    let instant_item = MenuItem::with_id(app, "instant", "Save full screen", true, None::<&str>)?;
    let video_item = MenuItem::with_id(app, "video", "Record video…", true, None::<&str>)?;
    let stop_item = MenuItem::with_id(app, "rec-stop", "Stop recording", false, None::<&str>)?;
    let bar_item = MenuItem::with_id(app, "rec-bar", "Show recording toolbar", false, None::<&str>)?;
    *app.state::<TrayState>().recording_items.lock().unwrap() = vec![stop_item.clone(), bar_item.clone()];
    let support_item = MenuItem::with_id(app, "support", "☕ Support me", true, None::<&str>)?;
    let sep0 = PredefinedMenuItem::separator(app)?;
    let folder_item = MenuItem::with_id(app, "folder", "Open screenshots folder", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
    let update_item = MenuItem::with_id(app, "update", "Check for updates…", true, None::<&str>)?;
    *app.state::<UpdateState>().tray_item.lock().unwrap() = Some(update_item.clone());
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &capture_item,
            &instant_item,
            &video_item,
            &sep0,
            &stop_item,
            &bar_item,
            &sep1,
            &folder_item,
            &settings_item,
            &update_item,
            &support_item,
            &sep2,
            &quit_item,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip(APP_NAME)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let app = app.clone();
            match event.id.as_ref() {
                // Small delay so the closing menu is not captured.
                "capture" => {
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        capture::start_area_capture(&app);
                    });
                }
                "instant" => {
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        capture::instant_save(&app);
                    });
                }
                // Windows must not be built inside this handler (dead-lock).
                "video" => {
                    std::thread::spawn(move || commands::show_picker(&app));
                }
                "rec-stop" => record::request_stop(&app),
                "rec-bar" => {
                    std::thread::spawn(move || record::set_bar_mode(&app, record::BarMode::Full));
                }
                "support" => {
                    commands::show_settings(&app);
                    let _ = app.emit_to(crate::SETTINGS, "settings:pane", "about");
                }
                "folder" => {
                    let _ = commands::open_save_folder(app);
                }
                "settings" => commands::show_settings(&app),
                // Updates live in Settings, so the user sees what's new before installing.
                "update" => {
                    commands::show_settings(&app);
                    let _ = app.emit_to(crate::SETTINGS, "update:focus", ());
                }
                "quit" => {
                    std::thread::spawn(move || panels::request_quit(&app));
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            {
                let app = tray.app_handle().clone();
                std::thread::spawn(move || panels::toggle_launcher(&app, position));
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
