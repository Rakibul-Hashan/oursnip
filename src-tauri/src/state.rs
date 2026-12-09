//! Shared, thread-safe application state.

use crate::{capture::Frame, settings::Settings};
use std::sync::{atomic::AtomicBool, Mutex};
use tauri::{PhysicalPosition, PhysicalSize};

#[derive(Default)]
pub struct AppState {
    pub settings: Mutex<Settings>,
    /// The last captured frame, waiting to be pulled by the overlay.
    pub frame: Mutex<Option<Frame>>,
    /// True from the moment a capture starts until the overlay closes.
    pub overlay_busy: AtomicBool,
    /// Where the overlay must sit for the current capture (re-applied right
    /// before showing, in case a DPI change between monitors resized it).
    pub overlay_geometry: Mutex<Option<(PhysicalPosition<i32>, PhysicalSize<u32>)>>,
    /// Human-readable hotkey registration problems (shown in Settings).
    pub hotkey_errors: Mutex<Vec<String>>,
}
