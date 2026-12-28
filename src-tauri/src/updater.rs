//! Self-update from GitHub Releases (no server of our own).
//!
//! The app reads `latest.json` from the newest GitHub Release. If its version
//! is newer, the tray icon gets a badge and Settings shows "Update now".
//! The installer is downloaded, its signature is checked against the public key
//! in tauri.conf.json, and the NSIS installer runs in passive mode, then
//! reopens the app.

#![cfg_attr(not(feature = "auto-update"), allow(dead_code, unused_imports))]

use crate::{state::AppState, SETTINGS};
use serde::Serialize;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{menu::MenuItem, AppHandle, Emitter, Manager, Wry};

/// Shown in Settings. `state`: idle | checking | none | available | downloading | error | unavailable
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub state: &'static str,
    pub current: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    /// 0–100 while downloading.
    pub progress: Option<f64>,
    pub message: Option<String>,
}

#[derive(Default)]
pub struct UpdateState {
    status: Mutex<UpdateStatus>,
    last_check: Mutex<Option<Instant>>,
    #[cfg(feature = "auto-update")]
    pending: Mutex<Option<tauri_plugin_updater::Update>>,
    /// Tray menu entry, re-labelled when an update is found.
    pub tray_item: Mutex<Option<MenuItem<Wry>>>,
}

/// Tray icon with a red dot, shown while an update is waiting.
const BADGE_ICON: &[u8] = include_bytes!("../icons/tray-update.png");

/// Normal tray icon and tooltip, with a dot while an update is waiting.
/// (During a recording the tray shows that instead, see tray.rs.)
pub fn refresh_tray(app: &AppHandle) {
    let Some(tray) = app.tray_by_id("main") else { return };
    let status = current(app);
    let available = status.state == "available";
    let icon = if available {
        tauri::image::Image::from_bytes(BADGE_ICON).ok()
    } else {
        app.default_window_icon().cloned()
    };
    let _ = tray.set_icon(icon);
    let tip = match (&status.version, available) {
        (Some(v), true) => format!("{}: update v{v} available", crate::APP_NAME),
        _ => crate::APP_NAME.to_string(),
    };
    let _ = tray.set_tooltip(Some(tip));
}

fn publish(app: &AppHandle, mut status: UpdateStatus) -> UpdateStatus {
    status.current = app.package_info().version.to_string();
    let st = app.state::<UpdateState>();
    *st.status.lock().unwrap() = status.clone();

    if !app.state::<AppState>().rec_busy.load(std::sync::atomic::Ordering::SeqCst) {
        refresh_tray(app);
    }
    if let Some(item) = st.tray_item.lock().unwrap().as_ref() {
        let text = match (&status.version, status.state) {
            (Some(v), "available") => format!("⬆ Update to v{v}…"),
            _ => "Check for updates…".to_string(),
        };
        let _ = item.set_text(text);
    }

    let _ = app.emit_to(SETTINGS, "update:status", status.clone());
    let _ = app.emit_to(crate::panels::LAUNCHER, "update:status", status.clone());
    status
}

pub fn current(app: &AppHandle) -> UpdateStatus {
    let mut s = app.state::<UpdateState>().status.lock().unwrap().clone();
    s.current = app.package_info().version.to_string();
    if !cfg!(feature = "auto-update") {
        s.state = "unavailable";
    } else if s.state.is_empty() {
        s.state = "idle";
    }
    s
}

/// `manual`: user clicked "Check now" — always check and report errors.
pub async fn check(app: &AppHandle, manual: bool) -> UpdateStatus {
    #[cfg(not(feature = "auto-update"))]
    {
        let _ = manual;
        current(app)
    }
    #[cfg(feature = "auto-update")]
    {
        use tauri_plugin_updater::UpdaterExt;
        let enabled = app.state::<AppState>().settings.lock().unwrap().auto_update;
        if !manual && !enabled {
            return current(app);
        }
        // Never interrupt a download in progress.
        if current(app).state == "downloading" {
            return current(app);
        }
        *app.state::<UpdateState>().last_check.lock().unwrap() = Some(Instant::now());
        if manual {
            publish(app, UpdateStatus { state: "checking", ..Default::default() });
        }
        let result = match app.updater() {
            Ok(u) => u.check().await.map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        match result {
            Ok(Some(update)) => {
                let status = UpdateStatus {
                    state: "available",
                    version: Some(update.version.clone()),
                    notes: update.body.clone(),
                    ..Default::default()
                };
                *app.state::<UpdateState>().pending.lock().unwrap() = Some(update);
                publish(app, status)
            }
            Ok(None) => publish(app, UpdateStatus { state: "none", ..Default::default() }),
            Err(e) => {
                log::warn!("update check failed: {e}");
                // Offline: the next occasion may try again at once.
                *app.state::<UpdateState>().last_check.lock().unwrap() = None;
                if manual {
                    publish(app, UpdateStatus {
                        state: "error",
                        message: Some(friendly(&e)),
                        ..Default::default()
                    })
                } else {
                    current(app) // stay quiet on background failures (offline etc.)
                }
            }
        }
    }
}

fn friendly(e: &str) -> String {
    if e.contains("invalid type") || e.contains("expected") {
        "The published update info (latest.json) is malformed — publish a fixed release.".into()
    } else if e.contains("404") || e.contains("Could not fetch a valid release JSON") {
        "No published release found yet.".into()
    } else if e.to_lowercase().contains("signature") {
        "The update's signature did not match. It was not installed.".into()
    } else if e.to_lowercase().contains("dns") || e.to_lowercase().contains("connect") {
        "No internet connection.".into()
    } else {
        e.to_string()
    }
}

/// Download, verify and install the pending update. On Windows the app exits
/// here and the installer reopens it.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    #[cfg(not(feature = "auto-update"))]
    {
        let _ = app;
        Err("This build does not include auto-update".into())
    }
    #[cfg(feature = "auto-update")]
    {
        let update = app
            .state::<UpdateState>()
            .pending
            .lock()
            .unwrap()
            .clone()
            .ok_or("No update to install — check first")?;
        let version = update.version.clone();
        publish(app, UpdateStatus {
            state: "downloading",
            version: Some(version.clone()),
            progress: Some(0.0),
            ..Default::default()
        });

        let mut downloaded = 0usize;
        let mut last_pct = -1.0f64;
        let app_progress = app.clone();
        let v = version.clone();
        let result = update
            .download_and_install(
                move |chunk, total| {
                    downloaded += chunk;
                    if let Some(total) = total.filter(|t| *t > 0) {
                        let pct = (downloaded as f64 / total as f64 * 100.0).floor();
                        if pct - last_pct >= 2.0 || pct >= 100.0 {
                            last_pct = pct;
                            publish(&app_progress, UpdateStatus {
                                state: "downloading",
                                version: Some(v.clone()),
                                progress: Some(pct),
                                ..Default::default()
                            });
                        }
                    }
                },
                || {},
            )
            .await;

        match result {
            Ok(()) => {
                // Windows never gets here (the installer takes over). Elsewhere: restart.
                app.restart();
            }
            Err(e) => {
                let message = friendly(&e.to_string());
                publish(app, UpdateStatus {
                    state: "error",
                    version: Some(version),
                    message: Some(message.clone()),
                    ..Default::default()
                });
                Err(message)
            }
        }
    }
}

const FIRST_CHECK: Duration = Duration::from_secs(8);
const CHECK_EVERY: Duration = Duration::from_secs(30 * 60);
/// Opening the app or the quick-access panel checks again after this long.
const FRESH_FOR: Duration = Duration::from_secs(3 * 60);

/// Background checks: shortly after start, then every half hour.
pub fn start_background_checks(app: &AppHandle) {
    if !cfg!(feature = "auto-update") {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio_sleep(FIRST_CHECK).await;
        loop {
            check(&app, false).await;
            tokio_sleep(CHECK_EVERY).await;
        }
    });
}

/// The user is looking at the app: make sure the badge is up to date.
pub fn check_soon(app: &AppHandle) {
    let fresh = app.state::<UpdateState>().last_check.lock().unwrap().is_some_and(|t| t.elapsed() < FRESH_FOR);
    // A known update stays known.
    if fresh || current(app).state == "available" {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        check(&app, false).await;
    });
}

/// Sleep without pulling in tokio's timer as a direct dependency.
async fn tokio_sleep(d: std::time::Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}
