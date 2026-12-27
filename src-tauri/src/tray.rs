//! System tray icon + menu. Left-click starts a capture, like Lightshot.

use crate::{capture, commands, updater::UpdateState, APP_NAME};
use tauri::{
    Emitter,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let capture_item = MenuItem::with_id(app, "capture", "Take screenshot", true, None::<&str>)?;
    let instant_item = MenuItem::with_id(app, "instant", "Save full screen", true, None::<&str>)?;
    let video_item = MenuItem::with_id(app, "video", "Record video…", true, None::<&str>)?;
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
            &sep1,
            &folder_item,
            &settings_item,
            &update_item,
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
                "video" => commands::show_picker(&app),
                "folder" => {
                    let _ = commands::open_save_folder(app);
                }
                "settings" => commands::show_settings(&app),
                // Updates live in Settings, so the user sees what's new before installing.
                "update" => {
                    commands::show_settings(&app);
                    let _ = app.emit_to(crate::SETTINGS, "update:focus", ());
                }
                "quit" => app.exit(0),
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle().clone();
                std::thread::spawn(move || capture::start_area_capture(&app));
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
