//! Global hotkeys (PrintScreen by default, like Lightshot).

use crate::{capture, settings::Settings, state::AppState};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

fn parse(accel: &str) -> Option<Shortcut> {
    let accel = accel.trim();
    if accel.is_empty() {
        return None;
    }
    accel.parse::<Shortcut>().ok()
}

/// Plugin-level handler: dispatches a pressed shortcut to the matching action.
pub fn handle(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    let settings = app.state::<AppState>().settings.lock().unwrap().clone();
    let app = app.clone();
    if parse(&settings.hotkey_capture).as_ref() == Some(shortcut) {
        // Capturing takes tens of ms; keep the event loop free.
        std::thread::spawn(move || capture::start_area_capture(&app));
    } else if parse(&settings.hotkey_instant_save).as_ref() == Some(shortcut) {
        std::thread::spawn(move || capture::instant_save(&app));
    }
}

/// (Re)register all hotkeys from settings. Returns readable errors, never panics.
pub fn apply<R: Runtime>(app: &AppHandle<R>, settings: &Settings) -> Vec<String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut errors = Vec::new();

    let wanted = [
        ("Capture area", settings.hotkey_capture.as_str()),
        ("Instant full-screen save", settings.hotkey_instant_save.as_str()),
    ];
    for (label, accel) in wanted {
        if accel.trim().is_empty() {
            continue;
        }
        match parse(accel) {
            None => errors.push(format!("{label}: \"{accel}\" is not a valid shortcut")),
            Some(sc) => {
                if let Err(e) = gs.register(sc) {
                    errors.push(format!(
                        "{label}: could not register \"{accel}\" ({e}). Another app may be using it."
                    ));
                }
            }
        }
    }
    errors
}
