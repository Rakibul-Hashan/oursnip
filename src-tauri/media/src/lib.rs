//! MP4 encoding for screen recordings.
//!
//! A crate of its own so that it can be compiled for speed (the app itself is
//! compiled for size) and tested without building the whole app.

mod nv12;
#[cfg(windows)]
mod encoder;
#[cfg(windows)]
mod mf;

#[cfg(windows)]
pub use encoder::Mp4Encoder;
#[cfg(windows)]
pub use mf::available;
pub use nv12::bgra_to_nv12;

/// 48 kHz stereo 16-bit is the only audio format used.
pub const AUDIO_RATE: u32 = 48_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderConfig {
    /// Even numbers.
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Constant quality: 16 (visually perfect) … 51 (worst).
    pub qp: u32,
    /// Only used when an encoder cannot do constant quality.
    pub video_bps: u32,
    /// 0 = no sound; otherwise 96, 128, 160 or 192 kbit/s.
    pub audio_bps: u32,
    pub hevc: bool,
}
