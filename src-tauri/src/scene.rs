//! Several windows and screens in one video: where each of them goes in the picture.
//! Only the maths, so it is tested on any OS; `video_rec.rs` draws it.

#![cfg_attr(not(windows), allow(dead_code))]

use serde::Deserialize;

pub const MAX_SOURCES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase", tag = "kind", content = "id")]
pub enum Source {
    /// Index in the list of screens.
    Monitor(usize),
    Window(isize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Next to each other.
    #[default]
    Side,
    Grid,
    /// The first one fills the picture, the others lie on it in small.
    Small,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scene {
    pub sources: Vec<Source>,
    pub layout: Layout,
}

/// x, y, width, height in the picture.
pub type Slot = (u32, u32, u32, u32);

/// Size of the video: 16:9 at the chosen height.
pub fn size(resolution: &str) -> (u32, u32) {
    let h: u32 = resolution.parse().unwrap_or(1440); // "source" has no single size here
    ((h * 16 / 9 + 1) & !1, h & !1)
}

/// The place for each of `n` sources.
pub fn slots(layout: Layout, n: usize, (w, h): (u32, u32)) -> Vec<Slot> {
    if n <= 1 {
        return vec![(0, 0, w, h); n];
    }
    let gap = (h / 72).max(4);
    let split = |total: u32, parts: u32| (total - gap * (parts + 1)) / parts;
    match layout {
        Layout::Side => {
            let each = split(w, n as u32);
            (0..n as u32).map(|i| (gap + i * (each + gap), gap, each, h - 2 * gap)).collect()
        }
        Layout::Grid => {
            let cols = if n <= 4 { 2 } else { 3 };
            let rows = (n as u32).div_ceil(cols);
            let (sw, sh) = (split(w, cols), split(h, rows));
            (0..n as u32)
                .map(|i| {
                    let (row, col) = (i / cols, i % cols);
                    // A row that is not full sits in the middle.
                    let in_row = (n as u32 - row * cols).min(cols);
                    let left = (w - in_row * sw - (in_row - 1) * gap) / 2;
                    (left + col * (sw + gap), gap + row * (sh + gap), sw, sh)
                })
                .collect()
        }
        Layout::Small => {
            let (sw, sh) = (w * 27 / 100, h * 27 / 100);
            let edge = gap * 2;
            std::iter::once((0, 0, w, h))
                .chain((0..n as u32 - 1).map(|i| (w - sw - edge, edge + i * (sh + gap), sw, sh)))
                .collect()
        }
    }
}

/// The largest place inside `slot` that keeps the shape of a `w`×`h` picture.
pub fn fit((w, h): (u32, u32), (x, y, sw, sh): Slot) -> Slot {
    if w == 0 || h == 0 {
        return (x, y, 0, 0);
    }
    let k = (f64::from(sw) / f64::from(w)).min(f64::from(sh) / f64::from(h));
    let (fw, fh) = (((f64::from(w) * k).round() as u32).clamp(1, sw), ((f64::from(h) * k).round() as u32).clamp(1, sh));
    (x + (sw - fw) / 2, y + (sh - fh) / 2, fw, fh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(a: Slot, b: Slot) -> bool {
        a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1
    }

    #[test]
    fn nothing_overlaps_or_leaves_the_picture() {
        for resolution in ["source", "2160", "1440", "1080", "720", "480"] {
            let (w, h) = size(resolution);
            assert_eq!((w % 2, h % 2), (0, 0), "{resolution}");
            for layout in [Layout::Side, Layout::Grid, Layout::Small] {
                for n in 1..=MAX_SOURCES {
                    let all = slots(layout, n, (w, h));
                    assert_eq!(all.len(), n);
                    for (i, s) in all.iter().enumerate() {
                        assert!(s.2 > 0 && s.3 > 0 && s.0 + s.2 <= w && s.1 + s.3 <= h, "{layout:?} {n} {s:?}");
                        // (In "small" the first one is the background.)
                        let from = usize::from(layout == Layout::Small);
                        assert!(all.iter().enumerate().skip(from).all(|(j, o)| i == j || i < from || apart(*s, *o)));
                    }
                }
            }
        }
    }

    #[test]
    fn three_in_a_grid_centres_the_last() {
        let s = slots(Layout::Grid, 3, (1920, 1080));
        assert!((s[2].0 + s[2].2 / 2).abs_diff(960) <= 1);
    }

    #[test]
    fn shapes_are_kept() {
        assert_eq!(fit((1000, 500), (10, 10, 400, 400)), (10, 110, 400, 200));
        assert_eq!(fit((500, 1000), (0, 0, 400, 400)), (100, 0, 200, 400));
        assert_eq!(fit((0, 0), (5, 5, 9, 9)), (5, 5, 0, 0));
    }

    #[test]
    fn reads_what_the_picker_sends() {
        let s: Vec<Source> = serde_json::from_str(r#"[{"kind":"monitor","id":1},{"kind":"window","id":66052}]"#).unwrap();
        assert_eq!(s, [Source::Monitor(1), Source::Window(66052)]);
        assert_eq!(serde_json::from_str::<Layout>("\"small\"").unwrap(), Layout::Small);
    }
}
