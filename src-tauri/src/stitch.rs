//! Joins successive screenshots of a scrolling area into one tall image.
//!
//! Each new frame is compared with the previous one row by row (hashes).
//! Rows that did not move at the top (sticky header) or bottom (footer) are
//! excluded; inside the moving band we look for the vertical shift `dy` that
//! makes the two frames line up, then append the `dy` newly revealed rows.

#![cfg_attr(not(feature = "scrolling-capture"), allow(dead_code))]

/// Columns ignored on the right edge — the scrollbar thumb moves every step.
const SCROLLBAR_MARGIN: usize = 24;
/// Minimum share of informative rows that must match for a shift to count.
const MATCH_RATIO: f64 = 0.97;

#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// `dy` new rows were appended.
    Appended(usize),
    /// Nothing moved — usually the end of the page.
    NoChange,
    /// The frames do not overlap (scrolled too far, or content changed).
    NoOverlap,
}

pub struct Stitcher {
    width: usize,
    height: usize,
    out: Vec<u8>,
    prev: Vec<u8>,
}

struct RowInfo {
    hash: u64,
    /// false for single-colour rows (blank space matches anywhere, so it proves nothing).
    informative: bool,
}

fn analyze(frame: &[u8], width: usize, height: usize) -> Vec<RowInfo> {
    let x_end = width.saturating_sub(SCROLLBAR_MARGIN.min(width / 10)).max(1);
    (0..height)
        .map(|y| {
            let row = &frame[y * width * 4..y * width * 4 + x_end * 4];
            // FNV-1a over RGB (alpha is always opaque for screen captures).
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for px in row.chunks_exact(4) {
                for &b in &px[..3] {
                    hash ^= u64::from(b);
                    hash = hash.wrapping_mul(0x0100_0000_01b3);
                }
            }
            let first = &row[..3];
            let informative = row.chunks_exact(4).any(|px| &px[..3] != first);
            RowInfo { hash, informative }
        })
        .collect()
}

impl Stitcher {
    pub fn new(first: Vec<u8>, width: u32, height: u32) -> Self {
        Self {
            width: width as usize,
            height: height as usize,
            out: first.clone(),
            prev: first,
        }
    }

    pub fn height(&self) -> usize {
        self.out.len() / (self.width * 4)
    }

    fn row_bytes(&self) -> usize {
        self.width * 4
    }

    pub fn push(&mut self, cur: Vec<u8>) -> Step {
        let (w, h) = (self.width, self.height);
        debug_assert_eq!(cur.len(), w * h * 4);
        let a = analyze(&self.prev, w, h);
        let b = analyze(&cur, w, h);

        let top = a.iter().zip(&b).take_while(|(p, c)| p.hash == c.hash).count();
        if top == h {
            return Step::NoChange;
        }
        let bottom = a.iter().rev().zip(b.iter().rev()).take_while(|(p, c)| p.hash == c.hash).count();
        let band = h.saturating_sub(top + bottom);
        let min_overlap = (band / 10).max(8);

        // Find the shift whose overlap matches best (ties -> smallest shift).
        let mut best: Option<(usize, f64)> = None;
        for dy in 1..band {
            let overlap = band - dy;
            if overlap < min_overlap {
                break;
            }
            let (mut informative, mut matched) = (0usize, 0usize);
            for i in 0..overlap {
                let p = &a[top + dy + i];
                if p.informative {
                    informative += 1;
                    if p.hash == b[top + i].hash {
                        matched += 1;
                    }
                }
            }
            if informative < 3 {
                continue;
            }
            let ratio = matched as f64 / informative as f64;
            if ratio >= MATCH_RATIO && best.map_or(true, |(_, r)| ratio > r) {
                best = Some((dy, ratio));
                if ratio >= 1.0 {
                    break;
                }
            }
        }
        let Some((dy, _)) = best else {
            return Step::NoOverlap;
        };

        // `out` ends with the previous frame (footer included). Drop that footer,
        // then append the newly revealed rows plus the (identical) footer.
        let rb = self.row_bytes();
        self.out.truncate(self.out.len() - bottom * rb);
        let start = (h - bottom - dy) * rb;
        self.out.extend_from_slice(&cur[start..]);
        self.prev = cur;
        Step::Appended(dy)
    }

    pub fn finish(self) -> (Vec<u8>, u32, u32) {
        let h = self.out.len() / (self.width * 4);
        (self.out, self.width as u32, h as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tall "page": header + text-like rows + blank gaps + footer.
    fn page(width: usize, height: usize) -> Vec<u8> {
        let mut v = vec![255u8; width * height * 4];
        let mut seed: u32 = 12345;
        for y in 0..height {
            if y % 17 < 4 {
                continue; // blank line gap
            }
            for x in 0..width {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let on = (seed >> 16) % 5 == 0;
                let i = (y * width + x) * 4;
                if on {
                    v[i] = (y % 251) as u8;
                    v[i + 1] = (x % 199) as u8;
                    v[i + 2] = 40;
                }
            }
        }
        v
    }

    const HEADER: usize = 30;
    const FOOTER: usize = 20;

    /// What the screen shows when the page is scrolled by `offset` rows:
    /// fixed header/footer, scrolling content, and a moving scrollbar thumb.
    fn view(content: &[u8], width: usize, vh: usize, offset: usize) -> Vec<u8> {
        let mut v = vec![0u8; width * vh * 4];
        for y in 0..vh {
            for x in 0..width {
                let i = (y * width + x) * 4;
                let px: [u8; 4] = if y < HEADER {
                    [20, 80, 200, 255]
                } else if y >= vh - FOOTER {
                    [60, 60, 60, 255]
                } else if x >= width - 12 {
                    // scrollbar: thumb position depends on offset
                    if (y + offset / 4) % 50 < 10 { [120, 120, 120, 255] } else { [230, 230, 230, 255] }
                } else {
                    let cy = offset + y - HEADER;
                    let j = (cy * width + x) * 4;
                    [content[j], content[j + 1], content[j + 2], 255]
                };
                v[i..i + 4].copy_from_slice(&px);
            }
        }
        // text in the header that never changes
        for x in 5..40 {
            let i = (10 * width + x) * 4;
            v[i] = 255;
        }
        v
    }

    #[test]
    fn stitches_back_the_full_page() {
        let (w, vh, total) = (200usize, 300usize, 1500usize);
        let content = page(w, total);
        let visible = vh - HEADER - FOOTER;
        let step = 90;

        let mut st = Stitcher::new(view(&content, w, vh, 0), w as u32, vh as u32);
        let mut offset = 0;
        loop {
            let next = (offset + step).min(total - visible);
            let r = st.push(view(&content, w, vh, next));
            if next == offset {
                assert_eq!(r, Step::NoChange);
                break;
            }
            assert_eq!(r, Step::Appended(next - offset), "offset {offset} -> {next}");
            offset = next;
        }
        let (img, iw, ih) = st.finish();
        assert_eq!(iw as usize, w);
        assert_eq!(ih as usize, HEADER + total + FOOTER);
        // Content area (excluding scrollbar column) must equal the original page.
        for y in 0..total {
            for x in 0..w - 12 {
                let a = ((HEADER + y) * w + x) * 4;
                let b = (y * w + x) * 4;
                assert_eq!(&img[a..a + 3], &content[b..b + 3], "pixel ({x},{y})");
            }
        }
    }

    #[test]
    fn reports_no_overlap_when_scrolled_too_far() {
        let (w, vh, total) = (200usize, 300usize, 2000usize);
        let content = page(w, total);
        let mut st = Stitcher::new(view(&content, w, vh, 0), w as u32, vh as u32);
        assert_eq!(st.push(view(&content, w, vh, 600)), Step::NoOverlap);
    }
}
