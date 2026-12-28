//! Recent files: what the app saved, newest first, with previews and actions.
//!
//! The list is the app's own files in the two save folders plus a small record
//! (`recent.json`) of files saved elsewhere through "Save as". Only files on
//! that list can be opened, copied or deleted from the window.

use crate::{settings, state::AppState};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use tauri::{ipc::Response, AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

/// How many files the window shows, and how many saved paths are remembered.
const MAX_ITEMS: usize = 200;
/// Longer side of a preview, in pixels.
const THUMB_SIZE: u32 = 360;
/// File names made by this app (see `output::prefixed_name`).
const PREFIXES: [&str; 4] = ["Screenshot_", "Scrolling_", "Recording_", "Video_"];

#[derive(Debug, Clone, Serialize)]
pub struct RecentItem {
    path: String,
    name: String,
    /// "image", "gif" or "video".
    kind: &'static str,
    /// Bytes.
    size: u64,
    /// Milliseconds since 1970.
    modified: u64,
}

fn kind_of(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" => Some("image"),
        "gif" => Some("gif"),
        "mp4" => Some("video"),
        _ => None,
    }
}

fn is_our_name(name: &str) -> bool {
    PREFIXES.iter().any(|p| name.starts_with(p))
}

fn item(path: &Path) -> Option<RecentItem> {
    let kind = kind_of(path)?;
    let meta = fs::metadata(path).ok().filter(|m| m.is_file())?;
    let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis();
    Some(RecentItem {
        path: path.to_string_lossy().into_owned(),
        name: path.file_name()?.to_string_lossy().into_owned(),
        kind,
        size: meta.len(),
        modified: u64::try_from(modified).unwrap_or(u64::MAX),
    })
}

fn record_file(app: &AppHandle) -> Option<PathBuf> {
    settings::settings_path(app).map(|p| p.with_file_name("recent.json"))
}

fn remembered(app: &AppHandle) -> Vec<PathBuf> {
    record_file(app)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Remember a file the app just wrote and refresh the open window.
pub fn add(app: &AppHandle, path: &Path) {
    let mut list = remembered(app);
    list.retain(|p| p != path);
    list.insert(0, path.to_path_buf());
    list.truncate(MAX_ITEMS);
    if let (Some(file), Ok(json)) = (record_file(app), serde_json::to_string(&list)) {
        if let Err(e) = fs::write(file, json) {
            log::warn!("recent files: {e}");
        }
    }
    let _ = app.emit("recent:changed", ());
}

fn newest_first(mut items: Vec<RecentItem>) -> Vec<RecentItem> {
    items.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| b.name.cmp(&a.name)));
    items.truncate(MAX_ITEMS);
    items
}

fn collect(app: &AppHandle) -> Vec<RecentItem> {
    let dirs = {
        let s = app.state::<AppState>().settings.lock().unwrap().clone();
        [s.resolved_save_dir(app), s.resolved_video_dir(app)]
    };
    let mut paths: HashSet<PathBuf> = remembered(app).into_iter().collect();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else { continue };
        paths.extend(
            entries.flatten().filter(|e| is_our_name(&e.file_name().to_string_lossy())).map(|e| e.path()),
        );
    }
    newest_first(paths.iter().filter_map(|p| item(p)).collect())
}

/// The path, if it is on the list.
fn listed(app: &AppHandle, path: &str) -> Result<PathBuf, String> {
    collect(app)
        .iter()
        .find(|i| i.path == path)
        .map(|i| PathBuf::from(&i.path))
        .ok_or_else(|| "That file is no longer there".into())
}

#[tauri::command]
pub async fn recent_files(app: AppHandle) -> Vec<RecentItem> {
    collect(&app)
}

/// A small JPEG preview. Fails when there is none; the window then shows an icon.
#[tauri::command]
pub async fn recent_thumb(app: AppHandle, path: String) -> Result<Response, String> {
    let path = listed(&app, &path)?;
    // Shell previews need their own COM apartment, so use a fresh thread.
    let (w, h, rgb) = std::thread::spawn(move || shell_thumb(&path).or_else(|_| decoded_thumb(&path)))
        .join()
        .map_err(|_| "preview failed".to_string())??;
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
        .encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(Response::new(out))
}

/// `action`: "open", "reveal", "copy" or "delete" (to the Recycle Bin).
#[tauri::command]
pub async fn recent_action(app: AppHandle, path: String, action: String) -> Result<(), String> {
    let path = listed(&app, &path)?;
    match action.as_str() {
        "open" => app
            .opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(|e| e.to_string()),
        "reveal" => tauri_plugin_opener::reveal_item_in_dir(path).map_err(|e| e.to_string()),
        // As a file, so it can be pasted into chats, mail and folders alike.
        "copy" => arboard::Clipboard::new()
            .and_then(|mut c| c.set().file_list(&[path]))
            .map_err(|e| e.to_string()),
        "delete" => {
            recycle(&path)?;
            let _ = app.emit("recent:changed", ());
            Ok(())
        }
        other => Err(format!("Unknown action {other}")),
    }
}

type Rgb = (u32, u32, Vec<u8>);

fn decoded_thumb(path: &Path) -> Result<Rgb, String> {
    let img = image::open(path).map_err(|e| e.to_string())?.thumbnail(THUMB_SIZE, THUMB_SIZE).to_rgb8();
    Ok((img.width(), img.height(), img.into_raw()))
}

/// The preview Explorer shows; works for images, GIFs and videos.
#[cfg(all(windows, feature = "video-recording"))]
fn shell_thumb(path: &Path) -> Result<Rgb, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::SIZE,
            Graphics::Gdi::{
                DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
                DIB_RGB_COLORS,
            },
            System::Com::{CoInitializeEx, CoUninitialize, IBindCtx, COINIT_APARTMENTTHREADED},
            UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY},
        },
    };
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            // SAFETY: paired with the successful CoInitializeEx below.
            unsafe { CoUninitialize() };
        }
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `wide` is NUL-terminated and outlives the calls; the pixel buffer is
    // sized from the bitmap itself; the bitmap and DC are released on every path.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(|e| e.to_string())?;
        let _com = Com;
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None::<&IBindCtx>).map_err(|e| e.to_string())?;
        let size = SIZE { cx: THUMB_SIZE as i32, cy: THUMB_SIZE as i32 };
        let bitmap = factory.GetImage(size, SIIGBF_THUMBNAILONLY | SIIGBF_RESIZETOFIT).map_err(|e| e.to_string())?;

        let mut info = BITMAP::default();
        let got = GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut info).cast()));
        let (w, h) = (info.bmWidth, info.bmHeight.abs());
        let mut bgra = vec![0u8; (w.max(0) as usize) * (h.max(0) as usize) * 4];
        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top row first
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut lines = 0;
        if got != 0 && !bgra.is_empty() {
            let dc = GetDC(None);
            lines = GetDIBits(dc, bitmap, 0, h as u32, Some(bgra.as_mut_ptr().cast()), &raw mut header, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
        }
        let _ = DeleteObject(bitmap.into());
        if lines == 0 {
            return Err("no preview".into());
        }
        Ok((w as u32, h as u32, bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect()))
    }
}

#[cfg(not(all(windows, feature = "video-recording")))]
fn shell_thumb(_path: &Path) -> Result<Rgb, String> {
    Err("not available".into())
}

#[cfg(all(windows, feature = "video-recording"))]
fn recycle(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::PCWSTR,
        Win32::UI::Shell::{
            SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW,
        },
    };
    // A list of paths, so it ends with two NULs.
    let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        ..Default::default()
    };
    // SAFETY: `from` is double-NUL-terminated and outlives the call.
    match unsafe { SHFileOperationW(&raw mut op) } {
        0 => Ok(()),
        code => Err(format!("Could not delete the file (error {code})")),
    }
}

#[cfg(not(all(windows, feature = "video-recording")))]
fn recycle(path: &Path) -> Result<(), String> {
    fs::remove_file(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_files_count() {
        assert!(is_our_name("Screenshot_2026-12-28_10-00-00.png"));
        assert!(!is_our_name("Screenshot 2026-12-28 100000.png"), "Windows' own tool");
        assert_eq!(kind_of(Path::new("a/Video_1.MP4")), Some("video"));
        assert_eq!(kind_of(Path::new("notes.txt")), None);
    }

    #[test]
    fn newest_comes_first() {
        let it = |name: &str, modified| RecentItem {
            path: name.into(),
            name: name.into(),
            kind: "image",
            size: 1,
            modified,
        };
        let list = newest_first(vec![it("a", 1), it("b", 3), it("c", 2)]);
        assert_eq!(list.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["b", "c", "a"]);
    }
}
