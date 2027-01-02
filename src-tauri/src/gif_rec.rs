//! Records a screen region to an animated GIF.
//!
//! Capture runs on this thread at the configured FPS; frames stream through a
//! bounded channel to an encoder thread, so memory stays flat however long
//! the recording is. Identical consecutive frames are merged into one longer
//! frame, which keeps GIFs of mostly-static screens small.

use crate::{
    effects::{hide, Effects, Look, Pixels, Zoom},
    input::Watcher,
    output,
    record::{Job, Outcome},
};
use std::{
    fs::{self, File},
    io::BufWriter,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

enum Msg {
    Frame(Vec<u8>, Instant),
    End(Instant),
}

/// Classic arrow cursor: X = black outline, . = white fill.
const CURSOR: [&str; 19] = [
    "X           ",
    "XX          ",
    "X.X         ",
    "X..X        ",
    "X...X       ",
    "X....X      ",
    "X.....X     ",
    "X......X    ",
    "X.......X   ",
    "X........X  ",
    "X.........X ",
    "X......XXXXX",
    "X...X..X    ",
    "X..XX..X    ",
    "X.X  X..X   ",
    "XX   X..X   ",
    "X     X..X  ",
    "      X..X  ",
    "       XX   ",
];

/// Screen captures do not include the mouse pointer, so draw one.
fn draw_cursor(rgba: &mut [u8], w: u32, h: u32, cx: i32, cy: i32, scale: f64) {
    let k = scale.round().max(1.0) as i32;
    for (row, line) in CURSOR.iter().enumerate() {
        for (col, ch) in line.bytes().enumerate() {
            let color = match ch {
                b'X' => [0, 0, 0],
                b'.' => [255, 255, 255],
                _ => continue,
            };
            for dy in 0..k {
                for dx in 0..k {
                    let x = cx + col as i32 * k + dx;
                    let y = cy + row as i32 * k + dy;
                    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                        continue;
                    }
                    let i = (y as usize * w as usize + x as usize) * 4;
                    rgba[i..i + 3].copy_from_slice(&color);
                    rgba[i + 3] = 255;
                }
            }
        }
    }
}

fn delay_cs(from: Instant, to: Instant) -> u16 {
    // GIF delays are in 1/100 s; browsers clamp < 2 to ~10, so never go below 2.
    let cs = (to.saturating_duration_since(from).as_millis() / 10).clamp(2, u128::from(u16::MAX));
    cs as u16
}

fn encoder_thread(
    path: PathBuf,
    w: u16,
    h: u16,
    rx: mpsc::Receiver<Msg>,
) -> Result<usize, String> {
    let file = BufWriter::new(File::create(&path).map_err(|e| e.to_string())?);
    let mut enc = gif::Encoder::new(file, w, h, &[]).map_err(|e| e.to_string())?;
    enc.set_repeat(gif::Repeat::Infinite).map_err(|e| e.to_string())?;

    let mut pending: Option<(Vec<u8>, Instant)> = None;
    let mut written = 0usize;
    let mut write = |px: &mut Vec<u8>, delay: u16| -> Result<(), String> {
        // speed 10: good quality/speed balance for NeuQuant colour reduction.
        let mut frame = gif::Frame::from_rgba_speed(w, h, px, 10);
        frame.delay = delay;
        enc.write_frame(&frame).map_err(|e| e.to_string())
    };

    for msg in rx {
        match msg {
            Msg::Frame(px, t) => {
                if let Some((prev, _)) = &pending {
                    if *prev == px {
                        continue; // unchanged: the previous frame just lasts longer
                    }
                }
                if let Some((mut prev, pt)) = pending.take() {
                    write(&mut prev, delay_cs(pt, t))?;
                    written += 1;
                }
                pending = Some((px, t));
            }
            Msg::End(t) => {
                if let Some((mut prev, pt)) = pending.take() {
                    write(&mut prev, delay_cs(pt, t))?;
                    written += 1;
                }
                break;
            }
        }
    }
    Ok(written)
}

pub fn run(job: &Job) -> Result<Option<Outcome>, String> {
    let monitor = job.monitor()?;
    let r = job.region;
    let s = &job.settings;
    let (w, h) = (r.w.min(u32::from(u16::MAX)), r.h.min(u32::from(u16::MAX)));

    let dir = s.resolved_save_dir(&job.app);
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let final_path = output::unique_path(&dir, &output::prefixed_name("Recording", "gif"));
    let part_path = final_path.with_extension("gif.part");

    let (tx, rx) = mpsc::sync_channel::<Msg>(24);
    let enc_path = part_path.clone();
    let encoder = std::thread::spawn(move || encoder_thread(enc_path, w as u16, h as u16, rx));

    let frame_time = Duration::from_secs_f64(1.0 / f64::from(s.gif_fps.max(1)));
    let max = Duration::from_secs(u64::from(s.gif_max_seconds));
    let started = Instant::now();
    let origin = job.geom.position;
    // (A GIF never zooms: it would change every pixel and make the file huge.)
    let look = Look { zoom: Zoom::Off, ..Look::from_settings(s) };
    let watcher = look.visible().then(|| Watcher::start(look)).flatten();
    let effects = Effects::new(look);
    let mut stamp = crate::mark::Stamp::load(&job.app, s, |m| m.gifs);

    // Pausing must not show up as a frozen stretch in the GIF, so frame times
    // are shifted back by the total time spent paused.
    let mut paused_total = Duration::ZERO;
    let mut paused_since: Option<Instant> = None;
    let mut capture_error = None;
    while !job.should_stop() && started.elapsed().saturating_sub(paused_total) < max {
        if job.paused() {
            if paused_since.is_none() {
                paused_since = Some(Instant::now());
                job.status("paused", "");
            }
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        if let Some(since) = paused_since.take() {
            paused_total += since.elapsed();
            job.status("recording", "");
        }

        let tick = Instant::now();
        // The area can be dragged while recording.
        let at = job.live_region();
        match monitor.capture_region(at.x, at.y, w, h) {
            Ok(img) => {
                let mut px = img.into_raw();
                for c in crate::tools::covers(&job.app).into_iter().filter(|c| c.on_screen) {
                    let (x, y) = (c.at.0 - origin.x - at.x as i32, c.at.1 - origin.y - at.y as i32);
                    let part = (f64::from(x), f64::from(y), f64::from(c.at.2), f64::from(c.at.3));
                    hide(&mut Pixels { px: &mut px, w, h, bgra: false }, part, c.style);
                }
                if s.gif_show_cursor {
                    if let Ok(c) = job.app.cursor_position() {
                        let cx = c.x.round() as i32 - origin.x - at.x as i32;
                        let cy = c.y.round() as i32 - origin.y - at.y as i32;
                        draw_cursor(&mut px, w, h, cx, cy, job.geom.scale);
                    }
                }
                if let Some(watcher) = &watcher {
                    let (ox, oy) = (f64::from(origin.x) + f64::from(at.x), f64::from(origin.y) + f64::from(at.y));
                    let cursor = job.app.cursor_position().ok().map(|c| (c.x, c.y));
                    let input = watcher.snapshot(cursor, |x, y| (x - ox, y - oy));
                    let all = (0.0, 0.0, f64::from(w), f64::from(h));
                    effects.paint(&mut Pixels { px: &mut px, w, h, bgra: false }, &input, all, all, Instant::now());
                }
                if let Some(stamp) = &mut stamp {
                    stamp.draw(&mut px, w, (0, 0, w, h), false);
                }
                if tx.send(Msg::Frame(px, tick - paused_total)).is_err() {
                    break; // encoder died; its error is reported below
                }
            }
            Err(e) => {
                capture_error = Some(e.to_string());
                break;
            }
        }
        if let Some(rest) = frame_time.checked_sub(tick.elapsed()) {
            std::thread::sleep(rest);
        }
    }
    if let Some(since) = paused_since {
        paused_total += since.elapsed();
    }

    let _ = tx.send(Msg::End(Instant::now() - paused_total));
    drop(tx);

    if job.cancelled() {
        let _ = encoder.join();
        let _ = fs::remove_file(&part_path);
        return Ok(None);
    }
    job.status("processing", "Saving GIF…");
    let written = encoder.join().map_err(|_| "GIF encoder crashed".to_string())??;

    if let Some(err) = capture_error {
        let _ = fs::remove_file(&part_path);
        return Err(format!("Screen capture failed: {err}"));
    }
    if written == 0 {
        let _ = fs::remove_file(&part_path);
        return Err("Nothing was recorded".into());
    }
    fs::rename(&part_path, &final_path).map_err(|e| e.to_string())?;
    let size_mb = fs::metadata(&final_path).map(|m| m.len() as f64 / 1_048_576.0).unwrap_or(0.0);
    Ok(Some(Outcome { path: final_path, note: format!(" · {size_mb:.1} MB") }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_merges_identical_frames() {
        let dir = std::env::temp_dir().join("oursnip-gif-test");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("t.gif");
        let (tx, rx) = mpsc::sync_channel(4);
        let p = path.clone();
        let handle = std::thread::spawn(move || encoder_thread(p, 8, 8, rx));
        let t0 = Instant::now();
        let red = [255u8, 0, 0, 255].repeat(64);
        let blue = [0u8, 0, 255, 255].repeat(64);
        tx.send(Msg::Frame(red.clone(), t0)).unwrap();
        tx.send(Msg::Frame(red, t0 + Duration::from_millis(100))).unwrap();
        tx.send(Msg::Frame(blue, t0 + Duration::from_millis(200))).unwrap();
        tx.send(Msg::End(t0 + Duration::from_millis(300))).unwrap();
        drop(tx);
        assert_eq!(handle.join().unwrap().unwrap(), 2, "two distinct frames");

        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        let mut dec = opts.read_info(File::open(&path).unwrap()).unwrap();
        let first = dec.read_next_frame().unwrap().unwrap();
        assert_eq!(first.delay, 20, "merged red frame lasts 200 ms");
        assert_eq!(&first.buffer[..3], &[255, 0, 0]);
    }

    #[test]
    fn cursor_is_clipped_to_frame() {
        let mut px = vec![0u8; 10 * 10 * 4];
        draw_cursor(&mut px, 10, 10, 8, 8, 1.0); // mostly outside: must not panic
        draw_cursor(&mut px, 10, 10, -5, -5, 2.0);
    }
}
