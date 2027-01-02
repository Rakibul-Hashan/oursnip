//! Mouse and keyboard effects drawn into recordings: pointer highlight, click
//! rings, pressed keys, and a zoom that follows the mouse.
//!
//! This part only does the maths and the drawing, so it is tested on any OS.
//! `input.rs` watches the mouse and keyboard.

#![cfg_attr(not(windows), allow(dead_code))]

use crate::{settings::Settings, tools::Style};
use std::time::{Duration, Instant};

const CLICK_TIME: f64 = 0.45; // seconds a click ring lasts
const KEY_HOLD: f64 = 1.3; // seconds a key label stays, then it fades
const KEY_FADE: f64 = 0.25;
/// "Zoom in on clicks": back to the full picture after this long without one.
const ZOOM_HOLD: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    Off,
    Clicks,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keys {
    Off,
    /// Key combinations and special keys. Typed text stays private.
    Shortcuts,
    All,
}

/// What the user switched on.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    pub mouse: bool,
    pub keys: Keys,
    pub zoom: Zoom,
    pub level: f64,
    pub click_sound: bool,
}

impl Look {
    pub fn from_settings(s: &Settings) -> Self {
        Self {
            mouse: s.fx_mouse,
            keys: match s.fx_keys.as_str() {
                "shortcuts" => Keys::Shortcuts,
                "all" => Keys::All,
                _ => Keys::Off,
            },
            zoom: match s.fx_zoom.as_str() {
                "clicks" => Zoom::Clicks,
                "always" => Zoom::Always,
                _ => Zoom::Off,
            },
            level: f64::from(s.fx_zoom_level) / 100.0,
            click_sound: s.fx_click_sound,
        }
    }

    /// Something has to be drawn or zoomed.
    pub fn visible(&self) -> bool {
        self.mouse || self.keys != Keys::Off || self.zoom != Zoom::Off
    }

    pub fn needs_input(&self) -> bool {
        self.visible() || self.click_sound
    }
}

/// A mouse press, in the coordinates of the recorded picture.
#[derive(Debug, Clone, Copy)]
pub struct Click {
    pub x: f64,
    pub y: f64,
    pub at: Instant,
}

/// Input state for one frame, in picture coordinates.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub cursor: Option<(f64, f64)>,
    pub clicks: Vec<Click>,
    /// Label and the time it last changed.
    pub key: Option<(String, Instant)>,
}

/// Part of the picture that is shown: x, y, width, height.
pub type View = (f64, f64, f64, f64);

/// Smooth zoom that keeps the mouse in the picture.
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    zoom: f64,
    x: f64,
    y: f64,
}

impl Camera {
    pub fn new(size: (f64, f64)) -> Self {
        Self { zoom: 1.0, x: size.0 / 2.0, y: size.1 / 2.0 }
    }

    /// Move `dt` seconds towards `target` zoom. Returns true while it moves.
    pub fn step(&mut self, target: f64, cursor: Option<(f64, f64)>, size: (f64, f64), dt: f64) -> bool {
        let before = *self;
        let ease = 1.0 - (-dt * 5.0).exp();
        self.zoom += (target - self.zoom) * ease;
        if (self.zoom - target).abs() < 0.002 {
            self.zoom = target;
        }
        // The view only moves when the mouse leaves its middle, so small
        // movements do not make the whole picture swim.
        let calm = (size.0 / self.zoom * 0.22, size.1 / self.zoom * 0.22);
        let (tx, ty) = match cursor {
            Some((cx, cy)) if target > 1.0 => {
                (self.x.clamp(cx - calm.0, cx + calm.0), self.y.clamp(cy - calm.1, cy + calm.1))
            }
            _ => (self.x, self.y),
        };
        self.x += (tx - self.x) * ease;
        self.y += (ty - self.y) * ease;
        let half = (size.0 / self.zoom / 2.0, size.1 / self.zoom / 2.0);
        self.x = self.x.clamp(half.0, (size.0 - half.0).max(half.0));
        self.y = self.y.clamp(half.1, (size.1 - half.1).max(half.1));
        (self.zoom - before.zoom).abs() > 1e-4 || (self.x - before.x).abs() > 0.05 || (self.y - before.y).abs() > 0.05
    }

    /// `None` = the whole picture.
    pub fn view(&self, size: (f64, f64)) -> Option<View> {
        if self.zoom <= 1.001 {
            return None;
        }
        let (w, h) = (size.0 / self.zoom, size.1 / self.zoom);
        Some(((self.x - w / 2.0).max(0.0), (self.y - h / 2.0).max(0.0), w, h))
    }
}

/// Decides when a new frame is needed and draws it.
pub struct Effects {
    pub look: Look,
    camera: Option<Camera>,
    last: Instant,
    cursor: Option<(f64, f64)>,
    was_active: bool,
    font: Option<fontdue::Font>,
}

impl Effects {
    pub fn new(look: Look) -> Self {
        Self {
            look,
            camera: None,
            last: Instant::now(),
            cursor: None,
            was_active: false,
            font: if look.keys == Keys::Off { None } else { system_font() },
        }
    }

    /// Advance to `now`. Returns whether the picture has to be drawn again.
    pub fn advance(&mut self, input: &Snapshot, size: (f64, f64), now: Instant) -> bool {
        // A pause must not make the camera jump.
        let dt = now.saturating_duration_since(self.last).as_secs_f64().min(0.1);
        self.last = now;
        let camera = self.camera.get_or_insert_with(|| Camera::new(size));
        // Clicks next to the recorded area (the toolbar, say) do not count.
        let inside = |c: &Click| c.x >= 0.0 && c.y >= 0.0 && c.x < size.0 && c.y < size.1;
        let recent = input.clicks.iter().any(|c| inside(c) && age(c.at, now) < ZOOM_HOLD);
        let target = match self.look.zoom {
            Zoom::Always => self.look.level,
            Zoom::Clicks if recent => self.look.level,
            _ => 1.0,
        };
        let mut active = camera.step(target, input.cursor, size, dt);
        if self.look.mouse {
            active |= input.cursor != self.cursor;
            active |= input.clicks.iter().any(|c| age(c.at, now) < CLICK_TIME);
        }
        self.cursor = input.cursor;
        active |= input.key.as_ref().is_some_and(|(_, at)| age(*at, now) < KEY_HOLD + KEY_FADE);
        // One more frame after everything has gone, to clear it.
        let draw = active || self.was_active;
        self.was_active = active;
        draw
    }

    pub fn view(&self, size: (f64, f64)) -> Option<View> {
        self.camera.as_ref().and_then(|c| c.view(size))
    }

    /// Draw on the finished picture. `view` is the part of the source it shows and
    /// `place` (x, y, w, h) where that part lies on the canvas.
    pub fn paint(&self, canvas: &mut Pixels, input: &Snapshot, view: View, place: View, now: Instant) {
        let k = place.2 / view.2;
        let to = |x: f64, y: f64| (place.0 + (x - view.0) * k, place.1 + (y - view.1) * k);
        // Same look on a small GIF and a 4K video.
        let unit = (f64::from(canvas.h) / 1080.0).clamp(0.55, 2.5);
        if self.look.mouse {
            if let Some((x, y)) = input.cursor {
                let (x, y) = to(x, y);
                canvas.ring(x, y, 0.0, 30.0 * unit, HIGHLIGHT, 0.3);
            }
            for c in &input.clicks {
                let t = age(c.at, now) / CLICK_TIME;
                if t < 1.0 {
                    let (x, y) = to(c.x, c.y);
                    let grow = 1.0 - (1.0 - t).powi(3);
                    let r = (14.0 + 34.0 * grow) * unit;
                    canvas.ring(x, y, r - 5.0 * unit, r, CLICK, 0.95 * (1.0 - t));
                }
            }
        }
        if let (Some(font), Some((text, at))) = (&self.font, &input.key) {
            let alpha = 1.0 - ((age(*at, now) - KEY_HOLD) / KEY_FADE).clamp(0.0, 1.0);
            if alpha > 0.0 {
                key_label(canvas, font, text, unit, alpha);
            }
        }
    }
}

fn age(at: Instant, now: Instant) -> f64 {
    now.saturating_duration_since(at).as_secs_f64()
}

type Rgb = [u8; 3];
const HIGHLIGHT: Rgb = [255, 214, 10];
const CLICK: Rgb = [255, 69, 58];

/// A top-down 4-byte picture.
pub struct Pixels<'a> {
    pub px: &'a mut [u8],
    pub w: u32,
    pub h: u32,
    /// Blue first (video) instead of red first (GIF).
    pub bgra: bool,
}

impl Pixels<'_> {
    fn blend(&mut self, x: i32, y: i32, color: Rgb, alpha: f64) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || alpha <= 0.0 {
            return;
        }
        let i = (y as usize * self.w as usize + x as usize) * 4;
        let a = (alpha.min(1.0) * 256.0) as u32;
        for c in 0..3 {
            let to = u32::from(if self.bgra { color[2 - c] } else { color[c] });
            let from = u32::from(self.px[i + c]);
            self.px[i + c] = ((from * (256 - a) + to * a) >> 8) as u8;
        }
    }

    /// Smooth ring between two radii (inner 0 = disc).
    fn ring(&mut self, cx: f64, cy: f64, inner: f64, outer: f64, color: Rgb, alpha: f64) {
        let (x0, x1) = ((cx - outer - 1.0).floor() as i32, (cx + outer + 1.0).ceil() as i32);
        let (y0, y1) = ((cy - outer - 1.0).floor() as i32, (cy + outer + 1.0).ceil() as i32);
        for y in y0.max(0)..=y1.min(self.h as i32 - 1) {
            for x in x0.max(0)..=x1.min(self.w as i32 - 1) {
                let d = (f64::from(x) + 0.5 - cx).hypot(f64::from(y) + 0.5 - cy);
                let mut cover = (outer - d + 0.5).clamp(0.0, 1.0);
                if inner > 0.0 {
                    cover = cover.min((d - inner + 0.5).clamp(0.0, 1.0));
                }
                self.blend(x, y, color, alpha * cover);
            }
        }
    }

    /// Rounded box; `r` is the corner radius.
    fn pill(&mut self, (x, y, w, h): View, r: f64, color: Rgb, alpha: f64) {
        for py in (y.floor() as i32).max(0)..=((y + h).ceil() as i32).min(self.h as i32 - 1) {
            for px in (x.floor() as i32).max(0)..=((x + w).ceil() as i32).min(self.w as i32 - 1) {
                // Distance to the box shrunk by the radius.
                let dx = (x + r - f64::from(px) - 0.5).max(f64::from(px) + 0.5 - (x + w - r)).max(0.0);
                let dy = (y + r - f64::from(py) - 0.5).max(f64::from(py) + 0.5 - (y + h - r)).max(0.0);
                self.blend(px, py, color, alpha * (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0));
            }
        }
    }
}

/// Draw a picture with transparent parts (`rgba`, `w`×`h`) into the place `to`.
pub fn lay_over(c: &mut Pixels, rgba: &[u8], w: u32, h: u32, to: View) {
    if to.2 < 1.0 || to.3 < 1.0 || rgba.len() < w as usize * h as usize * 4 {
        return;
    }
    let (kx, ky) = (f64::from(w) / to.2, f64::from(h) / to.3);
    let range = |a: f64, len: f64, max: u32| (a.round().max(0.0) as u32, ((a + len).round().max(0.0) as u32).min(max));
    let ((x0, x1), (y0, y1)) = (range(to.0, to.2, c.w), range(to.1, to.3, c.h));
    for y in y0..y1 {
        let sy = ((f64::from(y) + 0.5 - to.1) * ky - 0.5).clamp(0.0, f64::from(h - 1));
        for x in x0..x1 {
            let sx = ((f64::from(x) + 0.5 - to.0) * kx - 0.5).clamp(0.0, f64::from(w - 1));
            let (ax, ay, tx, ty) = (sx as u32, sy as u32, sx.fract(), sy.fract());
            let (bx, by) = ((ax + 1).min(w - 1), (ay + 1).min(h - 1));
            // Mix by opacity, so clear pixels do not darken the edge.
            let (mut sum, mut alpha) = ([0.0f64; 3], 0.0);
            for (px, py, part) in
                [(ax, ay, (1.0 - tx) * (1.0 - ty)), (bx, ay, tx * (1.0 - ty)), (ax, by, (1.0 - tx) * ty), (bx, by, tx * ty)]
            {
                let p = &rgba[(py as usize * w as usize + px as usize) * 4..][..4];
                let a = part * f64::from(p[3]) / 255.0;
                alpha += a;
                for k in 0..3 {
                    sum[k] += a * f64::from(p[k]);
                }
            }
            if alpha > 0.002 {
                c.blend(x as i32, y as i32, sum.map(|v| (v / alpha).round() as u8), alpha);
            }
        }
    }
}

/// Hide a part of a picture so that nothing in it can be read.
pub fn hide(c: &mut Pixels, (x, y, w, h): View, style: Style) {
    // Scaling smears text a little over the edge.
    let (x0, y0) = ((x - 2.0).floor().max(0.0) as usize, (y - 2.0).floor().max(0.0) as usize);
    let (x1, y1) = ((x + w + 2.0).ceil().min(f64::from(c.w)) as usize, (y + h + 2.0).ceil().min(f64::from(c.h)) as usize);
    if x + w <= 0.0 || y + h <= 0.0 || x1 <= x0 || y1 <= y0 {
        return;
    }
    let stride = c.w as usize * 4;
    if style == Style::Solid {
        for row in c.px.chunks_exact_mut(stride).take(y1).skip(y0) {
            for p in row[x0 * 4..x1 * 4].chunks_exact_mut(4) {
                p[..3].copy_from_slice(&[38, 38, 38]);
            }
        }
        return;
    }
    // One colour per cell; a cell is larger than the letters of normal text.
    let cell = ((f64::from(c.h) / 1080.0).clamp(0.6, 2.5) * 20.0).round() as usize;
    let (cols, rows) = ((x1 - x0).div_ceil(cell), (y1 - y0).div_ceil(cell));
    let mut sums = vec![[0u32; 4]; cols * rows];
    for py in y0..y1 {
        let line = &c.px[py * stride + x0 * 4..py * stride + x1 * 4];
        let sums = &mut sums[(py - y0) / cell * cols..];
        for (i, p) in line.chunks_exact(4).enumerate() {
            let s = &mut sums[i / cell];
            for k in 0..3 {
                s[k] += u32::from(p[k]);
            }
            s[3] += 1;
        }
    }
    let mean: Vec<[f32; 3]> = sums.iter().map(|s| [0, 1, 2].map(|k| s[k] as f32 / s[3].max(1) as f32)).collect();
    for py in y0..y1 {
        let line = &mut c.px[py * stride + x0 * 4..py * stride + x1 * 4];
        // Blur: a smooth change from the middle of one cell to the next.
        let fy = ((py - y0) as f32 + 0.5) / cell as f32 - 0.5;
        for (i, p) in line.chunks_exact_mut(4).enumerate() {
            let color = if style == Style::Pixelate {
                mean[(py - y0) / cell * cols + i / cell]
            } else {
                let fx = (i as f32 + 0.5) / cell as f32 - 0.5;
                let near = |f: f32, n: usize| {
                    let a = f.max(0.0).min((n - 1) as f32);
                    (a as usize, (a as usize + 1).min(n - 1), a.fract())
                };
                let ((ax, bx, tx), (ay, by, ty)) = (near(fx, cols), near(fy, rows));
                [0, 1, 2].map(|k| {
                    let top = mean[ay * cols + ax][k] * (1.0 - tx) + mean[ay * cols + bx][k] * tx;
                    let low = mean[by * cols + ax][k] * (1.0 - tx) + mean[by * cols + bx][k] * tx;
                    top * (1.0 - ty) + low * ty
                })
            };
            for k in 0..3 {
                p[k] = color[k] as u8;
            }
        }
    }
}

/// Dark pill with the keys, at the bottom centre.
fn key_label(canvas: &mut Pixels, font: &fontdue::Font, text: &str, unit: f64, alpha: f64) {
    let size = (34.0 * unit) as f32;
    // Characters the font does not have would show as empty boxes.
    let glyphs: Vec<_> = text
        .chars()
        .filter(|c| *c == ' ' || font.lookup_glyph_index(*c) != 0)
        .map(|c| font.rasterize(c, size))
        .collect();
    let width: f64 = glyphs.iter().map(|(m, _)| f64::from(m.advance_width)).sum();
    if width <= 0.0 {
        return;
    }
    let (pad, h) = (24.0 * unit, 62.0 * unit);
    let w = (width + pad * 2.0).max(h);
    let x = (f64::from(canvas.w) - w) / 2.0;
    let y = f64::from(canvas.h) - h - 46.0 * unit;
    canvas.pill((x, y, w, h), h / 2.0, [20, 22, 26], 0.86 * alpha);
    // Baseline so that capitals sit in the middle.
    let cap = f64::from(font.metrics('H', size).height as u32);
    let base = y + (h + cap) / 2.0;
    let mut pen = x + (w - width) / 2.0;
    for (m, cover) in glyphs {
        let left = (pen + f64::from(m.xmin)).round() as i32;
        let top = (base - f64::from(m.ymin) - m.height as f64).round() as i32;
        for (i, c) in cover.iter().enumerate() {
            let (gx, gy) = ((i % m.width) as i32, (i / m.width) as i32);
            canvas.blend(left + gx, top + gy, [255, 255, 255], alpha * f64::from(*c) / 255.0);
        }
        pen += f64::from(m.advance_width);
    }
}

/// Segoe UI Semibold on Windows; nothing is bundled.
fn system_font() -> Option<fontdue::Font> {
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let candidates = [
        format!("{windows}\\Fonts\\seguisb.ttf"),
        format!("{windows}\\Fonts\\segoeui.ttf"),
        format!("{windows}\\Fonts\\arialbd.ttf"),
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf".into(),
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf".into(),
    ];
    let font = candidates.iter().filter_map(|p| std::fs::read(p).ok()).find_map(|bytes| {
        fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok()
    });
    if font.is_none() {
        log::warn!("no font for key labels");
    }
    font
}

/// A short, soft mouse click as 48 kHz stereo.
pub fn click_sound() -> Vec<f32> {
    const RATE: f32 = 48_000.0;
    let mut noise = 0x2545_f491_u32;
    (0..(RATE * 0.022) as usize)
        .flat_map(|i| {
            let t = i as f32 / RATE;
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let hiss = (noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
            // The switch, then the button bottoming out 7 ms later.
            let tap = |start: f32, freq: f32, decay: f32| {
                let u = t - start;
                if u < 0.0 { 0.0 } else { (u * freq * std::f32::consts::TAU).sin() * (-u * decay).exp() }
            };
            let v = 0.34 * tap(0.0, 2900.0, 700.0) + 0.2 * tap(0.007, 1700.0, 420.0) + 0.12 * hiss * (-t * 1100.0).exp();
            [v, v]
        })
        .collect()
}

/// How long input has to be remembered.
pub fn memory() -> Duration {
    Duration::from_secs_f64(ZOOM_HOLD)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f64, f64) = (1920.0, 1080.0);

    fn look() -> Look {
        Look { mouse: true, keys: Keys::Shortcuts, zoom: Zoom::Clicks, level: 2.0, click_sound: true }
    }

    #[test]
    fn camera_zooms_in_follows_and_stays_inside() {
        let mut cam = Camera::new(SIZE);
        assert_eq!(cam.view(SIZE), None);
        for _ in 0..200 {
            cam.step(2.0, Some((1900.0, 1060.0)), SIZE, 1.0 / 30.0);
        }
        let (x, y, w, h) = cam.view(SIZE).unwrap();
        assert!((w - 960.0).abs() < 1.0 && (h - 540.0).abs() < 1.0);
        assert!(x + w <= 1920.001 && y + h <= 1080.001 && x > 900.0 && y > 500.0);
        // A small move in the middle of the view does not move it.
        let mid = (x + w / 2.0, y + h / 2.0);
        assert!(!cam.step(2.0, Some((mid.0 + 20.0, mid.1)), SIZE, 1.0 / 30.0));
        for _ in 0..200 {
            cam.step(1.0, None, SIZE, 1.0 / 30.0);
        }
        assert_eq!(cam.view(SIZE), None);
    }

    #[test]
    fn a_still_screen_needs_no_new_frames() {
        let mut fx = Effects::new(look());
        let t0 = Instant::now();
        let mut input = Snapshot { cursor: Some((10.0, 10.0)), ..Default::default() };
        fx.advance(&input, SIZE, t0);
        fx.advance(&input, SIZE, t0 + Duration::from_millis(33));
        assert!(!fx.advance(&input, SIZE, t0 + Duration::from_millis(66)));
        input.clicks.push(Click { x: 10.0, y: 10.0, at: t0 + Duration::from_millis(80) });
        assert!(fx.advance(&input, SIZE, t0 + Duration::from_millis(100)));
    }

    #[test]
    fn painting_stays_in_bounds_and_respects_channel_order() {
        let fx = Effects::new(look());
        let now = Instant::now();
        let input = Snapshot {
            cursor: Some((0.0, 0.0)),
            clicks: vec![Click { x: 63.0, y: 63.0, at: now }],
            key: Some(("Ctrl + Shift + S".into(), now)),
        };
        for bgra in [true, false] {
            let mut px = vec![255u8; 64 * 64 * 4];
            let view = (0.0, 0.0, 64.0, 64.0);
            fx.paint(&mut Pixels { px: &mut px, w: 64, h: 64, bgra }, &input, view, view, now);
            // Yellow highlight over white: blue goes down, red does not.
            let (red, blue) = if bgra { (px[2], px[0]) } else { (px[0], px[2]) };
            assert!(red >= 254 && blue < 200, "{red} {blue}");
        }
    }

    #[test]
    fn pictures_lie_where_they_belong() {
        // A 2×2 picture, its right half clear, drawn four times as large.
        let pic = [[200, 10, 20, 255], [0, 0, 0, 0], [200, 10, 20, 255], [0, 0, 0, 0]].concat();
        let mut px = vec![50u8; 20 * 20 * 4];
        lay_over(&mut Pixels { px: &mut px, w: 20, h: 20, bgra: true }, &pic, 2, 2, (4.0, 4.0, 8.0, 8.0));
        let at = |x: usize, y: usize| [px[(y * 20 + x) * 4 + 2], px[(y * 20 + x) * 4 + 1], px[(y * 20 + x) * 4]];
        assert_eq!((at(4, 6), at(11, 6), at(3, 6)), ([200, 10, 20], [50, 50, 50], [50, 50, 50]));
        // Partly and completely outside.
        for to in [(-5.0, -5.0, 8.0, 8.0), (18.0, 18.0, 9.0, 9.0), (90.0, 0.0, 5.0, 5.0)] {
            lay_over(&mut Pixels { px: &mut px, w: 20, h: 20, bgra: false }, &pic, 2, 2, to);
        }
    }

    #[test]
    fn hidden_text_cannot_be_read() {
        // Thin black lines on white, like text.
        let (w, h) = (400u32, 200u32);
        let page: Vec<u8> = (0..w * h).flat_map(|i| if i % w % 6 < 2 { [0, 0, 0, 255] } else { [255; 4] }).collect();
        for style in [Style::Pixelate, Style::Blur, Style::Solid] {
            let mut px = page.clone();
            hide(&mut Pixels { px: &mut px, w, h, bgra: true }, (100.0, 50.0, 200.0, 80.0), style);
            let at = |x: u32, y: u32| i32::from(px[((y * w + x) * 4) as usize]);
            let strongest = (55..125).flat_map(|y| (105..290).map(move |x| (x, y))).map(|(x, y)| (at(x, y) - at(x + 1, y)).abs()).max();
            assert!(strongest.unwrap() < 30, "{style:?} {strongest:?}");
            // Everything else is untouched.
            assert_eq!(px[..(40 * w * 4) as usize], page[..(40 * w * 4) as usize]);
            assert_eq!(at(20, 90), i32::from(page[((90 * w + 20) * 4) as usize]));
        }
    }

    #[test]
    fn hiding_works_at_and_over_the_edge() {
        for style in [Style::Pixelate, Style::Blur, Style::Solid] {
            for part in [(-50.0, -20.0, 80.0, 40.0), (60.0, 30.0, 500.0, 500.0), (200.0, 0.0, 10.0, 10.0), (-90.0, 0.0, 10.0, 10.0), (5.0, 5.0, 1.0, 1.0)] {
                let mut px = vec![200u8; 64 * 48 * 4];
                hide(&mut Pixels { px: &mut px, w: 64, h: 48, bgra: false }, part, style);
            }
        }
    }

    #[test]
    fn click_sound_is_short_and_quiet() {
        let s = click_sound();
        assert_eq!(s.len() % 2, 0);
        assert!(s.len() < 48_000 / 10 && s.iter().all(|v| v.abs() < 0.8));
        assert!(s.iter().any(|v| v.abs() > 0.1));
        assert!(s[s.len() - 2].abs() < 0.02, "ends without a crack");
    }

    /// Writes a picture to look at: `cargo test effects_preview -- --ignored`.
    #[test]
    #[ignore = "only to look at"]
    fn effects_preview() {
        let fx = Effects::new(look());
        let now = Instant::now() + Duration::from_secs(1);
        let (w, h) = (1280u32, 720u32);
        let mut px: Vec<u8> = (0..w * h).flat_map(|i| if (i / w / 24 + i % w / 24) % 2 == 0 { [246, 247, 249, 255] } else { [226, 230, 236, 255] }).collect();
        let input = Snapshot {
            cursor: Some((420.0, 260.0)),
            clicks: vec![Click { x: 420.0, y: 260.0, at: now - Duration::from_millis(130) }],
            key: Some(("Ctrl + Shift + S".into(), now)),
        };
        let view = (0.0, 0.0, f64::from(w), f64::from(h));
        fx.paint(&mut Pixels { px: &mut px, w, h, bgra: false }, &input, view, view, now);
        image::save_buffer("/tmp/effects.png", &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
    }
}
