//! Encoding, saving and clipboard helpers.

use crate::settings::Settings;
use image::{codecs::jpeg::JpegEncoder, ImageEncoder};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tauri::AppHandle;

pub fn timestamp_name(ext: &str) -> String {
    prefixed_name("Screenshot", ext)
}

pub fn prefixed_name(prefix: &str, ext: &str) -> String {
    let now = chrono::Local::now();
    format!("{prefix}_{}.{}", now.format("%Y-%m-%d_%H-%M-%S"), ext)
}

/// Never overwrite: Screenshot_x.png -> Screenshot_x (2).png -> ...
pub fn unique_path(dir: &Path, file_name: &str) -> PathBuf {
    let candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = file_name.rsplit_once('.').unwrap_or((file_name, ""));
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}).{ext}")))
        .find(|p| !p.exists())
        .expect("unbounded iterator always yields")
}

pub fn encode_rgba(rgba: &[u8], width: u32, height: u32, settings: &Settings) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    if settings.format == "jpg" {
        // JPEG has no alpha channel.
        let rgb: Vec<u8> = rgba
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        JpegEncoder::new_with_quality(&mut out, settings.jpeg_quality)
            .write_image(&rgb, width, height, image::ExtendedColorType::Rgb8)
            .map_err(|e| e.to_string())?;
    } else {
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(rgba, width, height, image::ExtendedColorType::Rgba8)
            .map_err(|e| e.to_string())?;
    }
    Ok(out)
}

pub fn save_into_folder(app: &AppHandle, bytes: &[u8], settings: &Settings) -> Result<PathBuf, String> {
    let dir = settings.resolved_save_dir(app);
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let path = unique_path(&dir, &timestamp_name(settings.extension()));
    fs::write(&path, bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(path)
}

pub fn copy_rgba(rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
    let expected = width as usize * height as usize * 4;
    if width == 0 || height == 0 || rgba.len() != expected {
        return Err(format!("Bad image buffer: {} bytes for {width}x{height}", rgba.len()));
    }
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    clipboard
        .set_image(arboard::ImageData {
            width: width as usize,
            height: height as usize,
            bytes: std::borrow::Cow::Borrowed(rgba),
        })
        .map_err(|e| e.to_string())
}

pub fn copy_text(text: &str) -> Result<(), String> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text.to_owned()))
        .map_err(|e| e.to_string())
}
