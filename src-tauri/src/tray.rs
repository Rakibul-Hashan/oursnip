//! System tray icon. Left-click opens the quick-access launcher, double-click the
//! app window, right-click a plain menu (which also works when a WebView cannot be shown).

use crate::{capture, commands, panels, record, state::AppState, updater::UpdateState, APP_NAME};
use std::{
    sync::{atomic::Ordering, Mutex},
    time::Duration,
};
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

/// Red dot that breathes, one full cycle.
const REC_FRAMES: [&[u8]; 6] = [
    include_bytes!("../icons/tray-rec-0.png"),
    include_bytes!("../icons/tray-rec-1.png"),
    include_bytes!("../icons/tray-rec-2.png"),
    include_bytes!("../icons/tray-rec-3.png"),
    include_bytes!("../icons/tray-rec-4.png"),
    include_bytes!("../icons/tray-rec-5.png"),
];
const PAUSED_ICON: &[u8] = include_bytes!("../icons/tray-paused.png");

/// Enable the recording items and show the state in the icon itself.
pub fn set_recording(app: &AppHandle, on: bool) {
    for item in app.state::<TrayState>().recording_items.lock().unwrap().iter() {
        let _ = item.set_enabled(on);
    }
    if on {
        let app = app.clone();
        std::thread::spawn(move || animate(&app));
    }
}

/// Runs until the recording ends; `hotkeys::set_recording(false)` restores the icon.
fn animate(app: &AppHandle) {
    let Some(tray) = app.tray_by_id("main") else { return };
    let load = |b: &[u8]| tauri::image::Image::from_bytes(b).ok();
    let frames: Vec<_> = REC_FRAMES.iter().filter_map(|b| load(b)).collect();
    let paused_icon = load(PAUSED_ICON);
    if frames.is_empty() {
        return;
    }
    let mut was_paused = None;
    let mut n = 0usize;
    while app.state::<AppState>().rec_busy.load(Ordering::SeqCst) {
        let paused = record::last_status(app).is_some_and(|s| s.state == "paused");
        if was_paused != Some(paused) {
            let what = if paused { "recording paused" } else { "recording" };
            let _ = tray.set_tooltip(Some(format!("{APP_NAME}: {what}")));
        }
        if !paused {
            let _ = tray.set_icon(Some(frames[n % frames.len()].clone()));
            n += 1;
        } else if was_paused != Some(true) {
            let _ = tray.set_icon(paused_icon.clone());
        }
        was_paused = Some(paused);
        std::thread::sleep(Duration::from_millis(220));
    }
    // A frame may have been set just after the icon was restored.
    crate::updater::refresh_tray(app);
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let capture_item = MenuItem::with_id(app, "capture", "Take screenshot", true, None::<&str>)?;
    let instant_item = MenuItem::with_id(app, "instant", "Save full screen", true, None::<&str>)?;
    let text_item = MenuItem::with_id(app, "text", "Copy text from screen", true, None::<&str>)?;
    let video_item = MenuItem::with_id(app, "video", "Record video…", true, None::<&str>)?;
    let stop_item = MenuItem::with_id(app, "rec-stop", "Stop recording", false, None::<&str>)?;
    let pause_item = MenuItem::with_id(app, "rec-pause", "Pause / resume recording", false, None::<&str>)?;
    let bar_item = MenuItem::with_id(app, "rec-bar", "Show recording toolbar", false, None::<&str>)?;
    *app.state::<TrayState>().recording_items.lock().unwrap() = vec![stop_item.clone(), pause_item.clone(), bar_item.clone()];
    let support_item = MenuItem::with_id(app, "support", "☕ Support me", true, None::<&str>)?;
    let sep0 = PredefinedMenuItem::separator(app)?;
    let folder_item = MenuItem::with_id(app, "folder", "Open screenshots folder", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Open OurSnip", true, None::<&str>)?;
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
            &text_item,
            &video_item,
            &sep0,
            &stop_item,
            &pause_item,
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
                "text" => {
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        capture::start_with_intent(&app, Some("text".into()));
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
                "rec-pause" => {
                    record::toggle_pause(&app);
                }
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
            // Double-click: the app window. (Its first click opened the launcher.)
            if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } = event {
                panels::note_double_click(tray.app_handle());
                commands::show_settings(tray.app_handle());
                return;
            }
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
