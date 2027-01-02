import { rectFromPoints, roundRect, type Point, type Rect } from "./geometry";

export type StrokeShape = { kind: "pen" | "marker"; color: string; width: number; points: Point[] };
export type BoxShape = {
  kind: "line" | "arrow" | "rect" | "ellipse" | "pixelate";
  color: string;
  width: number;
  a: Point;
  b: Point;
};
export type TextShape = { kind: "text"; color: string; size: number; at: Point; text: string };
export type Shape = StrokeShape | BoxShape | TextShape;

export const FONT_STACK = '"Segoe UI", system-ui, -apple-system, Arial, sans-serif';
export const TEXT_LINE_HEIGHT = 1.25;

/** The box a text takes up. */
export const textBox = (ctx: CanvasRenderingContext2D, s: TextShape): Rect => {
  ctx.save();
  ctx.font = `${s.size}px ${FONT_STACK}`;
  const lines = s.text.split("\n");
  const w = Math.max(...lines.map((line) => ctx.measureText(line).width));
  ctx.restore();
  return { x: s.at.x, y: s.at.y, w, h: lines.length * s.size * TEXT_LINE_HEIGHT };
};

const strokePath = (ctx: CanvasRenderingContext2D, pts: Point[]): void => {
  const first = pts[0];
  if (!first) return;
  ctx.beginPath();
  ctx.moveTo(first.x, first.y);
  if (pts.length === 1) {
    ctx.lineTo(first.x + 0.01, first.y + 0.01); // draw a dot
  }
  // Quadratic curves through midpoints = smooth freehand line.
  for (let i = 1; i < pts.length - 1; i++) {
    const p = pts[i]!;
    const n = pts[i + 1]!;
    ctx.quadraticCurveTo(p.x, p.y, (p.x + n.x) / 2, (p.y + n.y) / 2);
  }
  const last = pts[pts.length - 1]!;
  if (pts.length > 1) ctx.lineTo(last.x, last.y);
  ctx.stroke();
};

const drawArrow = (ctx: CanvasRenderingContext2D, s: BoxShape): void => {
  const { a, b, width } = s;
  const angle = Math.atan2(b.y - a.y, b.x - a.x);
  const len = Math.hypot(b.x - a.x, b.y - a.y);
  const head = Math.min(Math.max(12, width * 4.5), len * 0.6 || 12);
  const spread = Math.PI / 7;
  // Shaft stops at the head base so the tip stays sharp.
  const base = { x: b.x - Math.cos(angle) * head * 0.8, y: b.y - Math.sin(angle) * head * 0.8 };
  ctx.beginPath();
  ctx.moveTo(a.x, a.y);
  ctx.lineTo(base.x, base.y);
  ctx.stroke();
  ctx.beginPath();
  ctx.moveTo(b.x, b.y);
  ctx.lineTo(b.x - Math.cos(angle - spread) * head, b.y - Math.sin(angle - spread) * head);
  ctx.lineTo(b.x - Math.cos(angle + spread) * head, b.y - Math.sin(angle + spread) * head);
  ctx.closePath();
  ctx.fill();
};

/**
 * Pixelate the area under the box using whatever is already drawn on `ctx`.
 * Downscale into a tiny canvas, then upscale without smoothing (GPU-fast).
 */
const drawPixelate = (ctx: CanvasRenderingContext2D, s: BoxShape, scratch: HTMLCanvasElement): void => {
  const r = roundRect(rectFromPoints(s.a, s.b));
  if (r.w < 2 || r.h < 2) return;
  const block = Math.max(6, s.width * 4);
  const sw = Math.max(1, Math.ceil(r.w / block));
  const sh = Math.max(1, Math.ceil(r.h / block));
  scratch.width = sw;
  scratch.height = sh;
  const sctx = scratch.getContext("2d");
  if (!sctx) return;
  // Source coordinates are raw canvas pixels, so apply the current translation.
  const m = ctx.getTransform();
  sctx.imageSmoothingEnabled = true;
  sctx.drawImage(ctx.canvas, r.x + m.e, r.y + m.f, r.w, r.h, 0, 0, sw, sh);
  const prev = ctx.imageSmoothingEnabled;
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(scratch, 0, 0, sw, sh, r.x, r.y, r.w, r.h);
  ctx.imageSmoothingEnabled = prev;
};

export const drawShape = (ctx: CanvasRenderingContext2D, s: Shape, scratch: HTMLCanvasElement): void => {
  ctx.save();
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.strokeStyle = s.color;
  ctx.fillStyle = s.color;

  switch (s.kind) {
    case "pen":
      ctx.lineWidth = s.width;
      strokePath(ctx, s.points);
      break;
    case "marker":
      // One path at partial alpha so overlaps do not darken, like a highlighter.
      ctx.globalAlpha = 0.38;
      ctx.lineCap = "square";
      ctx.lineWidth = Math.max(10, s.width * 5);
      strokePath(ctx, s.points);
      break;
    case "line":
      ctx.lineWidth = s.width;
      ctx.beginPath();
      ctx.moveTo(s.a.x, s.a.y);
      ctx.lineTo(s.b.x, s.b.y);
      ctx.stroke();
      break;
    case "arrow":
      ctx.lineWidth = s.width;
      drawArrow(ctx, s);
      break;
    case "rect": {
      const r = rectFromPoints(s.a, s.b);
      ctx.lineWidth = s.width;
      ctx.lineJoin = "miter";
      ctx.strokeRect(r.x, r.y, r.w, r.h);
      break;
    }
    case "ellipse": {
      const r = rectFromPoints(s.a, s.b);
      ctx.lineWidth = s.width;
      ctx.beginPath();
      ctx.ellipse(r.x + r.w / 2, r.y + r.h / 2, r.w / 2, r.h / 2, 0, 0, Math.PI * 2);
      ctx.stroke();
      break;
    }
    case "pixelate":
      drawPixelate(ctx, s, scratch);
      break;
    case "text": {
      ctx.font = `${s.size}px ${FONT_STACK}`;
      ctx.textBaseline = "top";
      // Match the textarea: CSS line-height adds half the extra leading above each line.
      const lead = (s.size * (TEXT_LINE_HEIGHT - 1)) / 2;
      s.text.split("\n").forEach((line, i) => {
        ctx.fillText(line, s.at.x, s.at.y + lead + i * s.size * TEXT_LINE_HEIGHT);
      });
      break;
    }
  }
  ctx.restore();
};
