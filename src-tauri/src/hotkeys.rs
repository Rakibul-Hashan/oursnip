//! Global hotkeys. Every action has one, all can be changed in Settings.
//! Keys that only make sense while recording are registered only then, so they
//! never get in the way of other apps.

use crate::{
    capture, commands, panels,
    record::{self, BarMode},
    settings::Settings,
    state::AppState,
    updater,
};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

struct Action {
    label: &'static str,
    key: fn(&Settings) -> &str,
    /// Active only while something is being recorded.
    recording: bool,
    run: fn(&AppHandle),
}

const fn action(label: &'static str, key: fn(&Settings) -> &str, run: fn(&AppHandle)) -> Action {
    Action { label, key, recording: false, run }
}

const fn while_recording(label: &'static str, key: fn(&Settings) -> &str, run: fn(&AppHandle)) -> Action {
    Action { label, key, recording: true, run }
}

const ACTIONS: &[Action] = &[
    action("Capture area", |s| &s.hotkey_capture, capture::start_area_capture),
    action("Save full screen", |s| &s.hotkey_instant_save, capture::instant_save),
    action("Scrolling capture", |s| &s.hotkey_scroll, |a| capture::start_with_intent(a, Some("scroll".into()))),
    action("Text from screen", |s| &s.hotkey_text, |a| capture::start_with_intent(a, Some("text".into()))),
    action("Record video of an area", |s| &s.hotkey_video, |a| {
        capture::start_with_intent(a, Some("video".into()))
    }),
    action("Record a screen or window", |s| &s.hotkey_video_window, commands::show_picker),
    action("Record GIF", |s| &s.hotkey_gif, |a| capture::start_with_intent(a, Some("gif".into()))),
    action("Quick-access panel", |s| &s.hotkey_panel, panels::toggle_launcher_from_keyboard),
    action("Open screenshots folder", |s| &s.hotkey_folder, |a| {
        let _ = commands::open_save_folder(a.clone());
    }),
    while_recording("Pause / resume", |s| &s.hotkey_pause, |a| {
        record::toggle_pause(a);
    }),
    while_recording("Stop and save", |s| &s.hotkey_stop, record::request_stop),
    while_recording("Show / hide the toolbar", |s| &s.hotkey_toolbar, |a| {
        // Comes back the way it was: toolbar or small circle.
        let mode = if record::bar_visible(a) { BarMode::Hidden } else { record::last_bar_mode(a) };
        record::set_bar_mode(a, mode);
    }),
    while_recording("Discard the recording", |s| &s.hotkey_discard, panels::request_discard),
];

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
    if let Some(a) = ACTIONS.iter().find(|a| parse((a.key)(&settings)).as_ref() == Some(shortcut)) {
        let app = app.clone();
        // Capturing takes tens of ms and some actions open windows, which must
        // not happen on the UI thread.
        std::thread::spawn(move || (a.run)(&app));
    }
}

/// (Re)register all hotkeys from settings. Returns readable errors, never panics.
pub fn apply(app: &AppHandle, settings: &Settings) -> Vec<String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let recording = app.state::<AppState>().rec_busy.load(Ordering::SeqCst);
    let mut errors = Vec::new();
    let mut taken: Vec<(Shortcut, &str)> = Vec::new();

    for a in ACTIONS {
        let accel = (a.key)(settings);
        if accel.trim().is_empty() {
            continue;
        }
        let Some(sc) = parse(accel) else {
            errors.push(format!("{}: \"{accel}\" is not a valid shortcut", a.label));
            continue;
        };
        if let Some((_, other)) = taken.iter().find(|(t, _)| *t == sc) {
            errors.push(format!("{}: \"{accel}\" is already used for \"{other}\"", a.label));
            continue;
        }
        taken.push((sc, a.label));
        match gs.register(sc) {
            // Registered once to find conflicts early; not needed until recording.
            Ok(()) if a.recording && !recording => {
                let _ = gs.unregister(sc);
            }
            Ok(()) => {}
            Err(_) => errors.push(format!("{}: another app is using \"{accel}\"", a.label)),
        }
    }
    errors
}

/// Keys that were taken at startup: many apps only hold them briefly, e.g. while
/// Windows signs in. Tries again for two minutes.
pub fn retry_in_background(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        for wait in [3, 7, 20, 30, 60] {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            let state = app.state::<AppState>();
            if state.rec_busy.load(Ordering::SeqCst) {
                continue;
            }
            let settings = state.settings.lock().unwrap().clone();
            let errors = apply(&app, &settings);
            let done = errors.is_empty();
            *state.hotkey_errors.lock().unwrap() = errors;
            if done {
                return;
            }
        }
    });
}

/// Switch the recording-only keys on or off.
pub fn set_recording(app: &AppHandle, on: bool) {
    let settings = app.state::<AppState>().settings.lock().unwrap().clone();
    let gs = app.global_shortcut();
    for a in ACTIONS.iter().filter(|a| a.recording) {
        let Some(sc) = parse((a.key)(&settings)) else { continue };
        if on == gs.is_registered(sc) {
            continue;
        }
        let result = if on { gs.register(sc) } else { gs.unregister(sc) };
        if let Err(e) = result {
            log::warn!("{}: {e}", a.label);
        }
    }
    if !on {
        updater::refresh_tray(app);
    }
}
