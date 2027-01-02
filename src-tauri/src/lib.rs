//! App wiring. Everything user-visible lives in the two webview windows:
//! `overlay` (capture/editor) and `settings`.

mod capture;
mod commands;
#[cfg(feature = "gif-recording")]
mod gif_rec;
#[cfg(any(feature = "gif-recording", feature = "video-recording"))]
mod effects;
#[cfg(any(feature = "gif-recording", feature = "video-recording"))]
mod input;
mod history;
mod hotkeys;
mod mark;
mod output;
mod panels;
mod record;
mod scene;
#[cfg(feature = "scrolling-capture")]
mod scroll_cap;
mod settings;
mod state;
mod stitch;
mod system;
mod tools;
mod tray;
mod updater;
mod webcam;
#[cfg(feature = "video-recording")]
mod video_math;
#[cfg(all(windows, feature = "video-recording"))]
mod video_rec;

use state::AppState;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

/// Placeholder product name — change here and in tauri.conf.json / src/shared/brand.ts.
pub const APP_NAME: &str = "OurSnip";
pub const OVERLAY: &str = "overlay";
pub const SETTINGS: &str = "settings";
/// "Record video" source picker (created on demand).
pub const PICKER: &str = "picker";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Optional module: in-app updates from GitHub Releases.
    #[cfg(feature = "auto-update")]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    builder
        // Must be the first plugin: a second launch just opens Settings.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            commands::show_settings(app);
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(hotkeys::handle)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .manage(AppState::default())
        .manage(updater::UpdateState::default())
        .manage(panels::PanelState::default())
        .manage(webcam::CamState::default())
        .manage(tools::ToolState::default())
        // The webcam window may use the camera without another question: it only
        // opens when the user switched the webcam on.
        .on_permission_request(|webview, kind| {
            use tauri::webview::{PermissionKind, PermissionResponse};
            if kind == PermissionKind::Camera && webview.label() == webcam::BUBBLE {
                PermissionResponse::Allow
            } else {
                PermissionResponse::Default
            }
        })
        .manage(tray::TrayState::default())
        .setup(|app| {
            let handle = app.handle();
            let first_run = handle
                .path()
                .app_config_dir()
                .map(|d| !d.join("settings.json").exists())
                .unwrap_or(false);

            let mut loaded = settings::load(handle);
            let version = handle.package_info().version.to_string();
            // (Versions before 0.8 did not note their number.)
            let updated = !first_run && loaded.last_version != version;
            if updated {
                loaded.migrate(&loaded.last_version.clone());
            }
            loaded.last_version = version;
            let errors = hotkeys::apply(handle, &loaded);
            for e in &errors {
                log::warn!("{e}");
            }
            let state = handle.state::<AppState>();
            *state.settings.lock().unwrap() = loaded.clone();
            *state.hotkey_errors.lock().unwrap() = errors.clone();

            commands::apply_theme(handle, &loaded.theme);
            tray::create(handle)?;
            updater::start_background_checks(handle);

            // Re-point "start with Windows" at THIS exe. Otherwise, after an update
            // or moving the app, sign-in would keep launching an old copy.
            if loaded.autostart {
                use tauri_plugin_autostart::ManagerExt as _;
                if let Err(e) = handle.autolaunch().enable() {
                    log::warn!("could not refresh autostart entry: {e}");
                }
            }

            // Show settings on first run (so users know the app is alive)
            // or when the main hotkey could not be registered.
            if first_run || updated {
                let _ = settings::persist(handle, &loaded);
            }
            state.just_updated.store(updated, std::sync::atomic::Ordering::Relaxed);
            // (Other hotkey conflicts just get a badge there.)
            // At sign-in another app may hold a key for a moment, so try again first.
            let at_sign_in = std::env::args().any(|a| a == "--autostart");
            let main_key_failed = !at_sign_in && errors.iter().any(|e| e.starts_with("Capture area"));
            if !errors.is_empty() {
                hotkeys::retry_in_background(handle);
            }
            if first_run || main_key_failed || (updated && loaded.open_after_update) {
                commands::show_settings(handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // The launcher behaves like a menu: clicking elsewhere closes it.
            if let WindowEvent::Focused(false) = event {
                if window.label() == panels::LAUNCHER {
                    panels::hide_launcher(window.app_handle());
                }
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                // The picker is rarely used: let it close and free its memory.
                if window.label() == PICKER {
                    return;
                }
                // Other windows are reused: hide instead of destroying.
                api.prevent_close();
                if window.label() == OVERLAY {
                    let _ = window.emit("capture:cancel", ());
                } else if window.label() == record::RECBAR || window.label() == record::GRIP || record::is_edge(window.label()) || window.label() == record::COUNTDOWN {
                    // Alt+F4 on the bar = ✕ (off the UI thread: it may open the alert).
                    let app = window.app_handle().clone();
                    std::thread::spawn(move || panels::request_discard(&app));
                } else {
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_capture,
            commands::overlay_ready,
            commands::close_overlay,
            commands::copy_image,
            commands::copy_text,
            commands::save_image,
            commands::open_url,
            commands::get_settings,
            commands::save_settings,
            commands::pick_folder,
            commands::open_save_folder,
            commands::open_video_folder,
            commands::open_settings,
            commands::overlay_config,
            commands::start_gif,
            commands::start_scroll,
            commands::start_video,
            commands::video_sources,
            commands::start_video_monitor,
            commands::start_video_window,
            commands::start_video_scene,
            commands::open_video_picker,
            commands::stop_recording,
            commands::toggle_pause,
            commands::cancel_recording,
            commands::set_bar_mode,
            commands::move_area,
            commands::move_bar,
            webcam::webcam_state,
            webcam::webcam_set,
            webcam::webcam_stage,
            webcam::webcam_drag,
            webcam::webcam_hover,
            webcam::webcam_report,
            webcam::webcam_frame,
            commands::get_theme,
            commands::set_theme,
            commands::set_advanced,
            commands::dismiss_whats_new,
            commands::microphones,
            system::system_report,
            mark::mark_picture,
            tools::tools_state,
            tools::tools_set,
            tools::tools_do,
            tools::tools_ink,
            tools::tools_fit,
            tools::tools_part,
            mark::save_mark_picture,
            history::recent_files,
            history::recent_thumb,
            history::recent_action,
            panels::launcher_run,
            panels::close_launcher,
            panels::alert_kind,
            panels::alert_answer,
            commands::close_recbar,
            commands::rec_status,
            commands::open_result,
            commands::reveal_result,
            commands::check_update,
            commands::install_update,
            commands::update_status,
        ])
        .build(tauri::generate_context!())
        .expect("error while building the app")
        .run(|_app, event| {
            // Tray app: keep running with no visible windows; only "Quit" exits.
            if let RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
