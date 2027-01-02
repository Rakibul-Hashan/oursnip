/**
 * Logo and text put on screenshots, GIFs and videos. Settings draws both into one
 * picture (the stamp), so that every script and font works everywhere; Rust and the
 * editor only place that picture. Keep `placeMark` the same as in mark.rs.
 */
import { invoke, type MarkSettings } from "./api";

export type Box = { x: number; y: number; w: number; h: number };
export type Mark = { stamp: CanvasImageSource & { width: number; height: number }; settings: MarkSettings };

export const CORNERS: ReadonlyArray<{ id: MarkSettings["corner"]; label: string }> = [
  { id: "tl", label: "Top left" },
  { id: "tc", label: "Top middle" },
  { id: "tr", label: "Top right" },
  { id: "bl", label: "Bottom left" },
  { id: "bc", label: "Bottom middle" },
  { id: "br", label: "Bottom right" },
];

/** Where the stamp goes on a picture, or null where it would be too small to read. */
export const placeMark = (stamp: { width: number; height: number }, area: Box, m: MarkSettings): Box | null => {
  if (!stamp.width || !stamp.height) return null;
  const k = Math.min(((area.w * m.size) / 100) / stamp.width, (area.h * 0.4) / stamp.height);
  const w = Math.round(stamp.width * k);
  const h = Math.round(stamp.height * k);
  if (w < 24 || h < 8) return null;
  const gap = Math.max(6, Math.round(Math.min(area.w, area.h) * 0.025));
  const x = m.corner[1] === "l" ? gap : m.corner[1] === "r" ? area.w - w - gap : Math.floor((area.w - w) / 2);
  const y = m.corner[0] === "t" ? gap : area.h - h - gap;
  return { x: area.x + x, y: area.y + y, w, h };
};

export const drawMark = (ctx: CanvasRenderingContext2D, mark: Mark, area: Box): void => {
  const at = placeMark(mark.stamp, area, mark.settings);
  if (!at) return;
  ctx.save();
  ctx.globalAlpha = mark.settings.opacity / 100;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(mark.stamp, at.x, at.y, at.w, at.h);
  ctx.restore();
};

/** A saved picture ("logo" or "stamp"), or null if there is none. */
export const loadMark = async (which: "logo" | "stamp"): Promise<ImageBitmap | null> => {
  const bytes = await invoke<ArrayBuffer | null>("mark_picture", { which });
  if (!bytes || !bytes.byteLength) return null;
  return createImageBitmap(new Blob([bytes], { type: "image/png" }));
};

const FONT = '600 120px "Segoe UI", "Nirmala UI", system-ui, sans-serif';

/** Logo left, text right, on a transparent picture as small as possible. */
export const composeStamp = (logo: CanvasImageSource & { width: number; height: number } | null, text: string, color: string): HTMLCanvasElement | null => {
  const words = text.trim();
  if (!logo && !words) return null;
  const c = document.createElement("canvas");
  const g = c.getContext("2d")!;
  g.font = FONT;
  const lines = words ? words.split("\n") : [];
  const textW = Math.ceil(Math.max(0, ...lines.map((l) => g.measureText(l).width)));
  const textH = lines.length * 150;
  const logoH = logo ? Math.max(200, textH) : 0;
  const logoW = logo ? Math.round((logo.width / logo.height) * logoH) : 0;
  const pad = 12; // room for the shadow
  const gap = logo && words ? 44 : 0;
  c.width = Math.min(4000, logoW + gap + textW + pad * 2);
  c.height = Math.max(logoH, textH) + pad * 2;
  if (logo) {
    g.imageSmoothingQuality = "high";
    g.drawImage(logo, pad, (c.height - logoH) / 2, logoW, logoH);
  }
  g.font = FONT; // resizing the canvas forgets it
  g.textBaseline = "middle";
  g.fillStyle = color;
  // Readable on any background: a soft edge of the opposite brightness.
  const n = Number.parseInt(color.slice(1), 16);
  const bright = ((n >> 16) & 255) * 0.3 + ((n >> 8) & 255) * 0.59 + (n & 255) * 0.11 > 128;
  g.shadowColor = bright ? "rgba(0,0,0,.55)" : "rgba(255,255,255,.6)";
  g.shadowBlur = 10;
  lines.forEach((l, i) => g.fillText(l, pad + logoW + gap, c.height / 2 + (i - (lines.length - 1) / 2) * 150));
  // Large enough for a 4K video, small enough to load quickly.
  const k = Math.min(1, 1400 / c.width);
  if (k === 1) return c;
  const out = document.createElement("canvas");
  out.width = Math.round(c.width * k);
  out.height = Math.round(c.height * k);
  const o = out.getContext("2d")!;
  o.imageSmoothingQuality = "high";
  o.drawImage(c, 0, 0, out.width, out.height);
  return out;
};

export const toPng = async (c: HTMLCanvasElement): Promise<Uint8Array> => {
  const blob = await new Promise<Blob>((done, fail) => c.toBlob((b) => (b ? done(b) : fail(new Error("PNG"))), "image/png"));
  return new Uint8Array(await blob.arrayBuffer());
};
