export type Point = { x: number; y: number };
export type Rect = { x: number; y: number; w: number; h: number };
export type Handle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";

export const HANDLES: readonly Handle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];

export const clamp = (v: number, min: number, max: number): number => Math.min(max, Math.max(min, v));

export const rectFromPoints = (a: Point, b: Point): Rect => ({
  x: Math.min(a.x, b.x),
  y: Math.min(a.y, b.y),
  w: Math.abs(b.x - a.x),
  h: Math.abs(b.y - a.y),
});

export const roundRect = (r: Rect): Rect => {
  const x = Math.round(r.x);
  const y = Math.round(r.y);
  return { x, y, w: Math.round(r.x + r.w) - x, h: Math.round(r.y + r.h) - y };
};

export const contains = (r: Rect, p: Point): boolean =>
  p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.h;

/** Keep a rect fully inside a W×H area without changing its size (used for moving). */
export const keepInside = (r: Rect, W: number, H: number): Rect => {
  const w = Math.min(r.w, W);
  const h = Math.min(r.h, H);
  return { x: clamp(r.x, 0, W - w), y: clamp(r.y, 0, H - h), w, h };
};

/** Intersect with the screen (used for creating/resizing). */
export const clipToScreen = (r: Rect, W: number, H: number): Rect => {
  const x1 = clamp(r.x, 0, W);
  const y1 = clamp(r.y, 0, H);
  const x2 = clamp(r.x + r.w, 0, W);
  const y2 = clamp(r.y + r.h, 0, H);
  return { x: x1, y: y1, w: x2 - x1, h: y2 - y1 };
};

export const handlePoint = (r: Rect, h: Handle): Point => {
  const cx = r.x + r.w / 2;
  const cy = r.y + r.h / 2;
  const right = r.x + r.w;
  const bottom = r.y + r.h;
  switch (h) {
    case "nw": return { x: r.x, y: r.y };
    case "n": return { x: cx, y: r.y };
    case "ne": return { x: right, y: r.y };
    case "e": return { x: right, y: cy };
    case "se": return { x: right, y: bottom };
    case "s": return { x: cx, y: bottom };
    case "sw": return { x: r.x, y: bottom };
    case "w": return { x: r.x, y: cy };
  }
};

export const HANDLE_CURSOR: Record<Handle, string> = {
  nw: "nwse-resize", se: "nwse-resize",
  ne: "nesw-resize", sw: "nesw-resize",
  n: "ns-resize", s: "ns-resize",
  e: "ew-resize", w: "ew-resize",
};

/** Resize by dragging a handle; edges may cross (the rect flips naturally). */
export const resizeRect = (orig: Rect, h: Handle, dx: number, dy: number): Rect => {
  let x1 = orig.x;
  let y1 = orig.y;
  let x2 = orig.x + orig.w;
  let y2 = orig.y + orig.h;
  if (h.includes("w")) x1 += dx;
  if (h.includes("e")) x2 += dx;
  if (h.includes("n")) y1 += dy;
  if (h.includes("s")) y2 += dy;
  return rectFromPoints({ x: x1, y: y1 }, { x: x2, y: y2 });
};

/** Shift-constrain a line to 45° steps. */
export const snap45 = (a: Point, b: Point): Point => {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const angle = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4);
  const len = Math.hypot(dx, dy);
  return { x: a.x + Math.cos(angle) * len, y: a.y + Math.sin(angle) * len };
};

/** Shift-constrain a box to a square. */
export const snapSquare = (a: Point, b: Point): Point => {
  const size = Math.max(Math.abs(b.x - a.x), Math.abs(b.y - a.y));
  return { x: a.x + Math.sign(b.x - a.x || 1) * size, y: a.y + Math.sign(b.y - a.y || 1) * size };
};
