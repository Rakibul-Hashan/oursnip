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
/// Keep in sync with `estimateMbPerHour` in src/shared/video.ts.
fn base_kbps(quality: &str) -> f64 {
    match quality {
        "tiny" => 200.0,
        "small" => 700.0,
        "high" => 5000.0,
        _ => 2000.0, // balanced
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

pub fn plan(settings: &Settings, src_w: u32, src_h: u32, with_audio: bool) -> Plan {
    let (width, height) = output_size(src_w, src_h, &settings.video_resolution);
    let fps = u32::from(settings.video_fps.clamp(5, 60));
    let hevc = settings.video_codec == "hevc";
    let pixels = f64::from(width) * f64::from(height) / (1920.0 * 1080.0);
    let mut kbps = base_kbps(&settings.video_quality) * pixels.powf(0.75) * (f64::from(fps) / 30.0).sqrt();
    if hevc {
        kbps *= 0.65;
    }
    let video_bps = (kbps.max(40.0) * 1000.0) as u32;
    // The Windows AAC encoder only accepts 96, 128, 160 or 192 kbit/s.
    let audio_bps = match (with_audio, settings.video_quality.as_str()) {
        (false, _) => 0,
        (true, "tiny" | "small") => 96_000,
        _ => 128_000,
    };
    Plan { width, height, fps, video_bps, audio_bps, hevc }
}

/// Fit (sw, sh) inside (ow, oh) keeping the aspect ratio: (w, h, x, y).
pub fn fit(sw: u32, sh: u32, ow: u32, oh: u32) -> (u32, u32, u32, u32) {
    let scale = (f64::from(ow) / f64::from(sw)).min(f64::from(oh) / f64::from(sh));
    let w = ((f64::from(sw) * scale).round() as u32).clamp(1, ow);
    let h = ((f64::from(sh) * scale).round() as u32).clamp(1, oh);
    (w, h, (ow - w) / 2, (oh - h) / 2)
}

/// Copy `rows` (top-down, `w` px wide) into the bottom-up canvas at (x, y).
#[allow(clippy::too_many_arguments)]
pub fn blit_flipped(canvas: &mut [u8], cw: u32, ch: u32, rows: &[u8], w: u32, h: u32, x: u32, y: u32) {
    let (cw, w) = (cw as usize, w as usize);
    for r in 0..h as usize {
        let dst_row = ch as usize - 1 - (y as usize + r);
        let dst = (dst_row * cw + x as usize) * 4;
        let src = r * w * 4;
        canvas[dst..dst + w * 4].copy_from_slice(&rows[src..src + w * 4]);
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
    fn letterbox_fits_inside() {
        assert_eq!(fit(1000, 500, 1280, 720), (1280, 640, 0, 40));
        assert_eq!(fit(500, 1000, 1280, 720), (360, 720, 460, 0));
    }

    #[test]
    fn flips_rows() {
        let mut canvas = vec![0u8; 2 * 2 * 4];
        let rows = [1u8, 1, 1, 1, 2, 2, 2, 2]; // 1 px wide, 2 rows
        blit_flipped(&mut canvas, 2, 2, &rows, 1, 2, 1, 0);
        assert_eq!(canvas[4], 2, "row 0 of the canvas is the bottom row");
        assert_eq!(canvas[12], 1);
    }

    #[test]
    fn presets_scale_with_size_and_codec() {
        let mut s = Settings::default();
        s.video_resolution = "1080".into();
        let balanced = plan(&s, 1920, 1080, true);
        assert_eq!((balanced.width, balanced.height, balanced.fps), (1920, 1080, 30));
        assert_eq!(balanced.video_bps, 2_000_000);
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
