//! Joins successive screenshots of a scrolling area into one tall image.
//!
//! Each new frame is compared with the previous one row by row. Rows that did
//! not move at the top (sticky header / column headers) or bottom (footer,
//! status bar) are excluded; inside the moving band we look for the vertical
//! shift `dy` that best lines the two frames up, then append the `dy` newly
//! revealed rows.
//!
//! Robustness for real apps (File Explorer, Settings, browsers, editors):
//! - rows are compared on a down-sampled signature with a small tolerance;
//! - only the columns that actually scroll are compared, so a fixed side panel
//!   (Explorer's navigation pane, a chat sidebar) does not break matching, and
//!   the final image is cropped to that scrolling part;
//! - rows near the mouse pointer are ignored (hover highlights change them);
//! - a share of rows may mismatch (blinking caret, animations);
//! - a moving scrollbar on the right is ignored;
//! - blank rows prove nothing, so they are not counted as evidence.

#![cfg_attr(not(feature = "scrolling-capture"), allow(dead_code))]

/// Width of one signature cell in pixels.
const CELL: usize = 4;
/// Mean absolute luminance difference per cell still considered "the same row".
const ROW_TOLERANCE: u32 = 3;
/// Minimum share of informative rows that must match for a shift to be accepted.
const MATCH_RATIO: f64 = 0.90;

#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// `dy` new rows were appended.
    Appended(usize),
    /// Nothing moved — usually the end of the list/page.
    NoChange,
    /// The frames do not overlap (scrolled too far, or the content changed).
    NoOverlap,
}

/// One frame row reduced to the average luminance of each `CELL`-wide block.
type Row = Vec<u8>;

/// Half-open range of cell columns.
type Span = (usize, usize);

pub struct Stitcher {
    width: usize,
    height: usize,
    out: Vec<u8>,
    prev_rows: Vec<Row>,
    last_dy: Option<usize>,
    /// Columns that scroll; found from the first frames that differ.
    span: Option<Span>,
}

fn luminance(px: &[u8]) -> u32 {
    (u32::from(px[0]) * 54 + u32::from(px[1]) * 183 + u32::from(px[2]) * 19) >> 8
}

/// Ignore a strip on the right where scrollbars live (their thumb moves).
fn usable_width(width: usize) -> usize {
    let margin = (width * 6 / 100).clamp(16, 64);
    width.saturating_sub(margin).max(CELL.min(width))
}

fn analyze(frame: &[u8], width: usize, height: usize) -> Vec<Row> {
    let uw = usable_width(width);
    (0..height)
        .map(|y| {
            frame[y * width * 4..(y * width + uw) * 4]
                .chunks(CELL * 4)
                .map(|cell| {
                    let n = (cell.len() / 4).max(1) as u32;
                    (cell.chunks_exact(4).map(luminance).sum::<u32>() / n) as u8
                })
                .collect()
        })
        .collect()
}

fn same(a: &Row, b: &Row, (c0, c1): Span) -> bool {
    let (a, b) = (&a[c0..c1], &b[c0..c1]);
    if a == b {
        return true;
    }
    let diff: u32 = a.iter().zip(b).map(|(x, y)| u32::from(x.abs_diff(*y))).sum();
    diff <= ROW_TOLERANCE * (c1 - c0) as u32
}

/// Blank rows (one colour) match anywhere, so they prove nothing.
fn informative(row: &Row, (c0, c1): Span) -> bool {
    let cells = &row[c0..c1];
    let lo = cells.iter().min().copied().unwrap_or(0);
    let hi = cells.iter().max().copied().unwrap_or(0);
    hi - lo > 16
}

/// Columns that changed between two frames = the part of the window that scrolls.
fn moving_span(a: &[Row], b: &[Row]) -> Option<Span> {
    let cols = a.first()?.len();
    let moving: Vec<bool> = (0..cols)
        .map(|c| a.iter().zip(b).any(|(ra, rb)| ra[c].abs_diff(rb[c]) > 8))
        .collect();
    let first = moving.iter().position(|&m| m)?;
    let last = moving.iter().rposition(|&m| m)?;
    // One cell of slack on each side for anti-aliased edges.
    let span = (first.saturating_sub(1), (last + 2).min(cols));
    // Too narrow to be a real content area (a blinking caret, a spinner):
    // fall back to the full width.
    if span.1 - span.0 < (cols / 5).max(4) {
        return Some((0, cols));
    }
    Some(span)
}

impl Stitcher {
    pub fn new(first: Vec<u8>, width: u32, height: u32) -> Self {
        let (w, h) = (width as usize, height as usize);
        Self {
            width: w,
            height: h,
            prev_rows: analyze(&first, w, h),
            out: first,
            last_dy: None,
            span: None,
        }
    }

    pub fn height(&self) -> usize {
        self.out.len() / (self.width * 4)
    }

    /// `ignore`: rows (frame coordinates) to leave out of matching, e.g. the
    /// rows around the mouse pointer.
    pub fn push(&mut self, cur: Vec<u8>, ignore: std::ops::Range<usize>) -> Step {
        let (w, h) = (self.width, self.height);
        debug_assert_eq!(cur.len(), w * h * 4);
        let a = &self.prev_rows;
        let b = analyze(&cur, w, h);
        let skip = |y: usize| ignore.contains(&y);

        // Lock onto the scrolling columns the first time something moves.
        let span = match self.span {
            Some(span) => span,
            None => match moving_span(a, &b) {
                Some(span) => span,
                None => return Step::NoChange,
            },
        };

        let top = (0..h).take_while(|&y| skip(y) || same(&a[y], &b[y], span)).count();
        if top == h {
            return Step::NoChange;
        }
        let bottom = (0..h - top)
            .take_while(|&k| {
                let y = h - 1 - k;
                skip(y) || same(&a[y], &b[y], span)
            })
            .count();
        let band = h - top - bottom;
        let min_overlap = (band / 8).max(12);

        // Score every shift; best = highest match ratio, then closest to the last shift.
        let mut best: Option<(usize, f64)> = None;
        for dy in 1..band {
            let overlap = band - dy;
            if overlap < min_overlap {
                break;
            }
            let (mut informative_rows, mut matched) = (0usize, 0usize);
            for i in 0..overlap {
                let (py, cy) = (top + dy + i, top + i);
                if skip(py) || skip(cy) || !informative(&a[py], span) {
                    continue;
                }
                informative_rows += 1;
                if same(&a[py], &b[cy], span) {
                    matched += 1;
                }
            }
            if informative_rows < 4 {
                continue;
            }
            let ratio = matched as f64 / informative_rows as f64;
            if ratio < MATCH_RATIO {
                continue;
            }
            let better = match best {
                None => true,
                Some((bdy, br)) => {
                    if (ratio - br).abs() > 0.02 {
                        ratio > br
                    } else {
                        // Near-tie: prefer the shift closest to the previous one.
                        let target = self.last_dy.unwrap_or(0);
                        dy.abs_diff(target) < bdy.abs_diff(target)
                    }
                }
            };
            if better {
                best = Some((dy, ratio));
            }
        }
        let Some((dy, _)) = best else {
            return Step::NoOverlap;
        };

        // `out` ends with the previous frame (footer included). Drop that footer,
        // then append the newly revealed rows plus the (unchanged) footer.
        let rb = w * 4;
        self.out.truncate(self.out.len() - bottom * rb);
        self.out.extend_from_slice(&cur[(h - bottom - dy) * rb..]);
        self.prev_rows = b;
        self.last_dy = Some(dy);
        self.span = Some(span);
        Step::Appended(dy)
    }

    /// The stitched image, cropped to the scrolling columns when a fixed side
    /// panel was detected (otherwise its pixels would repeat down the image).
    pub fn finish(self) -> (Vec<u8>, u32, u32) {
        let w = self.width;
        let h = self.out.len() / (w * 4);
        let Some((c0, c1)) = self.span else {
            return (self.out, w as u32, h as u32);
        };
        let cols = self.prev_rows.first().map_or(0, Vec::len);
        // Touching an edge = extends to it (the right edge also covers the scrollbar strip).
        let x0 = if c0 == 0 { 0 } else { c0 * CELL };
        let x1 = if c1 >= cols { w } else { (c1 * CELL).min(w) };
        // Keep the full width unless the static part is significant.
        if x1 - x0 >= w * 95 / 100 {
            return (self.out, w as u32, h as u32);
        }
        let cw = x1 - x0;
        let mut out = Vec::with_capacity(cw * h * 4);
        for row in self.out.chunks_exact(w * 4) {
            out.extend_from_slice(&row[x0 * 4..x1 * 4]);
        }
        (out, cw as u32, h as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: usize = 30;
    const FOOTER: usize = 20;
    const ROW_H: usize = 22;

    /// A tall "file list": rows of text-like pixels separated by blank gaps.
    fn page(width: usize, height: usize) -> Vec<u8> {
        let mut v = vec![255u8; width * height * 4];
        let mut seed: u32 = 12345;
        for y in 0..height {
            if y % ROW_H < 5 {
                continue;
            }
            for x in 0..width {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                if (seed >> 16) % 5 == 0 {
                    let i = (y * width + x) * 4;
                    v[i] = (y % 251) as u8;
                    v[i + 1] = (x % 199) as u8;
                    v[i + 2] = 40;
                }
            }
        }
        v
    }

    /// Screen with fixed header/footer, scrolling content, a moving scrollbar
    /// and (optionally) a hover-highlighted row under the mouse at `hover_y`.
    fn view(content: &[u8], width: usize, vh: usize, offset: usize, hover_y: Option<usize>) -> Vec<u8> {
        view_with_sidebar(content, width, vh, offset, hover_y, 0)
    }

    /// Like `view`, plus a fixed, textured side panel `sidebar` px wide on the left.
    fn view_with_sidebar(
        content: &[u8],
        width: usize,
        vh: usize,
        offset: usize,
        hover_y: Option<usize>,
        sidebar: usize,
    ) -> Vec<u8> {
        let mut v = vec![0u8; width * vh * 4];
        for y in 0..vh {
            for x in 0..width {
                let i = (y * width + x) * 4;
                let px: [u8; 4] = if x < sidebar && y >= HEADER && y < vh - FOOTER {
                    // Navigation pane: busy pattern that never scrolls.
                    if (x * 7 + y * 13) % 11 < 3 { [30, 30, 30, 255] } else { [245, 245, 245, 255] }
                } else if y < HEADER {
                    if (y == 10) && (5..40).contains(&x) { [255, 0, 0, 255] } else { [20, 80, 200, 255] }
                } else if y >= vh - FOOTER {
                    [60, 60, 60, 255]
                } else if x >= width - 12 {
                    if (y + offset / 4) % 50 < 10 { [120, 120, 120, 255] } else { [230, 230, 230, 255] }
                } else {
                    let cy = offset + y - HEADER;
                    let j = (cy * width + x) * 4;
                    let mut p = [content[j], content[j + 1], content[j + 2], 255];
                    // Hover: tint the whole row band under the pointer light blue.
                    if let Some(hy) = hover_y {
                        let row_start = hy - ((offset + hy - HEADER) % ROW_H);
                        if y >= row_start && y < row_start + ROW_H && p[..3] == [255, 255, 255] {
                            p = [229, 243, 255, 255];
                        }
                    }
                    p
                };
                v[i..i + 4].copy_from_slice(&px);
            }
        }
        v
    }

    fn run(step: usize, hover: Option<usize>) {
        let (w, vh, total) = (240usize, 320usize, 1600usize);
        let content = page(w, total);
        let visible = vh - HEADER - FOOTER;
        let ignore = hover.map(|y| y.saturating_sub(ROW_H)..y + ROW_H).unwrap_or(0..0);

        // First frame is taken before the pointer moves over the area: no hover.
        let mut st = Stitcher::new(view(&content, w, vh, 0, None), w as u32, vh as u32);
        let mut offset = 0;
        loop {
            let next = (offset + step).min(total - visible);
            let r = st.push(view(&content, w, vh, next, hover), ignore.clone());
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
        for y in 0..total {
            for x in 0..w - 12 {
                let a = ((HEADER + y) * w + x) * 4;
                let b = (y * w + x) * 4;
                assert_eq!(&img[a..a + 3], &content[b..b + 3], "pixel ({x},{y})");
            }
        }
    }

    #[test]
    fn stitches_back_the_full_page() {
        run(90, None);
    }

    #[test]
    fn ignores_hover_highlight_under_pointer() {
        // Pointer in the upper quarter, like the real capture loop.
        run(66, Some(HEADER + 40));
    }

    #[test]
    fn small_steps_work() {
        run(23, Some(HEADER + 40));
    }

    #[test]
    fn fixed_side_panel_is_ignored_and_cropped() {
        let (w, vh, total, side) = (300usize, 320usize, 1400usize, 80usize);
        let content = page(w, total);
        let visible = vh - HEADER - FOOTER;
        let ignore = (HEADER + 20)..(HEADER + 100);
        let mut st = Stitcher::new(view_with_sidebar(&content, w, vh, 0, None, side), w as u32, vh as u32);
        let mut offset = 0;
        loop {
            let next = (offset + 70).min(total - visible);
            let r = st.push(view_with_sidebar(&content, w, vh, next, Some(HEADER + 40), side), ignore.clone());
            if next == offset {
                assert_eq!(r, Step::NoChange);
                break;
            }
            assert_eq!(r, Step::Appended(next - offset), "offset {offset} -> {next}");
            offset = next;
        }
        let (img, iw, ih) = st.finish();
        let iw = iw as usize;
        assert!(iw < w - side + 2 * CELL + 1 && iw > w - side - 2 * CELL, "cropped width {iw}");
        assert_eq!(ih as usize, HEADER + total + FOOTER);
        let x0 = w - iw;
        for y in 0..total {
            for x in (side + CELL)..w - 12 {
                let a = ((HEADER + y) * iw + (x - x0)) * 4;
                let b = (y * w + x) * 4;
                assert_eq!(&img[a..a + 3], &content[b..b + 3], "pixel ({x},{y})");
            }
        }
    }

    #[test]
    fn reports_no_overlap_when_scrolled_too_far() {
        let (w, vh, total) = (240usize, 320usize, 2000usize);
        let content = page(w, total);
        let mut st = Stitcher::new(view(&content, w, vh, 0, None), w as u32, vh as u32);
        assert_eq!(st.push(view(&content, w, vh, 700, None), 0..0), Step::NoOverlap);
    }
}
