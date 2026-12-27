//! Encodes a few seconds of synthetic "text" and reports size and encoder.
//! Usage: selftest <out.mp4> [qp]   (Windows only)

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
}

#[cfg(windows)]
fn main() {
    use oursnip_media::{EncoderConfig, Mp4Encoder};
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "selftest.mp4".into());
    let qp = args.next().and_then(|q| q.parse().ok()).unwrap_or(17);
    let cfg = EncoderConfig {
        width: 1280, height: 720, fps: 30, qp, video_bps: 24_000_000, audio_bps: 192_000, hevc: false,
    };
    let (w, h) = (1280usize, 720usize);
    let mut enc = match Mp4Encoder::new(std::path::Path::new(&out), cfg) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("encoder failed: {e}");
            std::process::exit(1);
        }
    };
    println!("encoder: {}", enc.describe());
    let mut px = vec![255u8; w * h * 4];
    let started = std::time::Instant::now();
    for f in 0..90usize {
        // Fine black/red strokes that scroll: the hard case for screen video.
        for y in 0..h {
            for x in 0..w {
                let on = ((x * 7 + (y + f * 3) * 13) ^ (x / 3 * 5)) % 11 < 4 && (y + f * 3) % 18 < 11;
                let i = (y * w + x) * 4;
                let c = if !on { [250, 250, 250] } else if y > h / 2 { [40, 40, 220] } else { [20, 20, 20] };
                px[i..i + 3].copy_from_slice(&c);
            }
        }
        enc.video(Some(&px), f as u64).expect("video");
        let pcm: Vec<u8> = (0..1600)
            .flat_map(|i| {
                let t = (f * 1600 + i) as f32 / 48000.0;
                let s = ((t * 440.0 * std::f32::consts::TAU).sin() * 8000.0) as i16;
                [s.to_le_bytes(), s.to_le_bytes()].concat()
            })
            .collect();
        enc.audio(&pcm).expect("audio");
    }
    enc.finish().expect("finish");
    println!("{} bytes in {:?}", std::fs::metadata(&out).unwrap().len(), started.elapsed());
}
