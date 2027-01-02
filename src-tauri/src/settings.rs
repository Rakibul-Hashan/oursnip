//! Persistent user settings, stored as JSON in the OS config directory.

use crate::{mark::Mark, tools::ToolPrefs, webcam::Webcam};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use tauri::{AppHandle, Manager};

const FILE_NAME: &str = "settings.json";
const OCR_LANGS: [&str; 5] = ["la", "bn", "hi", "ur", "ar"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Opens the area-selection overlay (Lightshot: "General hotkey").
    pub hotkey_capture: String,
    /// Captures the whole screen under the cursor and saves it straight to disk.
    pub hotkey_instant_save: String,
    // ---- More hotkeys (empty = off) ----
    /// Scrolling capture.
    pub hotkey_scroll: String,
    /// Text from screen.
    pub hotkey_text: String,
    /// Video of an area.
    pub hotkey_video: String,
    /// Video of a screen or window.
    pub hotkey_video_window: String,
    /// GIF.
    pub hotkey_gif: String,
    /// Quick-access panel.
    pub hotkey_panel: String,
    /// Screenshots folder.
    pub hotkey_folder: String,
    /// Recording: pause / resume.
    pub hotkey_pause: String,
    /// Recording: stop and save.
    pub hotkey_stop: String,
    /// Recording: show / hide the toolbar.
    pub hotkey_toolbar: String,
    /// Recording: discard (asks first).
    pub hotkey_discard: String,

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
    /// On by default: the hotkeys only work while the app is running.
    pub autostart: bool,
    /// Look for new versions on GitHub Releases in the background.
    pub auto_update: bool,
    pub default_color: String,
    pub default_line_width: u8,

    // ---- Optional modules (hide their buttons when off) ----
    pub enable_gif: bool,
    pub enable_scrolling: bool,
    pub enable_video: bool,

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

    // ---- Video recording ----
    /// "source", "2160", "1440", "1080", "720" or "480" (target height; never upscales).
    pub video_resolution: String,
    pub video_fps: u8,
    /// "tiny", "small", "balanced", "high" or "original" (every pixel, very high bit rate).
    pub video_quality: String,
    /// "h264" (plays everywhere) or "hevc" (smaller, needs GPU support).
    pub video_codec: String,
    pub video_system_audio: bool,
    pub video_mic: bool,
    pub video_show_cursor: bool,
    /// Name of the microphone; empty = the one Windows uses by default.
    pub video_mic_device: String,
    /// Empty = <Videos>/OurSnip.
    pub video_dir: String,
    /// Stop a video by itself after this many minutes (0 = never).
    pub video_max_minutes: u16,

    // ---- Recording toolbar ----
    /// Seconds to count down before a GIF or video starts: 0, 3, 5 or 10.
    pub rec_countdown: u8,
    /// Toolbar while recording: "full", "dot" (small circle) or "hidden".
    pub rec_bar: String,
    /// Ask before throwing a running recording away.
    pub confirm_discard: bool,

    /// Show the options bar (area, sound, microphone…) before a recording starts.
    pub rec_setup: bool,
    /// Count 3-2-1 in the middle of the recorded area.
    pub rec_big_countdown: bool,
    /// Dashed outline (as in the editor) instead of a solid one.
    pub rec_dashed: bool,
    /// The outline pulses softly while recording.
    pub rec_pulse: bool,
    /// "Move" pill next to the area. The outline can be dragged either way.
    pub rec_grip: bool,

    // ---- Mouse and keys in GIFs and videos ----
    /// Highlight around the pointer and a ring for every click.
    pub fx_mouse: bool,
    /// Click sound in videos.
    pub fx_click_sound: bool,
    /// "off", "shortcuts" (combinations and special keys) or "all".
    pub fx_keys: String,
    /// Video only: "off", "clicks" (zoom in when clicking) or "always".
    pub fx_zoom: String,
    /// Percent, 125-300.
    pub fx_zoom_level: u16,

    // ---- Text from screen ----
    /// Languages to look for: "la" (English, Spanish, signs), "bn", "hi", "ur", "ar".
    pub ocr_langs: Vec<String>,
    /// Copy the text as soon as it was read.
    pub ocr_auto_copy: bool,

    /// Logo and text on screenshots, GIFs and videos.
    pub mark: Mark,

    /// Open the app window after an update to show what changed.
    pub open_after_update: bool,
    // The rest has its own switches: `save_settings` leaves it alone.
    /// Webcam picture in recordings. Changed with the `webcam_*` commands only.
    pub webcam: Webcam,
    /// Tools during a recording. Changed with the `tools_set` command only.
    pub tools: ToolPrefs,
    /// Show the detailed options.
    pub advanced: bool,
    /// Version that ran last, to notice updates.
    pub last_version: String,
    /// "dark" or "light". Changed with the `set_theme` command only.
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey_capture: "PrintScreen".into(),
            hotkey_instant_save: "Shift+PrintScreen".into(),
            hotkey_scroll: "Ctrl+Alt+S".into(),
            hotkey_text: "Ctrl+Alt+T".into(),
            hotkey_video: "Ctrl+Alt+V".into(),
            hotkey_video_window: "Ctrl+Alt+W".into(),
            hotkey_gif: "Ctrl+Alt+G".into(),
            hotkey_panel: "Ctrl+Alt+O".into(),
            hotkey_folder: "Ctrl+Alt+F".into(),
            hotkey_pause: "Ctrl+Alt+P".into(),
            hotkey_stop: "Ctrl+Alt+X".into(),
            hotkey_toolbar: "Ctrl+Alt+H".into(),
            hotkey_discard: "Ctrl+Alt+D".into(),
            format: "png".into(),
            jpeg_quality: 92,
            save_dir: String::new(),
            ask_save_location: true,
            copy_after_save: false,
            imgbb_api_key: String::new(),
            autostart: true,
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
            enable_video: true,
            video_resolution: "1080".into(),
            video_fps: 30,
            video_quality: "balanced".into(),
            video_codec: "h264".into(),
            video_system_audio: true,
            video_mic: false,
            video_show_cursor: true,
            video_mic_device: String::new(),
            video_dir: String::new(),
            video_max_minutes: 0,
            rec_countdown: 3,
            rec_bar: "full".into(),
            confirm_discard: true,
            rec_setup: true,
            rec_big_countdown: true,
            rec_dashed: true,
            rec_pulse: true,
            rec_grip: true,
            fx_mouse: false,
            fx_click_sound: false,
            fx_keys: "off".into(),
            fx_zoom: "off".into(),
            fx_zoom_level: 175,
            ocr_langs: OCR_LANGS.map(String::from).to_vec(),
            ocr_auto_copy: true,
            mark: Mark::default(),
            open_after_update: true,
            webcam: Webcam::default(),
            tools: ToolPrefs::default(),
            advanced: false,
            last_version: String::new(),
            theme: "dark".into(),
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
        if !["source", "2160", "1440", "1080", "720", "480"].contains(&self.video_resolution.as_str()) {
            self.video_resolution = "1080".into();
        }
        if ![15, 24, 30, 60].contains(&self.video_fps) {
            self.video_fps = 30;
        }
        if !["tiny", "small", "balanced", "high", "original"].contains(&self.video_quality.as_str()) {
            self.video_quality = "balanced".into();
        }
        self.video_max_minutes = self.video_max_minutes.min(600);
        if ![0, 3, 5, 10].contains(&self.rec_countdown) {
            self.rec_countdown = 3;
        }
        // "mini" was the timer-only bar of 0.5 and 0.6.
        if self.rec_bar == "mini" {
            self.rec_bar = "dot".into();
        }
        if !["off", "shortcuts", "all"].contains(&self.fx_keys.as_str()) {
            self.fx_keys = "off".into();
        }
        if !["off", "clicks", "always"].contains(&self.fx_zoom.as_str()) {
            self.fx_zoom = "off".into();
        }
        self.ocr_langs.retain(|l| OCR_LANGS.contains(&l.as_str()));
        if self.ocr_langs.is_empty() {
            self.ocr_langs.push(OCR_LANGS[0].into());
        }
        self.fx_zoom_level = self.fx_zoom_level.clamp(125, 300);
        self.webcam = self.webcam.sanitized();
        self.mark = self.mark.sanitized();
        self.tools = self.tools.sanitized();
        if self.theme != "light" {
            self.theme = "dark".into();
        }
        if !["full", "dot", "hidden"].contains(&self.rec_bar.as_str()) {
            self.rec_bar = "full".into();
        }
        if self.video_codec != "hevc" {
            self.video_codec = "h264".into();
        }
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

/// "0.9.0" is older than (0, 10, 1). An unknown version counts as old.
fn older_than(version: &str, limit: (u32, u32, u32)) -> bool {
    let mut parts = version.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let mut next = || parts.next().unwrap_or(0);
    (next(), next(), next()) < limit
}

impl Settings {
    /// Changes for people who used an earlier version. Runs once per update.
    pub fn migrate(&mut self, from_version: &str) {
        // Autostart used to be off by default, so after a restart of the
        // computer no hotkey worked until the app was opened by hand.
        if older_than(from_version, (0, 10, 1)) {
            self.autostart = true;
        }
    }

    /// Take over what has its own switch, so a form opened earlier cannot undo it.
    pub fn keep_switches(&mut self, current: &Settings) {
        self.theme.clone_from(&current.theme);
        self.last_version.clone_from(&current.last_version);
        self.advanced = current.advanced;
        self.webcam.clone_from(&current.webcam);
        self.tools.clone_from(&current.tools);
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn resolved_video_dir(&self, app: &AppHandle) -> PathBuf {
        if !self.video_dir.trim().is_empty() {
            return PathBuf::from(self.video_dir.trim());
        }
        app.path()
            .video_dir()
            .or_else(|_| app.path().home_dir())
            .unwrap_or_else(|_| std::env::temp_dir())
            .join(crate::APP_NAME)
    }
}

pub fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join(FILE_NAME))
}

fn backup_path(path: &std::path::Path) -> PathBuf {
    path.with_file_name("settings.backup.json")
}

fn read_settings(path: &std::path::Path) -> Option<Result<Settings, String>> {
    let text = fs::read_to_string(path).ok()?;
    // Tolerate a UTF-8 BOM (e.g. after editing the file in some Windows editors).
    Some(serde_json::from_str::<Settings>(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string()))
}

/// Load settings, never silently losing the user's hotkeys:
/// settings.json → settings.backup.json → defaults. A file that cannot be
/// parsed is kept as settings.broken.json instead of being overwritten.
pub fn load(app: &AppHandle) -> Settings {
    let Some(path) = settings_path(app) else {
        return Settings::default();
    };
    match read_settings(&path) {
        Some(Ok(s)) => return s.sanitized(),
        Some(Err(e)) => {
            log::warn!("settings.json unreadable ({e}); keeping a copy as settings.broken.json");
            let _ = fs::copy(&path, path.with_file_name("settings.broken.json"));
        }
        None => {}
    }
    match read_settings(&backup_path(&path)) {
        Some(Ok(s)) => {
            log::warn!("restored settings from settings.backup.json");
            s.sanitized()
        }
        _ => Settings::default(),
    }
}

pub fn persist(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = settings_path(app).ok_or("No config directory available")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;

    // Write-then-rename so a crash never leaves a half-written file. Antivirus
    // or backup tools can briefly lock settings.json on Windows, so retry, and
    // fall back to a direct write rather than failing to save.
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &json).map_err(|e| e.to_string())?;
    let mut renamed = false;
    for _ in 0..5 {
        if fs::rename(&tmp, &path).is_ok() {
            renamed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    if !renamed {
        let _ = fs::remove_file(&tmp);
        fs::write(&path, &json).map_err(|e| format!("Could not save settings: {e}"))?;
    }
    // Second copy for recovery.
    let _ = fs::write(backup_path(&path), &json);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_files_keep_their_hotkeys() {
        // A settings file from an older version: only some fields, plus a BOM.
        let json = "\u{feff}{\"hotkeyCapture\":\"Ctrl+Shift+X\",\"hotkeyInstantSave\":\"\"}";
        let dir = std::env::temp_dir().join("oursnip-settings-test");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("settings.json");
        fs::write(&path, json).unwrap();
        let s = read_settings(&path).unwrap().unwrap().sanitized();
        assert_eq!(s.hotkey_capture, "Ctrl+Shift+X");
        assert_eq!(s.hotkey_instant_save, "");
        assert_eq!(s.gif_fps, Settings::default().gif_fps, "new fields get defaults");
    }

    #[test]
    fn timer_only_bar_becomes_the_circle() {
        let s: Settings = serde_json::from_str(r#"{"recBar":"mini","theme":"neon"}"#).unwrap();
        let s = s.sanitized();
        assert_eq!((s.rec_bar.as_str(), s.theme.as_str()), ("dot", "dark"));
    }

    #[test]
    fn autostart_is_switched_on_once() {
        let mut s = Settings { autostart: false, ..Settings::default() };
        s.migrate("0.10.0");
        assert!(s.autostart);
        s.autostart = false;
        s.migrate("0.10.1");
        assert!(!s.autostart);
        s.migrate("");
        assert!(s.autostart);
    }

    #[test]
    fn text_languages_are_checked() {
        let s: Settings = serde_json::from_str(r#"{"ocrLangs":["bn","xx"]}"#).unwrap();
        assert_eq!(s.sanitized().ocr_langs, ["bn"]);
        let s: Settings = serde_json::from_str(r#"{"ocrLangs":[]}"#).unwrap();
        assert_eq!(s.sanitized().ocr_langs, ["la"]);
        assert_eq!(serde_json::from_str::<Settings>("{}").unwrap().ocr_langs.len(), 5);
    }

    #[test]
    fn unknown_fields_from_newer_versions_are_ignored() {
        let s: Settings = serde_json::from_str(r#"{"hotkeyCapture":"F9","someFutureOption":true}"#).unwrap();
        assert_eq!(s.hotkey_capture, "F9");
    }
}
