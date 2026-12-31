/**
 * Finds the lines of text in a piece of the screen. Made for screens, not for
 * scanned paper: panels of any colour side by side, buttons, small letters.
 *
 * 1. flatten   dark letters on white, whatever the colours were
 * 2. blobs     connected dark shapes; frames and rules are dropped
 * 3. findLines shapes that stand next to each other
 * 4. arrange   reading order: columns, rows, tables
 */
export type Box = { x: number; y: number; w: number; h: number };
export type Gray = { width: number; height: number; data: Uint8Array };
/** One line, cut out: only its own letters are in the picture. */
export type LinePicture = { box: Box; picture: Gray };
/** Lines at the same height, from left to right. `gap`: an empty line goes before it. */
export type Row = { cells: number[]; gap: boolean };

/** Neighbouring pixels this close belong to the same surface (also gradients). */
const SAME = 4;
/** A surface has room for a square of this size somewhere. Letters do not. */
const SOLID = 10;
/** Darker than this counts as part of a letter. */
const INK = 186;
/** Share of the ink that counts as dirt. */
const NOISE = 0.1;
/** Borders are pale and thin; this keeps them in one piece. */
const FAINT = 238;

const median = (values: number[]): number => {
  if (!values.length) return 0;
  values.sort((a, b) => a - b);
  return values[values.length >> 1]!;
};

// ------------------------------------------------------------- 1. flatten --

type Rgba = Uint8Array | Uint8ClampedArray;

const near = (px: Uint32Array, c: Rgba, a: number, b: number): boolean => {
  if (px[a] === px[b]) return true; // nearly always, on a screen
  const i = a * 4;
  const j = b * 4;
  const r = c[i]! - c[j]!;
  const g = c[i + 1]! - c[j + 1]!;
  const l = c[i + 2]! - c[j + 2]!;
  return r <= SAME && r >= -SAME && g <= SAME && g >= -SAME && l <= SAME && l >= -SAME;
};

export const flatten = (rgba: Rgba, w: number, h: number): Gray => {
  const n = w * h;
  // Aligned view, to compare whole pixels.
  const src = rgba.byteOffset % 4 ? rgba.slice() : rgba;
  const px = new Uint32Array(src.buffer, src.byteOffset, n);

  // `from[p]`: the background pixel that belongs to pixel p (+1; 0 = not known yet).
  const from = new Uint32Array(n);
  const queue = new Uint32Array(n);
  let end = 0;
  // Size of the even square that ends at each pixel.
  let above = new Uint8Array(w);
  let row = new Uint8Array(w);
  const solid = Math.max(1, Math.min(SOLID, w >> 1, h >> 1));
  for (let y = 0, p = 0; y < h; y++) {
    for (let x = 0; x < w; x++, p++) {
      let size = 1;
      if (x > 0 && y > 0 && near(px, rgba, p, p - 1) && near(px, rgba, p, p - w)) {
        size = Math.min(solid, Math.min(row[x - 1]!, above[x]!, above[x - 1]!) + 1);
      }
      row[x] = size;
      if (size >= solid) {
        from[p] = p + 1;
        queue[end++] = p;
      }
    }
    const t = above;
    above = row;
    row = t;
  }

  // The rest of each surface …
  for (let i = 0; i < end; i++) {
    const p = queue[i]!;
    const x = p % w;
    for (let k = 0; k < 4; k++) {
      if ((k === 0 && x === 0) || (k === 1 && x === w - 1)) continue;
      const q = k === 0 ? p - 1 : k === 1 ? p + 1 : k === 2 ? p - w : p + w;
      if (q < 0 || q >= n || from[q] !== 0 || !near(px, rgba, p, q)) continue;
      from[q] = q + 1;
      queue[end++] = q;
    }
  }
  const surface = end;
  // … then everything on it: the nearest background first.
  const spread = (): void => {
    for (let i = 0; i < end; i++) {
      const p = queue[i]!;
      const x = p % w;
      const own = from[p]!;
      for (let k = 0; k < 4; k++) {
        if ((k === 0 && x === 0) || (k === 1 && x === w - 1)) continue;
        const q = k === 0 ? p - 1 : k === 1 ? p + 1 : k === 2 ? p - w : p + w;
        if (q < 0 || q >= n || from[q] !== 0) continue;
        from[q] = own;
        queue[end++] = q;
      }
    }
  };

  const differ = (a: number, b: number): boolean =>
    Math.max(
      Math.abs(rgba[a * 4]! - rgba[b * 4]!),
      Math.abs(rgba[a * 4 + 1]! - rgba[b * 4 + 1]!),
      Math.abs(rgba[a * 4 + 2]! - rgba[b * 4 + 2]!),
    ) > 40;
  /** Soft edge between two surfaces: neither letter nor background. */
  const onEdge = (p: number): boolean => {
    const x = p % w;
    let first = -1;
    for (let dy = -2; dy <= 2; dy++) {
      for (let dx = -2; dx <= 2; dx++) {
        const q = p + dy * w + dx;
        if (x + dx < 0 || x + dx >= w || q < 0 || q >= n || from[q] !== q + 1) continue;
        if (first < 0) first = q;
        else if (differ(first, q)) return true;
      }
    }
    return false;
  };

  const data = new Uint8Array(n).fill(255);
  if (surface < n * 0.2) {
    // A photo or video: no even surfaces. Use the brightness, dark side down.
    let sum = 0;
    for (let p = 0; p < n; p++) sum += data[p] = (rgba[p * 4]! * 77 + rgba[p * 4 + 1]! * 150 + rgba[p * 4 + 2]! * 29) >> 8;
    if (sum / n < 110) for (let p = 0; p < n; p++) data[p] = 255 - data[p]!;
    return { width: w, height: h, data: stretch(data) };
  }
  spread();
  for (let k = surface; k < n; k++) {
    const p = queue[k]!;
    if (onEdge(p)) continue;
    const i = p * 4;
    const b = (from[p]! - 1) * 4;
    // The mean of the channels: Windows draws letters with coloured edges
    // (ClearType), and the strongest channel alone would make them too bold.
    const d = Math.abs(rgba[i]! - rgba[b]!) + Math.abs(rgba[i + 1]! - rgba[b + 1]!) + Math.abs(rgba[i + 2]! - rgba[b + 2]!);
    data[p] = 255 - d / 3;
  }
  return { width: w, height: h, data: stretch(data) };
};

/** How dark the ink is: the level that a tenth of the letter pixels pass. */
const inkOf = (data: Uint8Array): number => {
  const hist = new Uint32Array(256);
  for (const v of data) hist[v]!++;
  let total = 0;
  for (let v = 0; v < 225; v++) total += hist[v]!;
  let left = total * 0.1;
  let low = 0;
  while (low < 215 && (left -= hist[low]!) > 0) low++;
  return 255 - low;
};

/** Specks from photo or video compression go, pale ink becomes black. */
const stretch = (data: Uint8Array): Uint8Array => {
  const ink = inkOf(data);
  const noise = ink * NOISE;
  const table = Uint8Array.from({ length: 256 }, (_, v) => {
    const d = ((255 - v - noise) * 255) / (ink - noise);
    return 255 - Math.min(255, Math.max(0, d));
  });
  return data.map((v) => table[v]!);
};

// --------------------------------------------------------------- 2. blobs --

type Blob = Box & { id: number; ink: number };

const blobs = (img: Gray, below: number): { list: Blob[]; ids: Uint32Array } => {
  const { width: w, height: h, data } = img;
  const ids = new Uint32Array(w * h);
  const list: Blob[] = [];
  const stack: number[] = [];
  for (let start = 0; start < data.length; start++) {
    if (ids[start] || data[start]! >= below) continue;
    const id = list.length + 1;
    let x0 = w;
    let x1 = 0;
    let y0 = h;
    let y1 = 0;
    let ink = 0;
    ids[start] = id;
    stack.push(start);
    while (stack.length) {
      const p = stack.pop()!;
      const x = p % w;
      const y = (p - x) / w;
      ink++;
      if (x < x0) x0 = x;
      if (x > x1) x1 = x;
      if (y < y0) y0 = y;
      if (y > y1) y1 = y;
      for (let dy = -1; dy <= 1; dy++) {
        for (let dx = -1; dx <= 1; dx++) {
          const nx = x + dx;
          const ny = y + dy;
          if (nx < 0 || ny < 0 || nx >= w || ny >= h) continue;
          const q = ny * w + nx;
          if (!ids[q] && data[q]! < below) {
            ids[q] = id;
            stack.push(q);
          }
        }
      }
    }
    list.push({ id, x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1, ink });
  }
  return { list, ids };
};

/** Dividing lines and pictures. Bangla and Hindi words hang on one long stroke, so wide alone says nothing. */
const isFrame = (b: Blob, typical: number): boolean =>
  (b.h <= 3 && b.w > typical * 4) || (b.w <= 3 && b.h > typical * 3) || b.h > typical * 9;

// --------------------------------------------------------------- 3. lines --

type Group = { x0: number; y0: number; x1: number; y1: number; parts: Blob[] };

const groupOf = (b: Blob): Group => ({ x0: b.x, y0: b.y, x1: b.x + b.w, y1: b.y + b.h, parts: [b] });

const absorb = (a: Group, b: Group): void => {
  a.x0 = Math.min(a.x0, b.x0);
  a.y0 = Math.min(a.y0, b.y0);
  a.x1 = Math.max(a.x1, b.x1);
  a.y1 = Math.max(a.y1, b.y1);
  a.parts.push(...b.parts);
};

const overlapY = (a: Group, b: Group): number => Math.min(a.y1, b.y1) - Math.max(a.y0, b.y0);
const gapX = (a: Group, b: Group): number => Math.max(a.x0, b.x0) - Math.min(a.x1, b.x1);

const groupLines = (all: Blob[], ids: Uint32Array, img: Gray): Group[] => {
  // Dots and accents would pull the typical letter height down.
  const letters = all.filter((b) => b.h >= 5 && b.w >= 2 && b.h < img.height * 0.9);
  const typical = Math.max(6, median((letters.length ? letters : all).map((b) => b.h)));
  const kept = all.filter((b) => {
    if (b.ink < 2) return false;
    if (!isFrame(b, typical)) return true;
    erase(b, ids, img);
    return false;
  });

  const isBig = (b: Blob): boolean => b.h >= typical * 0.6;
  const lines = kept.filter(isBig).map(groupOf);
  const small = kept.filter((b) => !isBig(b)).map(groupOf);

  /** Same line: next to each other, at about the same height. */
  const joins = (a: Group, b: Group): boolean => {
    const ha = a.y1 - a.y0;
    const hb = b.y1 - b.y0;
    const low = Math.min(ha, hb);
    const high = Math.max(ha, hb);
    if (high > low * 3.2 || overlapY(a, b) < low * 0.5) return false;
    return gapX(a, b) <= Math.max(typical, Math.min(high, low * 2)) * 1.6;
  };
  mergeAll(lines, joins);

  // Dots, accents, commas, minus signs: to the nearest line.
  const loose: Group[] = [];
  for (const s of small) {
    let best: Group | null = null;
    let bestCost = Infinity;
    for (const l of lines) {
      const h = l.y1 - l.y0;
      const dx = Math.max(0, gapX(l, s));
      const dy = Math.max(0, -overlapY(l, s));
      const cost = dx + dy * 2;
      if (dx <= Math.max(h, typical) * 1.3 && dy <= h * 0.45 && cost < bestCost) {
        best = l;
        bestCost = cost;
      }
    }
    if (best) absorb(best, s);
    else loose.push(s);
  }
  // A row of small signs on its own, such as "= − ·".
  mergeAll(loose, (a, b) => overlapY(a, b) > -typical * 0.4 && gapX(a, b) <= typical * 1.35);
  for (const l of loose) {
    // Not the crumbs of a thin border.
    const solid = l.parts.reduce((n, b) => n + b.ink, 0) >= l.parts.length * 4;
    if (solid && l.x1 - l.x0 >= typical * 0.5 && l.y1 - l.y0 <= typical) lines.push(l);
  }
  mergeAll(lines, joins);
  // Slanted writing (Nastaliq): a piece high or low inside the band of a longer line.
  mergeAll(lines, (a, b) => {
    const [long, short] = a.x1 - a.x0 > b.x1 - b.x0 ? [a, b] : [b, a];
    if (short.x1 - short.x0 > (long.x1 - long.x0) * 0.6) return false;
    return overlapY(a, b) >= (short.y1 - short.y0) * 0.7 && gapX(a, b) <= (long.y1 - long.y0) * 0.5;
  });
  return lines.filter((l) => l.y1 - l.y0 >= 4 && l.x1 - l.x0 >= 3);
};

const mergeAll = (groups: Group[], joins: (a: Group, b: Group) => boolean): void => {
  let changed = true;
  while (changed) {
    changed = false;
    groups.sort((a, b) => a.x0 - b.x0);
    for (let i = 0; i < groups.length; i++) {
      const a = groups[i]!;
      for (let k = i + 1; k < groups.length; k++) {
        if (!joins(a, groups[k]!)) continue;
        absorb(a, groups[k]!);
        groups.splice(k, 1);
        k = i;
        changed = true;
      }
    }
  }
};

const erase = (b: Blob, ids: Uint32Array, img: Gray): void => {
  for (let y = b.y; y < b.y + b.h; y++) {
    for (let x = b.x; x < b.x + b.w; x++) {
      const p = y * img.width + x;
      if (ids[p] === b.id) img.data[p] = 255;
    }
  }
};

/** Outlines around other things: buttons, fields, cards, tables. */
const dropBorders = (img: Gray): void => {
  const { list, ids } = blobs(img, FAINT);
  const typical = Math.max(6, median(list.filter((b) => b.h >= 5 && b.w >= 2).map((b) => b.h)));
  for (const b of list) {
    if (b.h < typical * 1.5 || b.w < typical * 1.5 || b.ink > b.w * b.h * 0.3) continue;
    // Letters are never drawn along all four sides of their box.
    const rim = Math.max(2, Math.round(typical * 0.3));
    const has = (x: number, y: number): boolean => ids[y * img.width + x] === b.id;
    const share = (length: number, hit: (at: number, depth: number) => boolean): number => {
      let n = 0;
      for (let at = 0; at < length; at++) {
        for (let depth = 0; depth < rim; depth++) {
          if (!hit(at, depth)) continue;
          n++;
          break;
        }
      }
      return n / length;
    };
    const right = b.x + b.w - 1;
    const bottom = b.y + b.h - 1;
    if (
      share(b.w, (at, d) => has(b.x + at, b.y + d)) < 0.35 ||
      share(b.w, (at, d) => has(b.x + at, bottom - d)) < 0.35 ||
      share(b.h, (at, d) => has(b.x + d, b.y + at)) < 0.35 ||
      share(b.h, (at, d) => has(right - d, b.y + at)) < 0.35
    )
      continue;
    const inside = list.filter((c) => c !== b && c.x > b.x && c.y > b.y && c.x + c.w < b.x + b.w && c.y + c.h < b.y + b.h).length;
    if (inside >= 1) erase(b, ids, img);
  }
};

export const findLines = (img: Gray): LinePicture[] => {
  dropBorders(img);
  const { list, ids } = blobs(img, INK);
  if (!list.length || list.length > 60_000) return [];
  const groups = groupLines(list, ids, img);
  // Which line each blob belongs to, so neighbours can be left out of the cut.
  const owner = new Int32Array(list.length + 1).fill(-1);
  groups.forEach((g, i) => g.parts.forEach((b) => (owner[b.id] = i)));
  return groups.map((g, i) => {
    const x0 = Math.max(0, g.x0 - 1);
    const y0 = Math.max(0, g.y0 - 1);
    const w = Math.min(img.width, g.x1 + 1) - x0;
    const h = Math.min(img.height, g.y1 + 1) - y0;
    const data = new Uint8Array(w * h);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const p = (y + y0) * img.width + x + x0;
        const id = ids[p]!;
        data[y * w + x] = id && owner[id] !== i ? 255 : img.data[p]!;
      }
    }
    return { box: { x: x0, y: y0, w, h }, picture: { width: w, height: h, data: stretch(data) } };
  });
};

// ------------------------------------------------------------- 4. arrange --

const RTL = /[\u0590-\u08ff\ufb1d-\ufeff]/g;
const isRtl = (s: string): boolean => (s.match(RTL)?.length ?? 0) > s.replace(/\s/g, "").length / 2;

/** The text of the whole picture. Columns of a table are kept apart with tabs. */
export const compose = (rows: readonly Row[], boxes: readonly Box[], texts: readonly (string | undefined)[]): string => {
  let out = "";
  for (const row of rows) {
    const cells = row.cells.filter((i) => texts[i]);
    if (!cells.length) continue;
    if (cells.filter((i) => isRtl(texts[i]!)).length > cells.length / 2) cells.reverse();
    let line = "";
    cells.forEach((i, c) => {
      if (c) {
        const a = boxes[cells[c - 1]!]!;
        const b = boxes[i]!;
        const space = Math.max(a.x, b.x) - Math.min(a.x + a.w, b.x + b.w);
        line += space > 2.2 * Math.min(a.h, b.h) ? "\t" : " ";
      }
      line += texts[i]!;
    });
    out += (out ? (row.gap ? "\n\n" : "\n") : "") + line;
  }
  return out;
};

const sameRow = (a: Box, b: Box): boolean =>
  Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y) > Math.min(a.h, b.h) * 0.5;

/** Empty stretches between the boxes along one axis, as [from, to]. */
const gaps = (spans: [number, number][]): [number, number][] => {
  const out: [number, number][] = [];
  spans.sort((a, b) => a[0] - b[0]);
  let end = spans[0]?.[1] ?? 0;
  for (const [from, to] of spans) {
    if (from > end) out.push([end, from]);
    end = Math.max(end, to);
  }
  return out;
};

export const arrange = (boxes: readonly Box[]): Row[] => {
  if (!boxes.length) return [];
  const typical = median(boxes.map((b) => b.h));
  const at = (i: number): Box => boxes[i]!;
  const blocks: number[][] = [];

  const split = (set: number[]): void => {
    if (set.length > 3) {
      // Columns: an empty strip from top to bottom, unless it is a table.
      const gutter = gaps(set.map((i) => [at(i).x, at(i).x + at(i).w])).filter(([a, b]) => b - a >= typical * 1.2);
      for (const [a] of gutter.sort((p, q) => q[1] - q[0] - (p[1] - p[0]))) {
        const left = set.filter((i) => at(i).x < a);
        const right = set.filter((i) => at(i).x >= a);
        // In a table nearly everything has a neighbour at the same height.
        const paired = (a: number[], b: number[]): boolean =>
          a.filter((i) => b.some((k) => sameRow(at(i), at(k)))).length >= a.length * 0.75;
        const table = paired(left, right) && paired(right, left);
        if (Math.min(left.length, right.length) < 2 || table) continue;
        split(left);
        split(right);
        return;
      }
    }
    // Otherwise the widest empty band across, if it is clearly wider than between lines.
    const bands = gaps(set.map((i) => [at(i).y, at(i).y + at(i).h]));
    const usual = median(bands.map(([a, b]) => b - a));
    const widest = bands.reduce<[number, number] | null>((w, g) => (!w || g[1] - g[0] > w[1] - w[0] ? g : w), null);
    if (widest && set.length > 1 && widest[1] - widest[0] > Math.max(usual * 1.5, typical * 0.8)) {
      split(set.filter((i) => at(i).y < widest[0]));
      split(set.filter((i) => at(i).y >= widest[0]));
      return;
    }
    blocks.push(set);
  };
  split(boxes.map((_, i) => i));

  const out: Row[] = [];
  for (const block of blocks) {
    const rows: number[][] = [];
    for (const i of [...block].sort((a, b) => at(a).y + at(a).h / 2 - at(b).y - at(b).h / 2)) {
      const row = rows.at(-1);
      if (row && row.some((k) => sameRow(at(k), at(i)))) row.push(i);
      else rows.push([i]);
    }
    rows.forEach((cells, r) => {
      cells.sort((a, b) => at(a).x - at(b).x);
      out.push({ cells, gap: r === 0 && out.length > 0 });
    });
  }
  return out;
};

// ------------------------------------------------------------ line images --

/** Catmull-Rom (bicubic) resize of a small picture. */
export const resize = (img: Gray, scale: number): Gray => {
  if (scale === 1) return img;
  // Resizes the width and transposes; two passes resize both.
  const pass = (src: Uint8Array, sw: number, sh: number, dw: number): Uint8Array => {
    const out = new Uint8Array(dw * sh);
    const c = (v: number): number => Math.min(sw - 1, Math.max(0, v));
    for (let x = 0; x < dw; x++) {
      const pos = (x + 0.5) / scale - 0.5;
      const i = Math.floor(pos);
      const t = pos - i;
      const k0 = ((-0.5 * t + 1) * t - 0.5) * t;
      const k1 = (1.5 * t - 2.5) * t * t + 1;
      const k2 = ((-1.5 * t + 2) * t + 0.5) * t;
      const k3 = (0.5 * t - 0.5) * t * t;
      const [a, b, d, e] = [c(i - 1), c(i), c(i + 1), c(i + 2)];
      for (let y = 0; y < sh; y++) {
        const r = y * sw;
        const v = src[r + a]! * k0 + src[r + b]! * k1 + src[r + d]! * k2 + src[r + e]! * k3;
        out[x * sh + y] = v < 0 ? 0 : v > 255 ? 255 : v + 0.5;
      }
    }
    return out;
  };
  const width = Math.max(1, Math.round(img.width * scale));
  const height = Math.max(1, Math.round(img.height * scale));
  return { width, height, data: pass(pass(img.data, img.width, img.height, width), img.height, width, height) };
};

/** White margin: letters at the very edge are read badly. */
export const pad = (img: Gray, by: number): Gray => {
  const width = img.width + 2 * by;
  const data = new Uint8Array(width * (img.height + 2 * by)).fill(255);
  for (let y = 0; y < img.height; y++) data.set(img.data.subarray(y * img.width, (y + 1) * img.width), (y + by) * width + by);
  return { width, height: img.height + 2 * by, data };
};

/** The size the models read best. */
export const scaleOf = (height: number): number => (height < 34 ? 2 : height < 70 ? 1 : 56 / height);
