//! Logo and text on screenshots, GIFs and videos. Settings draws both into one PNG
//! (the stamp, see src/shared/mark.ts); here it is only scaled, placed and blended.

use crate::settings::Settings;
use image::{imageops::FilterType, RgbaImage};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Manager,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Mark {
    pub shots: bool,
    pub gifs: bool,
    pub videos: bool,
    pub text: String,
    pub color: String,
    /// "tl", "tc", "tr", "bl", "bc" or "br".
    pub corner: String,
    /// Percent of the picture's width.
    pub size: u8,
    /// Percent.
    pub opacity: u8,
}

impl Default for Mark {
    fn default() -> Self {
        Self {
            shots: false,
            gifs: false,
            videos: false,
            text: String::new(),
            color: "#ffffff".into(),
            corner: "br".into(),
            size: 16,
            opacity: 85,
        }
    }
}

impl Mark {
    pub fn sanitized(mut self) -> Self {
        let fresh = Self::default();
        if !["tl", "tc", "tr", "bl", "bc", "br"].contains(&self.corner.as_str()) {
            self.corner = fresh.corner;
        }
        if self.color.len() != 7 || !self.color.starts_with('#') || !self.color[1..].bytes().all(|c| c.is_ascii_hexdigit()) {
            self.color = fresh.color;
        }
        self.size = self.size.clamp(5, 50);
        self.opacity = self.opacity.clamp(10, 100);
        self.text = self.text.chars().take(200).collect();
        self
    }
}

/// x, y, width, height on a picture of `w`×`h`; None where it would be unreadable.
fn place(stamp: (u32, u32), (w, h): (u32, u32), m: &Mark) -> Option<(u32, u32, u32, u32)> {
    if stamp.0 == 0 || stamp.1 == 0 {
        return None;
    }
    let (fw, fh) = (f64::from(w), f64::from(h));
    let k = (fw * f64::from(m.size) / 100.0 / f64::from(stamp.0)).min(fh * 0.4 / f64::from(stamp.1));
    let (sw, sh) = ((f64::from(stamp.0) * k).round() as u32, (f64::from(stamp.1) * k).round() as u32);
    if sw < 24 || sh < 8 {
        return None;
    }
    let gap = ((fw.min(fh) * 0.025).round() as u32).max(6);
    let corner = m.corner.as_bytes();
    let x = match corner[1] {
        b'l' => gap,
        b'r' => w.saturating_sub(sw + gap),
        _ => (w - sw) / 2,
    };
    let y = if corner[0] == b't' { gap } else { h.saturating_sub(sh + gap) };
    Some((x, y, sw, sh))
}

/// The stamp as it was saved, with colours multiplied by their opacity.
pub struct Stamp {
    picture: RgbaImage,
    mark: Mark,
    /// Ready for pictures of this size.
    ready: Option<((u32, u32), Option<Ready>)>,
}

struct Ready {
    px: RgbaImage,
    x: u32,
    y: u32,
}

impl Stamp {
    fn new(mut picture: RgbaImage, mark: Mark) -> Self {
        let strength = u32::from(mark.opacity);
        for p in picture.pixels_mut() {
            let a = u32::from(p[3]) * strength / 100;
            for c in 0..3 {
                p[c] = (u32::from(p[c]) * a / 255) as u8;
            }
            p[3] = a as u8;
        }
        Self { picture, mark, ready: None }
    }

    /// None = switched off for this kind, or nothing set up.
    pub fn load(app: &AppHandle, settings: &Settings, on: impl Fn(&Mark) -> bool) -> Option<Self> {
        if !on(&settings.mark) {
            return None;
        }
        let bytes = fs::read(file(app, "stamp")?).ok()?;
        match image::load_from_memory_with_format(&bytes, image::ImageFormat::Png) {
            Ok(picture) => Some(Self::new(picture.into_rgba8(), settings.mark.clone())),
            Err(e) => {
                log::warn!("logo and text: {e}");
                None
            }
        }
    }

    /// Draw it on the part (`x`, `y`, `w`, `h`) of a 4-byte picture that is `stride` wide.
    pub fn draw(&mut self, px: &mut [u8], stride: u32, (left, top, w, h): (u32, u32, u32, u32), bgra: bool) {
        if self.ready.as_ref().map(|r| r.0) != Some((w, h)) {
            let made = place(self.picture.dimensions(), (w, h), &self.mark).map(|(x, y, sw, sh)| Ready {
                px: image::imageops::resize(&self.picture, sw, sh, FilterType::Lanczos3),
                x,
                y,
            });
            self.ready = Some(((w, h), made));
        }
        let Some((_, Some(r))) = &self.ready else { return };
        for (sx, sy, p) in r.px.enumerate_pixels() {
            let (x, y) = (r.x + sx, r.y + sy);
            if p[3] == 0 || x >= w || y >= h {
                continue;
            }
            let i = ((top + y) as usize * stride as usize + (left + x) as usize) * 4;
            let Some(to) = px.get_mut(i..i + 3) else { continue };
            let rest = 255 - u32::from(p[3]);
            for c in 0..3 {
                let add = u32::from(if bgra { p[2 - c] } else { p[c] });
                to[c] = (u32::from(to[c]) * rest / 255 + add).min(255) as u8;
            }
        }
    }
}

/// Put it on a finished screenshot.
pub fn on_shot(app: &AppHandle, settings: &Settings, rgba: &mut [u8], w: u32, h: u32) {
    if let Some(mut stamp) = Stamp::load(app, settings, |m| m.shots) {
        stamp.draw(rgba, w, (0, 0, w, h), false);
    }
}

fn file(app: &AppHandle, which: &str) -> Option<PathBuf> {
    let name = match which {
        "logo" => "mark-logo.png",
        "stamp" => "mark-stamp.png",
        _ => return None,
    };
    app.path().app_config_dir().ok().map(|d| d.join(name))
}

/// PNG bytes, or nothing if there is no such picture.
#[tauri::command]
pub async fn mark_picture(app: AppHandle, which: String) -> Response {
    Response::new(file(&app, &which).and_then(|p| fs::read(p).ok()).unwrap_or_default())
}

/// Body: PNG bytes; empty removes it. Header `which`: "logo" or "stamp".
#[tauri::command]
pub async fn save_mark_picture(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let which = request.headers().get("which").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    let path = file(&app, &which).ok_or("No config directory available")?;
    let InvokeBody::Raw(bytes) = request.body() else { return Err("Expected a picture".into()) };
    if bytes.is_empty() {
        let _ = fs::remove_file(path);
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&path, bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(corner: &str, size: u8) -> Mark {
        Mark { corner: corner.into(), size, opacity: 100, ..Mark::default() }
    }

    #[test]
    fn sits_in_its_corner() {
        let hd = (1920, 1080);
        assert_eq!(place((700, 224), hd, &mark("br", 16)), Some((1586, 955, 307, 98)));
        assert_eq!(place((700, 224), hd, &mark("tl", 16)), Some((27, 27, 307, 98)));
        assert_eq!(place((700, 224), hd, &mark("bc", 16)), Some((806, 955, 307, 98)));
        // A tall logo does not cover the picture.
        assert_eq!(place((100, 400), (1000, 500), &mark("tr", 50)), Some((937, 13, 50, 200)));
        // Nothing unreadable on tiny pictures.
        assert_eq!(place((700, 224), (90, 40), &mark("br", 16)), None);
    }

    #[test]
    fn blends_with_the_right_colours() {
        let red = RgbaImage::from_pixel(100, 50, image::Rgba([255, 0, 0, 255]));
        for (bgra, want) in [(false, [255, 0, 0]), (true, [0, 0, 255])] {
            let mut stamp = Stamp::new(red.clone(), mark("tl", 50));
            let mut px = vec![100u8; 200 * 200 * 4];
            stamp.draw(&mut px, 200, (0, 0, 200, 200), bgra);
            let at = |x: usize, y: usize| &px[(y * 200 + x) * 4..][..3];
            assert_eq!(at(50, 30), want);
            assert_eq!(at(150, 150), [100, 100, 100]);
        }
        // Half opacity mixes half and half.
        let mut stamp = Stamp::new(red, Mark { opacity: 50, ..mark("tl", 50) });
        let mut px = vec![0u8; 200 * 200 * 4];
        stamp.draw(&mut px, 200, (0, 0, 200, 200), false);
        assert!((126..=128).contains(&px[(30 * 200 + 50) * 4]));
    }

    #[test]
    fn stays_inside_a_letterboxed_picture() {
        let white = RgbaImage::from_pixel(100, 50, image::Rgba([255, 255, 255, 255]));
        let mut stamp = Stamp::new(white, mark("br", 30));
        let mut px = vec![0u8; 400 * 200 * 4];
        stamp.draw(&mut px, 400, (100, 0, 200, 200), true);
        let lit: Vec<_> = (0..400 * 200).filter(|i| px[i * 4] > 0).map(|i| i % 400).collect();
        assert!(!lit.is_empty() && lit.iter().all(|x| (100..300).contains(x)));
    }

    #[test]
    fn repairs_broken_settings() {
        let m: Mark = serde_json::from_str(r#"{"corner":"middle","size":99,"color":"red"}"#).unwrap();
        let m = m.sanitized();
        assert_eq!((m.corner.as_str(), m.size, m.color.as_str()), ("br", 50, "#ffffff"));
    }
}
