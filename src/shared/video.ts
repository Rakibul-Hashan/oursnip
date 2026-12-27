/**
 * Video size estimates for the UI. The formula mirrors `plan()` in
 * src-tauri/src/video_math.rs — keep the two in sync.
 */
import type { Settings } from "./api";

const TARGET: Record<Settings["videoResolution"], number | null> = {
  source: null,
  "2160": 2160,
  "1440": 1440,
  "1080": 1080,
  "720": 720,
  "480": 480,
};

const BASE_KBPS: Record<Settings["videoQuality"], number> = { tiny: 200, small: 700, balanced: 2000, high: 5000 };

export const RESOLUTIONS: { value: Settings["videoResolution"]; label: string }[] = [
  { value: "source", label: "Same as source" },
  { value: "2160", label: "4K · 2160p" },
  { value: "1440", label: "2K · 1440p" },
  { value: "1080", label: "Full HD · 1080p" },
  { value: "720", label: "HD · 720p" },
  { value: "480", label: "SD · 480p" },
];

export const QUALITIES: { value: Settings["videoQuality"]; label: string; hint: string }[] = [
  { value: "tiny", label: "Tiny", hint: "Smallest files. Fine for slides and code; motion looks blocky." },
  { value: "small", label: "Small", hint: "Good for tutorials and mostly still screens." },
  { value: "balanced", label: "Balanced", hint: "Sharp text, smooth scrolling. A good default." },
  { value: "high", label: "High", hint: "For games, video playback and fast motion." },
];

export const FPS_CHOICES = [15, 24, 30, 60];

export const outputSize = (srcW: number, srcH: number, resolution: Settings["videoResolution"]): [number, number] => {
  const t = TARGET[resolution];
  let h = t !== null && t < srcH ? t : srcH;
  let w = (h * srcW) / srcH;
  if (w > 4096) {
    h *= 4096 / w;
    w = 4096;
  }
  const even = (v: number): number => Math.max(16, Math.round(v) & ~1);
  return [even(w), even(h)];
};

/** Total bit rate (video + audio) in kbit/s. */
export const totalKbps = (s: Settings, srcW: number, srcH: number): number => {
  const [w, h] = outputSize(srcW, srcH, s.videoResolution);
  const fps = Math.min(60, Math.max(5, s.videoFps));
  let kbps = BASE_KBPS[s.videoQuality] * ((w * h) / (1920 * 1080)) ** 0.75 * Math.sqrt(fps / 30);
  if (s.videoCodec === "hevc") kbps *= 0.65;
  kbps = Math.max(40, kbps);
  const audio = s.videoSystemAudio || s.videoMic ? (s.videoQuality === "tiny" || s.videoQuality === "small" ? 96 : 128) : 0;
  return kbps + audio;
};

/** Approximate file size of one hour of recording, in MB. */
export const mbPerHour = (s: Settings, srcW: number, srcH: number): number => (totalKbps(s, srcW, srcH) * 3600) / 8 / 1000;

export const formatSize = (mb: number): string => (mb >= 1000 ? `${(mb / 1000).toFixed(1)} GB` : `${Math.round(mb)} MB`);
