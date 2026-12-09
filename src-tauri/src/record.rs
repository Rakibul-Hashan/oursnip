//! Shared plumbing for GIF recording and scrolling capture:
//! the recording bar + frame windows, status events, start/stop.

// In a build without both optional modules the worker-facing helpers go unused.
#![cfg_attr(
    not(any(feature = "gif-recording", feature = "scrolling-capture")),
    allow(dead_code)
)]

use crate::{
    settings::Settings,
    state::{AppState, MonitorGeom},
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::atomic::Ordering};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

pub const RECBAR: &str = "recbar";
pub const RECFRAME: &str = "recframe";

/// Recording-bar size in logical (CSS) pixels — keep in sync with recbar.css.
const BAR_W: f64 = 380.0;
const BAR_H: f64 = 44.0;

/// Area to record, in physical pixels relative to the captured monitor.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Gif,
    Scroll,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Gif => "gif",
            Kind::Scroll => "scroll",
        }
    }
}

/// What the recording bar shows. `state`: recording | processing | done | error.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecStatus {
    pub state: &'static str,
    pub kind: &'static str,
    pub label: String,
    pub path: Option<String>,
    pub max_seconds: u32,
}

/// A finished recording: where it was saved and an optional remark for the user.
pub struct Outcome {
    pub path: PathBuf,
    pub note: String,
}

/// Passed to the GIF / scrolling workers.
pub struct Job {
    pub app: AppHandle,
    pub geom: MonitorGeom,
    pub region: Region,
    pub settings: Settings,
}

impl Job {
    pub fn should_stop(&self) -> bool {
        let s = self.app.state::<AppState>();
        s.rec_stop.load(Ordering::SeqCst) || s.rec_cancel.load(Ordering::SeqCst)
    }

    pub fn cancelled(&self) -> bool {
        self.app.state::<AppState>().rec_cancel.load(Ordering::SeqCst)
    }

    pub fn status(&self, state: &'static str, label: impl Into<String>) {
        emit(&self.app, RecStatus {
            state,
            kind: "",
            label: label.into(),
            path: None,
            max_seconds: 0,
        });
    }

    /// The xcap monitor the region belongs to.
    pub fn monitor(&self) -> Result<xcap::Monitor, String> {
        let p = self.geom.position;
        xcap::Monitor::from_point(p.x, p.y).map_err(|e| e.to_string())
    }

    /// Absolute screen position of the region's centre (physical px).
    pub fn region_center(&self) -> (i32, i32) {
        let p = self.geom.position;
        (
            p.x + (self.region.x + self.region.w / 2) as i32,
            p.y + (self.region.y + self.region.h / 2) as i32,
        )
    }
}

fn emit(app: &AppHandle, mut status: RecStatus) {
    let state = app.state::<AppState>();
    let mut slot = state.rec_status.lock().unwrap();
    // Workers may not know the kind; inherit it from the running job.
    if status.kind.is_empty() {
        status.kind = slot.as_ref().map(|s| s.kind).unwrap_or("");
    }
    if status.max_seconds == 0 {
        status.max_seconds = slot.as_ref().map(|s| s.max_seconds).unwrap_or(0);
    }
    *slot = Some(status.clone());
    drop(slot);
    let _ = app.emit_to(RECBAR, "rec:status", status);
}

pub fn last_status(app: &AppHandle) -> Option<RecStatus> {
    app.state::<AppState>().rec_status.lock().unwrap().clone()
}

pub fn feature_enabled(kind: Kind) -> bool {
    match kind {
        Kind::Gif => cfg!(feature = "gif-recording"),
        Kind::Scroll => cfg!(feature = "scrolling-capture"),
    }
}

/// Place the dashed frame just outside the region and the bar below (or above) it.
fn show_ui(app: &AppHandle, geom: MonitorGeom, r: Region) {
    let s = geom.scale.max(0.5);
    let (ox, oy) = (geom.position.x, geom.position.y);
    let (mw, mh) = (geom.size.width as i32, geom.size.height as i32);
    let (rx, ry, rw, rh) = (r.x as i32, r.y as i32, r.w as i32, r.h as i32);

    // Frame: 3 CSS px margin so the 2 px border never overlaps captured pixels.
    let m = (3.0 * s).ceil() as i32;
    if let Some(frame) = app.get_webview_window(RECFRAME) {
        let _ = frame.set_position(PhysicalPosition::new(ox + rx - m, oy + ry - m));
        let _ = frame.set_size(PhysicalSize::new((rw + 2 * m) as u32, (rh + 2 * m) as u32));
        let _ = frame.show();
        let _ = frame.set_ignore_cursor_events(true);
    }

    let bw = (BAR_W * s).round() as i32;
    let bh = (BAR_H * s).round() as i32;
    let gap = (8.0 * s).round() as i32;
    let bx = (ox + rx + rw - bw).clamp(ox, ox + mw - bw);
    let below = oy + ry + rh + m + gap;
    let above = oy + ry - m - gap - bh;
    let by = if below + bh <= oy + mh {
        below
    } else if above >= oy {
        above
    } else {
        // Full-screen region: sit inside it (the bar is excluded from capture).
        oy + ry + rh - bh - gap
    };
    if let Some(bar) = app.get_webview_window(RECBAR) {
        let _ = bar.set_size(PhysicalSize::new(bw as u32, bh as u32));
        let _ = bar.set_position(PhysicalPosition::new(bx, by));
        let _ = bar.show();
    }
}

pub fn hide_frame(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(RECFRAME) {
        let _ = w.hide();
    }
}

pub fn hide_all(app: &AppHandle) {
    hide_frame(app);
    if let Some(w) = app.get_webview_window(RECBAR) {
        let _ = w.hide();
    }
}

pub fn request_stop(app: &AppHandle) {
    app.state::<AppState>().rec_stop.store(true, Ordering::SeqCst);
}

pub fn request_cancel(app: &AppHandle) {
    app.state::<AppState>().rec_cancel.store(true, Ordering::SeqCst);
}

/// Validate, show the UI and run the worker on its own thread.
pub fn start(app: &AppHandle, kind: Kind, region: Region) -> Result<(), String> {
    if !feature_enabled(kind) {
        return Err(format!("This build does not include {}", match kind {
            Kind::Gif => "GIF recording",
            Kind::Scroll => "scrolling capture",
        }));
    }
    let state = app.state::<AppState>();
    let geom = state.capture_geometry.lock().unwrap().ok_or("No capture to record from")?;
    let (mw, mh) = (geom.size.width, geom.size.height);
    let min = if kind == Kind::Gif { 16 } else { 48 };
    if region.w < min || region.h < min {
        return Err(format!("Select an area of at least {min}×{min} px"));
    }
    if region.x.saturating_add(region.w) > mw || region.y.saturating_add(region.h) > mh {
        return Err("Selected area is outside the screen".into());
    }
    if state.rec_busy.swap(true, Ordering::SeqCst) {
        return Err("A recording is already running".into());
    }
    state.rec_stop.store(false, Ordering::SeqCst);
    state.rec_cancel.store(false, Ordering::SeqCst);
    let settings = state.settings.lock().unwrap().clone();

    emit(app, RecStatus {
        state: "recording",
        kind: kind.as_str(),
        label: String::new(),
        path: None,
        max_seconds: if kind == Kind::Gif { u32::from(settings.gif_max_seconds) } else { 0 },
    });
    show_ui(app, geom, region);

    let job = Job { app: app.clone(), geom, region, settings };
    std::thread::spawn(move || {
        // Let the selection overlay finish hiding before the first frame.
        std::thread::sleep(std::time::Duration::from_millis(350));
        let result = run(kind, &job);
        let app = job.app.clone();
        app.state::<AppState>().rec_busy.store(false, Ordering::SeqCst);
        hide_frame(&app);
        match result {
            Ok(Some(Outcome { path, note })) => emit(&app, RecStatus {
                state: "done",
                kind: kind.as_str(),
                label: format!(
                    "{}{note}",
                    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                ),
                path: Some(path.to_string_lossy().into_owned()),
                max_seconds: 0,
            }),
            Ok(None) => hide_all(&app), // cancelled
            Err(message) => emit(&app, RecStatus {
                state: "error",
                kind: kind.as_str(),
                label: message,
                path: None,
                max_seconds: 0,
            }),
        }
    });
    Ok(())
}

#[allow(unused_variables)]
fn run(kind: Kind, job: &Job) -> Result<Option<Outcome>, String> {
    match kind {
        #[cfg(feature = "gif-recording")]
        Kind::Gif => crate::gif_rec::run(job),
        #[cfg(feature = "scrolling-capture")]
        Kind::Scroll => crate::scroll_cap::run(job),
        #[allow(unreachable_patterns)]
        _ => Err("Not available in this build".into()),
    }
}
