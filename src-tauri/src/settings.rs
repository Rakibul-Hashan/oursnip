//! Persistent user settings, stored as JSON in the OS config directory.

use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use tauri::{AppHandle, Manager};

const FILE_NAME: &str = "settings.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Opens the area-selection overlay (Lightshot: "General hotkey").
    pub hotkey_capture: String,
    /// Captures the whole screen under the cursor and saves it straight to disk.
    pub hotkey_instant_save: String,
    /// "png" or "jpg".
    pub format: String,
    /// 1-100, used only for JPG.
    pub jpeg_quality: u8,
    /// Empty = <Pictures>/Screenshots.
    pub save_dir: String,
    /// true = show a "Save as" dialog, false = save silently into `save_dir`.
    pub ask_save_location: bool,
    /// Also copy the image to the clipboard after saving.
    pub copy_after_save: bool,
    /// Optional free ImgBB key to enable Upload / Search similar.
    pub imgbb_api_key: String,
    pub autostart: bool,
    /// Look for new versions on GitHub Releases in the background.
    pub auto_update: bool,
    pub default_color: String,
    pub default_line_width: u8,

    // ---- Optional modules (hide their buttons when off) ----
    pub enable_gif: bool,
    pub enable_scrolling: bool,

    // ---- GIF recording ----
    pub gif_fps: u8,
    pub gif_max_seconds: u16,
    pub gif_show_cursor: bool,

    // ---- Scrolling capture ----
    /// Mouse-wheel notches per step (smaller = more overlap = safer stitching).
    pub scroll_step: u8,
    /// Wait after each scroll so the page can finish rendering.
    pub scroll_delay_ms: u16,
    pub scroll_max_shots: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey_capture: "PrintScreen".into(),
            hotkey_instant_save: "Shift+PrintScreen".into(),
            format: "png".into(),
            jpeg_quality: 92,
            save_dir: String::new(),
            ask_save_location: true,
            copy_after_save: false,
            imgbb_api_key: String::new(),
            autostart: false,
            auto_update: true,
            default_color: "#ff1e1e".into(),
            default_line_width: 3,
            enable_gif: true,
            enable_scrolling: true,
            gif_fps: 12,
            gif_max_seconds: 30,
            gif_show_cursor: true,
            scroll_step: 2,
            scroll_delay_ms: 400,
            scroll_max_shots: 60,
        }
    }
}

impl Settings {
    /// Clamp/repair values that could come from a hand-edited file.
    pub fn sanitized(mut self) -> Self {
        if self.format != "jpg" {
            self.format = "png".into();
        }
        self.jpeg_quality = self.jpeg_quality.clamp(1, 100);
        self.default_line_width = self.default_line_width.clamp(1, 40);
        self.gif_fps = self.gif_fps.clamp(1, 30);
        self.gif_max_seconds = self.gif_max_seconds.clamp(1, 300);
        self.scroll_step = self.scroll_step.clamp(1, 10);
        self.scroll_delay_ms = self.scroll_delay_ms.clamp(100, 3000);
        self.scroll_max_shots = self.scroll_max_shots.clamp(2, 300);
        let color_ok = self.default_color.len() == 7
            && self.default_color.starts_with('#')
            && self.default_color[1..].chars().all(|c| c.is_ascii_hexdigit());
        if !color_ok {
            self.default_color = Settings::default().default_color;
        }
        self
    }

    pub fn extension(&self) -> &'static str {
        if self.format == "jpg" { "jpg" } else { "png" }
    }

    pub fn resolved_save_dir(&self, app: &AppHandle) -> PathBuf {
        if !self.save_dir.trim().is_empty() {
            return PathBuf::from(self.save_dir.trim());
        }
        app.path()
            .picture_dir()
            .or_else(|_| app.path().home_dir())
            .unwrap_or_else(|_| std::env::temp_dir())
            .join("Screenshots")
    }
}

fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join(FILE_NAME))
}

pub fn load(app: &AppHandle) -> Settings {
    settings_path(app)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .unwrap_or_default()
        .sanitized()
}

pub fn persist(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = settings_path(app).ok_or("No config directory available")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    // Write-then-rename so a crash never leaves a half-written settings file.
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}
