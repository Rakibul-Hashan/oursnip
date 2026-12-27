//! H.264/HEVC + AAC → MP4 through the Media Foundation sink writer.
//!
//! Why not the simpler WinRT transcoder: it ignores the requested bit rate for
//! mostly still pictures and falls to a low quality (a recording asked for at
//! 24 Mbit/s came out at 2). Here the encoder runs at *constant quality*: a
//! still screen costs almost nothing, and moving parts stay sharp.

use crate::{bgra_to_nv12, EncoderConfig, AUDIO_RATE};
use std::{path::Path, sync::Once};
use windows::{
    core::{Interface, Result, GUID, HSTRING},
    Win32::Media::MediaFoundation::*,
};

const HNS_PER_SEC: u64 = 10_000_000;

/// How the encoder decides how many bits to spend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rate {
    Quality,
    Bitrate,
    /// Whatever the encoder does by itself.
    Default,
}

pub struct Mp4Encoder {
    writer: IMFSinkWriter,
    video: u32,
    audio: Option<u32>,
    cfg: EncoderConfig,
    /// Stereo frames written so far (audio has its own clock).
    audio_frames: u64,
    nv12: Vec<u8>,
    hardware: bool,
    rate: Rate,
}

fn startup() -> Result<()> {
    static ONCE: Once = Once::new();
    let mut result = Ok(());
    ONCE.call_once(|| result = unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) });
    result
}

fn attributes(n: u32) -> Result<IMFAttributes> {
    let mut a = None;
    unsafe { MFCreateAttributes(&mut a, n)? };
    Ok(a.expect("MFCreateAttributes returned nothing"))
}

fn pack(hi: u32, lo: u32) -> u64 {
    (u64::from(hi) << 32) | u64::from(lo)
}

fn video_type(cfg: &EncoderConfig, subtype: &GUID) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, pack(cfg.width, cfg.height))?;
        t.SetUINT64(&MF_MT_FRAME_RATE, pack(cfg.fps, 1))?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        // Exactly what `bgra_to_nv12` produces.
        t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        Ok(t)
    }
}

fn audio_type(subtype: &GUID, bytes_per_sec: u32) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, AUDIO_RATE)?;
        t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes_per_sec)?;
        Ok(t)
    }
}

fn encoder_settings(cfg: &EncoderConfig, rate: Rate) -> Result<Option<IMFAttributes>> {
    if rate == Rate::Default {
        return Ok(None);
    }
    let a = attributes(6)?;
    unsafe {
        a.SetUINT32(&CODECAPI_AVEncMPVGOPSize, cfg.fps * 4)?;
        if rate == Rate::Quality {
            a.SetUINT32(&CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_Quality.0 as u32)?;
            // Two names for the same setting; encoders know one or both.
            a.SetUINT32(&CODECAPI_AVEncCommonQuality, quality_percent(cfg.qp))?;
            a.SetUINT64(&CODECAPI_AVEncVideoEncodeQP, u64::from(cfg.qp.clamp(16, 51)))?;
        } else {
            a.SetUINT32(&CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_UnconstrainedVBR.0 as u32)?;
            a.SetUINT32(&CODECAPI_AVEncCommonMeanBitRate, cfg.video_bps)?;
        }
    }
    Ok(Some(a))
}

/// QP 16…51 → 100…1.
fn quality_percent(qp: u32) -> u32 {
    (100 - (qp.clamp(16, 51) - 16) * 99 / 35).clamp(1, 100)
}

impl Mp4Encoder {
    /// Opens the best encoder this PC offers: graphics card first, always
    /// checking that it really accepted constant quality.
    pub fn new(path: &Path, cfg: EncoderConfig) -> std::result::Result<Self, String> {
        startup().map_err(|e| format!("Media Foundation: {e}"))?;
        let attempts = [
            (true, Rate::Quality),
            (true, Rate::Bitrate),
            (false, Rate::Quality),
            (false, Rate::Bitrate),
            (false, Rate::Default),
        ];
        let mut last = String::new();
        for (hardware, rate) in attempts {
            match Self::open(path, cfg, hardware, rate) {
                // A bit rate is only good enough on a real hardware encoder;
                // otherwise go on to the software encoder at constant quality.
                Ok(e) if hardware && rate == Rate::Bitrate && !e.hardware => last = "no hardware encoder".into(),
                Ok(e) if rate == Rate::Quality && e.accepted_quality() == Some(false) => {
                    last = "constant quality not accepted".into();
                }
                Ok(e) => return Ok(e),
                Err(e) => last = format!("{rate:?}: {e}"),
            }
            // The unused writer is closed by now; the next attempt starts afresh.
            let _ = std::fs::remove_file(path);
        }
        Err(last)
    }

    fn open(path: &Path, cfg: EncoderConfig, hardware: bool, rate: Rate) -> Result<Self> {
        unsafe {
            let options = attributes(3)?;
            options.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, u32::from(hardware))?;
            // The file still has a temporary extension, so name the container.
            options.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &options)?;

            let out = video_type(&cfg, if cfg.hevc { &MFVideoFormat_HEVC } else { &MFVideoFormat_H264 })?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, cfg.video_bps)?;
            if !cfg.hevc {
                out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            }
            let video = writer.AddStream(&out)?;

            let input = video_type(&cfg, &MFVideoFormat_NV12)?;
            input.SetUINT32(&MF_MT_DEFAULT_STRIDE, cfg.width)?;
            input.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
            writer.SetInputMediaType(video, &input, encoder_settings(&cfg, rate)?.as_ref())?;

            let audio = if cfg.audio_bps > 0 {
                let i = writer.AddStream(&audio_type(&MFAudioFormat_AAC, cfg.audio_bps / 8)?)?;
                let pcm = audio_type(&MFAudioFormat_PCM, AUDIO_RATE * 4)?;
                pcm.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                pcm.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
                writer.SetInputMediaType(i, &pcm, None)?;
                Some(i)
            } else {
                None
            };
            writer.BeginWriting()?;
            let hardware = is_hardware(&writer, video);
            Ok(Self { writer, video, audio, cfg, audio_frames: 0, nv12: Vec::new(), hardware, rate })
        }
    }

    /// None = the encoder does not say.
    fn accepted_quality(&self) -> Option<bool> {
        unsafe {
            let mut raw = std::ptr::null_mut();
            self.writer.GetServiceForStream(self.video, &GUID::zeroed(), &ICodecAPI::IID, &mut raw).ok()?;
            let api = ICodecAPI::from_raw(raw);
            let mode = api.GetValue(&CODECAPI_AVEncCommonRateControlMode).ok()?;
            let mode = u32::try_from(&mode).ok()?;
            Some(mode == eAVEncCommonRateControlMode_Quality.0 as u32)
        }
    }

    /// The graphics card does the work (as opposed to the processor).
    pub fn is_hardware(&self) -> bool {
        self.hardware
    }

    /// For logs: "hardware, Quality".
    pub fn describe(&self) -> String {
        format!("{}, {:?}", if self.hardware { "hardware" } else { "software" }, self.rate)
    }

    /// `bgra`: top-down picture without padding. `None` repeats the last one.
    /// Blocks while the encoder is busy, so memory use stays bounded.
    pub fn video(&mut self, bgra: Option<&[u8]>, index: u64) -> std::result::Result<(), String> {
        if let Some(px) = bgra {
            bgra_to_nv12(px, self.cfg.width as usize, self.cfg.height as usize, &mut self.nv12);
        }
        let fps = u64::from(self.cfg.fps);
        let start = index * HNS_PER_SEC / fps;
        let end = (index + 1) * HNS_PER_SEC / fps;
        write(&self.writer, self.video, &self.nv12, start, end - start).map_err(|e| e.to_string())
    }

    /// Interleaved 16-bit stereo at 48 kHz, following on from the last call.
    pub fn audio(&mut self, pcm: &[u8]) -> std::result::Result<(), String> {
        let Some(stream) = self.audio else { return Ok(()) };
        let frames = pcm.len() as u64 / 4;
        if frames == 0 {
            return Ok(());
        }
        let time = |f: u64| f * HNS_PER_SEC / u64::from(AUDIO_RATE);
        let start = time(self.audio_frames);
        self.audio_frames += frames;
        write(&self.writer, stream, pcm, start, time(self.audio_frames) - start).map_err(|e| e.to_string())
    }

    /// Flush the encoders and write the MP4 index.
    pub fn finish(self) -> std::result::Result<(), String> {
        unsafe { self.writer.Finalize() }.map_err(|e| e.to_string())
    }
}

fn write(writer: &IMFSinkWriter, stream: u32, data: &[u8], start: u64, duration: u64) -> Result<()> {
    unsafe {
        let buffer = MFCreateMemoryBuffer(data.len() as u32)?;
        let mut ptr = std::ptr::null_mut();
        buffer.Lock(&mut ptr, None, None)?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        buffer.Unlock()?;
        buffer.SetCurrentLength(data.len() as u32)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        sample.SetSampleTime(start as i64)?;
        sample.SetSampleDuration(duration as i64)?;
        writer.WriteSample(stream, &sample)
    }
}

fn is_hardware(writer: &IMFSinkWriter, stream: u32) -> bool {
    let Ok(ex) = writer.cast::<IMFSinkWriterEx>() else { return false };
    for i in 0..8 {
        let mut category = GUID::zeroed();
        let mut transform: Option<IMFTransform> = None;
        if unsafe { ex.GetTransformForStream(stream, i, Some(&mut category), &mut transform) }.is_err() {
            break;
        }
        if category != MFT_CATEGORY_VIDEO_ENCODER {
            continue;
        }
        return transform
            .and_then(|t| unsafe { t.GetAttributes() }.ok())
            .is_some_and(|a| unsafe { a.GetStringLength(&MFT_ENUM_HARDWARE_URL_Attribute) }.is_ok());
    }
    false
}
