//! Scrolling capture: scrolls the area with the mouse wheel, grabs a frame
//! after each step and stitches them into one tall image.

use crate::{
    output,
    record::{Job, Outcome},
    stitch::{Step, Stitcher},
};
use enigo::{Axis, Coordinate, Enigo, Mouse, Settings as EnigoSettings};
use std::{fs, time::Duration};

/// Very tall images become unusable in most viewers and in the clipboard.
const MAX_HEIGHT: usize = 30_000;

pub fn run(job: &Job) -> Result<Option<Outcome>, String> {
    let monitor = job.monitor()?;
    let r = job.region;
    let s = &job.settings;
    let grab = || -> Result<Vec<u8>, String> {
        monitor
            .capture_region(r.x, r.y, r.w, r.h)
            .map(|img| img.into_raw())
            .map_err(|e| format!("Screen capture failed: {e}"))
    };

    let mut enigo = Enigo::new(&EnigoSettings::default()).map_err(|e| format!("Cannot control the mouse: {e}"))?;
    let (cx, cy) = job.region_center();
    let wait = Duration::from_millis(u64::from(s.scroll_delay_ms));

    let mut stitcher = Stitcher::new(grab()?, r.w, r.h);
    let mut shots = 1u32;
    let mut unchanged = 0;
    let mut note = "";

    for _ in 1..s.scroll_max_shots {
        if job.should_stop() {
            break;
        }
        // Keep the pointer over the area: the wheel scrolls whatever is under it.
        enigo.move_mouse(cx, cy, Coordinate::Abs).map_err(|e| e.to_string())?;
        enigo
            .scroll(i32::from(s.scroll_step), Axis::Vertical)
            .map_err(|e| e.to_string())?;
        std::thread::sleep(wait);

        match stitcher.push(grab()?) {
            Step::Appended(_) => {
                shots += 1;
                unchanged = 0;
                job.status("recording", format!("{shots} shots · {} px", stitcher.height()));
            }
            Step::NoChange => {
                // Two still frames in a row = end of the page (one may be a slow render).
                unchanged += 1;
                if unchanged >= 2 {
                    break;
                }
            }
            Step::NoOverlap => {
                note = " (stopped: could not match frames — try a smaller scroll step)";
                break;
            }
        }
        if stitcher.height() >= MAX_HEIGHT {
            note = " (reached maximum height)";
            break;
        }
    }

    if job.cancelled() {
        return Ok(None);
    }
    job.status("processing", "Saving image…");
    let (rgba, w, h) = stitcher.finish();

    // Clipboard first: on a very tall image this is the slow part users notice.
    let _ = output::copy_rgba(&rgba, w, h);

    let bytes = output::encode_rgba(&rgba, w, h, s)?;
    let dir = s.resolved_save_dir(&job.app);
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let path = output::unique_path(&dir, &output::prefixed_name("Scrolling", s.extension()));
    fs::write(&path, bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(Some(Outcome { path, note: format!(" · {w}×{h}, copied{note}") }))
}
