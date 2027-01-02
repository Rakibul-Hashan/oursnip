//! Scrolling capture: scrolls the selected area with the mouse wheel, grabs a
//! frame after each step and stitches everything into one tall image.
//! Works with any app that scrolls with the wheel — File Explorer, Settings,
//! browsers, editors, chat apps.

use crate::{
    output,
    record::{Job, Outcome, RECBAR},
    stitch::{Step, Stitcher},
};
use enigo::{Axis, Enigo, Mouse, Settings as EnigoSettings};
use std::{fs, time::Duration};
use tauri::{Manager, PhysicalPosition};

/// Very tall images become unusable in most viewers and in the clipboard.
const MAX_HEIGHT: usize = 30_000;

/// Put the pointer at an absolute screen position (physical px), on any monitor.
/// Uses the recording bar window as the reference, so the OS-native call does
/// the work on every platform (enigo's absolute move only covers the primary
/// monitor on Windows).
fn move_pointer(job: &Job, x: i32, y: i32) -> Result<(), String> {
    let bar = job.app.get_webview_window(RECBAR).ok_or("Recording bar missing")?;
    let origin = bar.inner_position().map_err(|e| e.to_string())?;
    bar.set_cursor_position(PhysicalPosition::new(x - origin.x, y - origin.y))
        .map_err(|e| e.to_string())
}

/// Scroll one notch at a time: apps handle that more reliably than one big delta.
fn wheel(enigo: &mut Enigo, notches: i32) -> Result<(), String> {
    for _ in 0..notches.unsigned_abs() {
        enigo.scroll(notches.signum(), Axis::Vertical).map_err(|e| e.to_string())?;
        std::thread::sleep(Duration::from_millis(25));
    }
    Ok(())
}

/// Grab frames until two in a row are identical (smooth-scroll animation and
/// lazy rendering have settled), or until `max_wait` runs out.
fn settled_frame(grab: &dyn Fn() -> Result<Vec<u8>, String>, max_wait: Duration) -> Result<Vec<u8>, String> {
    let start = std::time::Instant::now();
    std::thread::sleep(Duration::from_millis(120).min(max_wait));
    let mut last = grab()?;
    while start.elapsed() < max_wait {
        std::thread::sleep(Duration::from_millis(80));
        let next = grab()?;
        if next == last {
            return Ok(next);
        }
        last = next;
    }
    Ok(last)
}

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
    let mut enigo =
        Enigo::new(&EnigoSettings::default()).map_err(|e| format!("Cannot control the mouse: {e}"))?;

    // Pointer goes to the upper quarter of the area: newly revealed rows come
    // from the bottom, so the hover highlight it causes never lands in them.
    let pointer_row = (r.h / 4).max(1);
    let px = job.geom.position.x + (r.x + r.w / 2) as i32;
    let py = job.geom.position.y + (r.y + pointer_row) as i32;
    // Rows around the pointer change on their own: hover highlight above/below,
    // and tooltips that pop up just below the pointer.
    let k = job.geom.scale;
    let ignore = (pointer_row as usize).saturating_sub((40.0 * k) as usize)
        ..(pointer_row as usize + (140.0 * k) as usize).min(r.h as usize);
    let restore_to = job.app.cursor_position().ok();

    // "Wait after each scroll" is now the upper bound: we move on as soon as the
    // screen stops changing, so fast apps are quick and slow ones still settle.
    let wait = Duration::from_millis(u64::from(s.scroll_delay_ms).max(250) * 2);
    let mut step = i32::from(s.scroll_step.max(1));

    // First frame before the pointer moves in, so it has no hover effects.
    let mut stitcher = Stitcher::new(grab()?, r.w, r.h);
    move_pointer(job, px, py)?;
    std::thread::sleep(Duration::from_millis(120));

    let mut shots = 1u32;
    let mut unchanged = 0;
    let mut note = String::new();
    let mut retried = false;

    for _ in 1..s.scroll_max_shots {
        if job.should_stop() {
            break;
        }
        // The user may have nudged the mouse: put it back before every wheel step.
        move_pointer(job, px, py)?;
        wheel(&mut enigo, step)?;
        let frame = settled_frame(&grab, wait)?;

        match stitcher.push(frame, ignore.clone()) {
            Step::Appended(_) => {
                shots += 1;
                unchanged = 0;
                retried = false;
                job.status("recording", format!("{shots} shots · {} px", stitcher.height()));
            }
            Step::NoChange => {
                // Two still frames in a row = end of the list (one may be a slow render).
                unchanged += 1;
                if unchanged >= 2 {
                    break;
                }
            }
            Step::NoOverlap if step > 1 => {
                // Scrolled too far for the frames to overlap: go back and use 1 notch.
                wheel(&mut enigo, -step)?;
                let _ = settled_frame(&grab, wait)?;
                step = 1;
            }
            Step::NoOverlap if !retried => {
                // Content may still have been loading: look once more before giving up.
                retried = true;
                std::thread::sleep(wait);
                if let Step::Appended(_) = stitcher.push(grab()?, ignore.clone()) {
                    shots += 1;
                    retried = false;
                    job.status("recording", format!("{shots} shots · {} px", stitcher.height()));
                }
            }
            Step::NoOverlap => {
                note = " — stopped early: frames did not line up (try a taller area)".into();
                break;
            }
        }
        if stitcher.height() >= MAX_HEIGHT {
            note = " — reached the maximum height".into();
            break;
        }
    }

    if let Some(p) = restore_to {
        let _ = move_pointer(job, p.x.round() as i32, p.y.round() as i32);
    }
    if job.cancelled() {
        return Ok(None);
    }
    if shots == 1 {
        note = " — nothing scrolled (is the area scrollable with the mouse wheel?)".into();
    }

    job.status("processing", "Saving image…");
    let (mut rgba, w, h) = stitcher.finish();
    crate::mark::on_shot(&job.app, s, &mut rgba, w, h);
    let _ = output::copy_rgba(&rgba, w, h);
    let bytes = output::encode_rgba(&rgba, w, h, s)?;
    let dir = s.resolved_save_dir(&job.app);
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let path = output::unique_path(&dir, &output::prefixed_name("Scrolling", s.extension()));
    fs::write(&path, bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(Some(Outcome { path, note: format!(" · {w}×{h}, copied{note}") }))
}
