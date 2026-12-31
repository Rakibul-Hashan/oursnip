//! Shared, thread-safe application state.

use crate::{
    capture::Frame,
    record::{BarPlace, BarView, RecStatus},
    settings::Settings,
};
use std::sync::{atomic::{AtomicBool, AtomicU64}, Mutex};
use tauri::{PhysicalPosition, PhysicalSize};

/// The monitor a capture was taken from (physical pixels).
#[derive(Clone, Copy, Debug)]
pub struct MonitorGeom {
    pub position: PhysicalPosition<i32>,
    pub size: PhysicalSize<u32>,
    pub scale: f64,
}

#[derive(Default)]
pub struct AppState {
    pub settings: Mutex<Settings>,
    /// The last captured frame, waiting to be pulled by the overlay.
    pub frame: Mutex<Option<Frame>>,
    /// True from the moment a capture starts until the overlay closes.
    pub overlay_busy: AtomicBool,
    /// Counts captures, so a late check can tell whether it is still about the same one.
    pub capture_count: AtomicU64,
    /// Monitor of the latest capture. The overlay is placed here (re-applied
    /// right before showing, in case a DPI change resized it) and GIF /
    /// scrolling capture record regions relative to it.
    pub capture_geometry: Mutex<Option<MonitorGeom>>,
    /// A GIF recording or scrolling capture is running.
    pub rec_busy: AtomicBool,
    /// Finish the running recording normally (save the result).
    pub rec_stop: AtomicBool,
    /// Abort the running recording (discard the result).
    pub rec_cancel: AtomicBool,
    /// GIF recording is paused (no frames are taken, time does not count).
    pub rec_pause: AtomicBool,
    /// Last status shown in the recording bar (so a freshly loaded bar can catch up).
    pub rec_status: Mutex<Option<RecStatus>>,
    /// Where the running recording's toolbar and outline belong.
    pub bar_place: Mutex<Option<BarPlace>>,
    /// What the toolbar looks like now and where the small circle was left.
    pub bar_view: Mutex<BarView>,
    /// Area position when the user started dragging it.
    pub drag_origin: Mutex<Option<(u32, u32)>>,
    /// Action to run right after the next area selection ("gif", "video", "scroll", "text").
    pub intent: Mutex<Option<String>>,
    /// Human-readable hotkey registration problems (shown in Settings).
    pub hotkey_errors: Mutex<Vec<String>>,
    /// First start after an update: the window shows what is new.
    pub just_updated: AtomicBool,
}
