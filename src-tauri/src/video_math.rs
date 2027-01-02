//! Platform-independent parts of video recording: output size, bit rates,
//! canvas layout and audio conversion (unit-tested on any OS).

#![cfg_attr(not(windows), allow(dead_code))]

use crate::settings::Settings;

pub const AUDIO_RATE: u32 = 48_000;

/// Output size, frame rate and bit rates derived from the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Constant quality for the encoder: 16 (best) … 51.
    pub qp: u32,
    /// For encoders without constant quality, and for the size estimate.
    pub video_bps: u32,
    pub audio_bps: u32,
    pub hevc: bool,
}

/// Target height for a resolution setting ("source" keeps the original size).
fn target_height(resolution: &str) -> Option<u32> {
    match resolution {
        "2160" => Some(2160),
        "1440" => Some(1440),
        "1080" => Some(1080),
        "720" => Some(720),
        "480" => Some(480),
        _ => None,
    }
}

/// Video bit rate in kbit/s for H.264 at 1080p30, per quality preset.
/// Keep in sync with `totalKbps` in src/shared/video.ts.
fn base_kbps(quality: &str) -> f64 {
    match quality {
        "tiny" => 200.0,
        "small" => 900.0,
        "high" => 12_000.0,
        "original" => 24_000.0,
        _ => 4000.0, // balanced
    }
}

/// Encoders need even sizes; very wide sources are limited to 4096 px across.
pub fn output_size(src_w: u32, src_h: u32, resolution: &str) -> (u32, u32) {
    let (src_w, src_h) = (src_w.max(2), src_h.max(2));
    let mut h = match target_height(resolution) {
        Some(t) if t < src_h => t,
        _ => src_h, // never upscale
    } as f64;
    let mut w = h * src_w as f64 / src_h as f64;
    if w > 4096.0 {
        h *= 4096.0 / w;
        w = 4096.0;
    }
    let even = |v: f64| ((v.round() as u32) & !1).max(16);
    (even(w), even(h))
}

/// Lower = sharper. 17 cannot be told from the screen, 36 is clearly soft.
fn qp_of(quality: &str) -> u32 {
    match quality {
        "tiny" => 35,
        "small" => 30,
        "high" => 20,
        "original" => 16,
        _ => 25, // balanced
    }
}

/// "Original" quality always keeps every pixel, whatever the resolution setting.
pub fn resolution_of(settings: &Settings) -> &str {
    if settings.video_quality == "original" { "source" } else { &settings.video_resolution }
}

pub fn plan(settings: &Settings, src_w: u32, src_h: u32, with_audio: bool) -> Plan {
    let (width, height) = output_size(src_w, src_h, resolution_of(settings));
    let fps = u32::from(settings.video_fps.clamp(5, 60));
    let hevc = settings.video_codec == "hevc";
    let pixels = f64::from(width) * f64::from(height) / (1920.0 * 1080.0);
    let mut kbps = base_kbps(&settings.video_quality) * pixels.powf(0.75) * (f64::from(fps) / 30.0).sqrt();
    if hevc {
        kbps *= 0.65;
    }
    let video_bps = (kbps.clamp(40.0, 120_000.0) * 1000.0) as u32;
    // The Windows AAC encoder only accepts 96, 128, 160 or 192 kbit/s.
    let audio_bps = match (with_audio, settings.video_quality.as_str()) {
        (false, _) => 0,
        (true, "tiny" | "small") => 96_000,
        (true, "high" | "original") => 192_000,
        _ => 128_000,
    };
    Plan { width, height, fps, qp: qp_of(&settings.video_quality), video_bps, audio_bps, hevc }
}

/// Where a source picture goes on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layout {
    pub w: u32,
    pub h: u32,
    pub x: u32,
    pub y: u32,
    /// false = copy pixels 1:1 (perfectly sharp), true = shrink to w×h first.
    pub scaled: bool,
}

/// Place (sw, sh) on an (ow, oh) canvas. Pixels are copied 1:1 whenever they
/// fit: resampling, even by a single pixel, visibly softens text. An odd last
/// row/column (encoders need even sizes) is cut off instead of squeezed in.
pub fn layout(sw: u32, sh: u32, ow: u32, oh: u32) -> Layout {
    if sw <= ow + 1 && sh <= oh + 1 {
        let (w, h) = (sw.min(ow), sh.min(oh));
        return Layout { w, h, x: (ow - w) / 2, y: (oh - h) / 2, scaled: false };
    }
    let scale = (f64::from(ow) / f64::from(sw)).min(f64::from(oh) / f64::from(sh));
    let w = ((f64::from(sw) * scale).round() as u32).clamp(1, ow);
    let h = ((f64::from(sh) * scale).round() as u32).clamp(1, oh);
    Layout { w, h, x: (ow - w) / 2, y: (oh - h) / 2, scaled: true }
}

/// An area given in pixels of a screen of size `from`, in a picture of it that is
/// `to` in size. Normally both are the same.
pub fn fit_area((x, y, w, h): (u32, u32, u32, u32), from: (u32, u32), to: (u32, u32)) -> (u32, u32, u32, u32) {
    if from == to || from.0 == 0 || from.1 == 0 {
        return (x, y, w, h);
    }
    let scale = |v: u32, a: u32, b: u32| (f64::from(v) * f64::from(b) / f64::from(a)).round() as u32;
    (scale(x, from.0, to.0), scale(y, from.1, to.1), scale(w, from.0, to.0).max(1), scale(h, from.1, to.1).max(1))
}

/// Copy `l.w`×`l.h` pixels of `src` (`stride` px per row, starting at `from`)
/// to their place on the canvas. Both are top-down.
pub fn blit(canvas: &mut [u8], cw: u32, src: &[u8], stride: u32, from: (u32, u32), l: Layout) {
    let (cw, w, stride) = (cw as usize, l.w as usize, stride as usize);
    for r in 0..l.h as usize {
        let dst = ((l.y as usize + r) * cw + l.x as usize) * 4;
        let at = ((from.1 as usize + r) * stride + from.0 as usize) * 4;
        canvas[dst..dst + w * 4].copy_from_slice(&src[at..at + w * 4]);
    }
}

/// Bottom-up copy, the layout the fallback encoder expects.
pub fn flip_rows(px: &[u8], w: u32, out: &mut Vec<u8>) {
    out.clear();
    out.reserve(px.len());
    for row in px.chunks_exact(w as usize * 4).rev() {
        out.extend_from_slice(row);
    }
}

/// Converts any device format to 48 kHz stereo with linear interpolation.
pub struct Converter {
    channels: usize,
    step: f64, // input frames per output frame
    pos: f64,
    prev: [f32; 2],
    out: Vec<f32>,
}

impl Converter {
    pub fn new(channels: u16, rate: u32) -> Self {
        Self {
            channels: usize::from(channels.max(1)),
            step: f64::from(rate.max(1)) / f64::from(AUDIO_RATE),
            pos: 0.0,
            prev: [0.0; 2],
            out: Vec::new(),
        }
    }

    fn frame(&self, data: &[f32], i: usize) -> [f32; 2] {
        let f = &data[i * self.channels..(i + 1) * self.channels];
        if self.channels == 1 { [f[0], f[0]] } else { [f[0], f[1]] }
    }

    /// `data` is interleaved input; returns interleaved stereo output.
    pub fn process(&mut self, data: &[f32]) -> &[f32] {
        self.out.clear();
        let frames = data.len() / self.channels;
        // Positions are relative to `prev` (index -1) followed by this block.
        while self.pos < frames as f64 {
            let i = self.pos.floor() as isize - 1;
            let t = (self.pos - self.pos.floor()) as f32;
            let a = if i < 0 { self.prev } else { self.frame(data, i as usize) };
            let b = self.frame(data, (i + 1) as usize);
            self.out.push(a[0] + (b[0] - a[0]) * t);
            self.out.push(a[1] + (b[1] - a[1]) * t);
            self.pos += self.step;
        }
        if frames > 0 {
            self.prev = self.frame(data, frames - 1);
            self.pos -= frames as f64;
        }
        &self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_even_and_never_upscaled() {
        assert_eq!(output_size(1920, 1080, "720"), (1280, 720));
        assert_eq!(output_size(1280, 720, "1080"), (1280, 720));
        assert_eq!(output_size(801, 601, "source"), (800, 600));
        assert_eq!(output_size(5120, 1440, "source"), (4096, 1152));
    }

    #[test]
    fn matching_or_smaller_sources_are_never_resampled() {
        // Odd area: one column/row is cut, not squeezed.
        assert_eq!(layout(801, 601, 800, 600), Layout { w: 800, h: 600, x: 0, y: 0, scaled: false });
        // A window that got smaller while recording is centred at 1:1.
        assert_eq!(layout(640, 360, 1280, 720), Layout { w: 640, h: 360, x: 320, y: 180, scaled: false });
        assert_eq!(layout(2000, 1000, 1280, 720), Layout { w: 1280, h: 640, x: 0, y: 40, scaled: true });
    }

    #[test]
    fn area_fits_a_picture_of_another_size() {
        let area = (960, 540, 1920, 1080);
        assert_eq!(fit_area(area, (3840, 2160), (3840, 2160)), area);
        assert_eq!(fit_area(area, (3840, 2160), (1920, 1080)), (480, 270, 960, 540));
    }

    #[test]
    fn copies_a_moved_area_and_skips_the_cut_column() {
        // 4×2 screen; keep the 2×2 part that starts at x=1.
        let screen: Vec<u8> = [9u8, 1, 2, 9, 9, 3, 4, 9].iter().flat_map(|v| [*v; 4]).collect();
        let mut canvas = vec![0u8; 2 * 2 * 4];
        blit(&mut canvas, 2, &screen, 4, (1, 0), layout(3, 2, 2, 2));
        let got: Vec<u8> = canvas.chunks_exact(4).map(|p| p[0]).collect();
        assert_eq!(got, [1, 2, 3, 4]);
        let mut flipped = Vec::new();
        flip_rows(&canvas, 2, &mut flipped);
        assert_eq!(flipped[0], 3);
    }

    #[test]
    fn original_ignores_the_resolution_setting() {
        let s = Settings { video_quality: "original".into(), video_resolution: "480".into(), ..Default::default() };
        let p = plan(&s, 2560, 1440, true);
        assert_eq!((p.width, p.height), (2560, 1440));
        assert!(p.video_bps > 30_000_000);
    }

    #[test]
    fn presets_scale_with_size_and_codec() {
        let mut s = Settings::default();
        s.video_resolution = "1080".into();
        let balanced = plan(&s, 1920, 1080, true);
        assert_eq!((balanced.width, balanced.height, balanced.fps), (1920, 1080, 30));
        assert_eq!(balanced.video_bps, 4_000_000);
        assert_eq!(balanced.audio_bps, 128_000);
        s.video_codec = "hevc".into();
        assert!(plan(&s, 1920, 1080, true).video_bps < balanced.video_bps);
        s.video_quality = "tiny".into();
        s.video_resolution = "720".into();
        s.video_fps = 15;
        let tiny = plan(&s, 1920, 1080, false);
        assert_eq!(tiny.audio_bps, 0);
        // Under 100 kbit/s ≈ 45 MB per hour.
        assert!(tiny.video_bps < 100_000, "{}", tiny.video_bps);
    }

    #[test]
    fn converter_resamples_to_48k_stereo() {
        let mut c = Converter::new(1, 24_000);
        let out = c.process(&[0.5; 240]).len();
        assert_eq!(out, 480 * 2);
    }
}
