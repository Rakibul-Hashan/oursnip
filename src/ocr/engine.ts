/**
 * Reads text from a picture with Tesseract (WebAssembly). No DOM in here: it
 * runs inside the workers and, for tests, in Node.
 *
 * Every line is read by the model that is most sure about it, so a page may mix
 * languages and nobody has to pick one first.
 */
import { pad, resize, scaleOf, type Box, type Gray } from "./layout";
import type { LangId } from "./packs";

export type Word = { text: string; box: Box; conf: number };
export type Line = { text: string; conf: number; lang: LangId; words: Word[] };

/** The part of the Emscripten module that is used. */
type Corners = { x0: number; y0: number; x1: number; y1: number };
type OutParams = { i32(name: keyof Corners): number; get(): Corners };
type ResultPtr = {
  BoundingBox(level: number, x0: number, y0: number, x1: number, y1: number): boolean;
  Confidence(level: number): number;
  GetUTF8Text(level: number): string | null;
  Next(level: number): boolean;
};
type Api = {
  Init(path: string, lang: string, oem: number): number;
  SetVariable(name: string, value: string): boolean;
  SetPageSegMode(mode: number): void;
  SetImageFile(exif: number, angle: number): number;
  SetRectangle(x: number, y: number, w: number, h: number): void;
  SetSourceResolution(ppi: number): void;
  Recognize(monitor: null): number;
  GetIterator(): ResultPtr;
};
export type TessModule = {
  FS: { writeFile(path: string, data: Uint8Array): void; unlink(path: string): void };
  TessBaseAPI: new () => Api;
  pointerHelper: new () => OutParams;
  destroy(o: unknown): void;
  getPointer(o: unknown): number;
};

const LSTM_ONLY = 1;
/** Page modes: one line exactly as it is, one word. */
const LINE = 13;
const WORD = 8;
/** Result level: words. */
const RIL_WORD = 3;
const MARGIN = 10;

/** Sure enough to not try another model. A wrong model stays far below this. */
const SURE = 82;
/** Words below this are read again with the other script on the page. */
const DOUBTFUL = 62;
/** Same script: being sure is not enough, the other one may be the right one. */
const RIVALS: Partial<Record<LangId, readonly LangId[]>> = { ar: ["ur"], ur: ["ar"], un: ["ur", "ar"] };
/** The letters each model is for. Digits and signs alone prove nothing. */
const OWN: Record<LangId, RegExp> = {
  la: /\p{Script=Latin}|\p{Script=Greek}/gu,
  bn: /\p{Script=Bengali}/gu,
  hi: /\p{Script=Devanagari}/gu,
  ur: /\p{Script_Extensions=Arabic}/gu,
  un: /\p{Script_Extensions=Arabic}/gu,
  ar: /\p{Script_Extensions=Arabic}/gu,
};
/** Letters that only one of the two uses. */
const URDU_ONLY = /[ٹڈڑںےپچگ۔]/g;
const ARABIC_ONLY = /[أإةىًٌٍ]/g;

const MIRROR: Record<string, string> = { "(": ")", ")": "(", "[": "]", "]": "[", "{": "}", "}": "{", "«": "»", "»": "«", "<": ">", ">": "<" };

/**
 * A right-to-left line that starts with a Latin word or a number is sometimes
 * taken for a left-to-right one. Its words then come in the order of the screen;
 * turn that around, but keep neighbouring Latin words together.
 */
const turned = (words: Word[]): Word[] => {
  const out: Word[] = [];
  let latin: Word[] = [];
  for (const w of [...words].reverse()) {
    if (/[A-Za-z]/.test(w.text)) {
      latin.unshift(w);
      continue;
    }
    out.push(...latin, w);
    latin = [];
  }
  return [...out, ...latin];
};

const middle = (w: Word): number => w.box.x + w.box.w / 2;

/** Order, brackets and numbers of an Arabic or Urdu line. */
const rtlLine = (words: Word[]): Word[] => {
  const asSeen = words.length > 1 && middle(words[0]!) < middle(words.at(-1)!);
  const list = words.map((w) => ({ ...w, text: rtlText(w.text) }));
  return asSeen ? turned(list) : list;
};

/** The Arabic and Urdu models give what they see; this gives what to write. */
const rtlText = (word: string): string => {
  const w = word
    .replace(/[\u200e\u200f\u202a-\u202e]/g, "")
    // Vowel signs come after their letter.
    .replace(/([\u064b-\u0652\u0670]+)([\u0620-\u064a\u066e-\u06d3])/g, "$2$1");
  if (!/[A-Za-z]/.test(w)) return w.replace(/[()[\]{}«»<>]/g, (c) => MIRROR[c]!);
  // "(PDF" at the edge of a Latin word belongs to the text around it.
  if (/^[([{]/.test(w) && !/[)\]}]/.test(w)) return w.slice(1) + MIRROR[w[0]!]!;
  if (/[)\]}]$/.test(w) && !/[([{]/.test(w)) return MIRROR[w.at(-1)!]! + w.slice(0, -1);
  return w;
};

/** First digit of the scripts that have their own: Bangla, Hindi, Arabic, Urdu. */
const ZEROS = [0x30, 0x9e6, 0x966, 0x660, 0x6f0];
const zeroOf = (c: string): number => ZEROS.find((z) => c.charCodeAt(0) >= z && c.charCodeAt(0) < z + 10) ?? -1;

/** Nobody mixes two kinds of digits in one number: "31/४4/2014" is "31/4/2014". */
const oneScript = (s: string): string =>
  s.replace(/[\d০-৯०-९٠-٩۰-۹](?:[\d০-৯०-९٠-٩۰-۹.,:/-]*[\d০-৯०-९٠-٩۰-۹])?/g, (n) => {
    const votes = new Map<number, number>();
    for (const c of n) if (zeroOf(c) >= 0) votes.set(zeroOf(c), (votes.get(zeroOf(c)) ?? 0) + 1);
    if (votes.size < 2) return n;
    const to = [...votes].sort((a, b) => b[1] - a[1])[0]![0];
    let out = "";
    let last = { zero: -1, value: -1 };
    for (const c of n) {
      const zero = zeroOf(c);
      const value = zero < 0 ? -1 : c.charCodeAt(0) - zero;
      // The same digit read twice, once in each script.
      const twice = value >= 0 && value === last.value && zero !== last.zero;
      if (!twice) out += value < 0 ? c : String.fromCharCode(to + value);
      last = twice ? { zero: -1, value: -1 } : { zero, value };
    }
    return out;
  });

const tidy = (s: string): string =>
  s
    // "অড্ার" cannot be written; the hook above the letter (reph) was meant: "অর্ডার".
    .replace(/([\u0995-\u09b9\u09dc-\u09df])\u09cd(?=[\u09be-\u09cc])/g, "\u09b0\u09cd$1")
    .replace(/([\u0915-\u0939])\u094d(?=[\u093e-\u094c])/g, "\u0930\u094d$1")
    .replace(/\u09f7/g, "\u0964") // the usual full stop "।"
    .replace(/\s+/g, " ")
    .trim();

export class Reader {
  private readonly apis = new Map<LangId, Api>();
  /** Which models already have the current picture. */
  private readonly loaded = new Set<LangId>();

  private img: Gray = { width: 0, height: 0, data: new Uint8Array() };
  private scale = 1;

  constructor(
    private readonly tess: TessModule,
    private readonly model: (lang: LangId) => Promise<Uint8Array | null>,
  ) {}

  /** Loads a model the first time it is needed. False if it is not installed. */
  async ensure(lang: LangId): Promise<boolean> {
    if (this.apis.has(lang)) return true;
    const data = await this.model(lang);
    if (!data) return false;
    const { FS, TessBaseAPI } = this.tess;
    const file = `/${lang}.traineddata`;
    FS.writeFile(file, data);
    const api = new TessBaseAPI();
    const failed = api.Init("/", lang, LSTM_ONLY);
    FS.unlink(file);
    if (failed) throw new Error(`Could not load the "${lang}" model`);
    // The picture is always dark on white.
    api.SetVariable("tessedit_do_invert", "0");
    this.apis.set(lang, api);
    return true;
  }

  /** One line of text; the words come back in the coordinates of `line`. */
  private setLine(line: Gray): void {
    this.scale = scaleOf(line.height);
    const img = pad(resize(line, this.scale), MARGIN);
    const head = new TextEncoder().encode(`P5\n${img.width} ${img.height}\n255\n`);
    const file = new Uint8Array(head.length + img.data.length);
    file.set(head);
    file.set(img.data, head.length);
    this.tess.FS.writeFile("/input", file);
    this.img = img;
    this.loaded.clear();
  }

  private api(lang: LangId): Api {
    const api = this.apis.get(lang);
    if (!api) throw new Error(`No model for "${lang}"`);
    if (!this.loaded.has(lang)) {
      api.SetImageFile(1, 0);
      api.SetSourceResolution(150);
      this.loaded.add(lang);
    }
    return api;
  }

  private boxOf(it: ResultPtr, level: number): Box {
    const out = new this.tess.pointerHelper();
    it.BoundingBox(level, out.i32("x0"), out.i32("y0"), out.i32("x1"), out.i32("y1"));
    const { x0, y0, x1, y1 } = out.get();
    return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
  }

  /** `part`: only this word. */
  private read(lang: LangId, part?: Box): Line | null {
    const api = this.api(lang);
    const { width, height } = this.img;
    const m = 5;
    const x = part ? Math.max(0, part.x - m) : 0;
    const y = part ? Math.max(0, part.y - m) : 0;
    api.SetPageSegMode(part ? WORD : LINE);
    api.SetRectangle(x, y, part ? Math.min(width - x, part.w + 2 * m) : width, part ? Math.min(height - y, part.h + 2 * m) : height);
    if (api.Recognize(null) !== 0) return null;
    const it = api.GetIterator();
    if (!it || !this.tess.getPointer(it)) return null;
    const words: Word[] = [];
    do {
      const text = oneScript(tidy(it.GetUTF8Text(RIL_WORD) ?? ""));
      if (text) words.push({ text, conf: it.Confidence(RIL_WORD), box: this.boxOf(it, RIL_WORD) });
    } while (it.Next(RIL_WORD));
    this.tess.destroy(it);
    if (!words.length) return null;
    return finish(lang, script(lang) === "ar" ? rtlLine(words) : words);
  }

  /**
   * `order`: the languages to try, the most likely first. `home`: the language
   * of the rest of the page; when the letters are unclear, it is the better guess.
   */
  async readLine(line: Gray, order: readonly LangId[], home: LangId | null): Promise<Line | null> {
    this.setLine(line);
    let best: Line | null = null;
    /** Better than nothing. */
    let spare: Line | null = null;
    const tried = new Set<LangId>();
    const attempt = async (lang: LangId): Promise<void> => {
      if (tried.has(lang) || !order.includes(lang) || !(await this.ensure(lang))) return;
      tried.add(lang);
      const line = this.read(lang);
      if (!line) return;
      if (!believable(line)) {
        if (!spare || line.conf > spare.conf) spare = line;
      } else if (!best || beats(line, best, home)) best = line;
    };
    const current = (): Line | null => best;
    for (const lang of order) {
      await attempt(lang);
      const found = current();
      if (!found || found.conf < SURE) continue;
      for (const rival of RIVALS[found.lang] ?? []) await attempt(rival);
      break;
    }
    const found = current() ?? (spare as Line | null);
    if (!found) return null;
    const { words, ...rest } = finish(found.lang, plainSets((await this.mend(found, order)).words));
    const back = (v: number): number => (v - MARGIN) / this.scale;
    return {
      ...rest,
      words: words.map((w) => ({
        ...w,
        box: { x: back(w.box.x), y: back(w.box.y), w: w.box.w / this.scale, h: w.box.h / this.scale },
      })),
    };
  }

  /** "আমার laptop": words the winner was unsure about get a second look. */
  private async mend(line: Line, order: readonly LangId[]): Promise<Line> {
    if (line.words.every((w) => w.conf >= DOUBTFUL)) return line;
    const others: LangId[] = [];
    // In a Latin line the likeliest guest is the other script used on this page.
    for (const l of line.lang === "la" ? order.filter((o) => o !== "la").slice(0, 1) : (["la"] as const)) {
      if (order.includes(l) && (await this.ensure(l))) others.push(l);
    }
    if (!others.length) return line;
    const words = line.words.map((w) => {
      if (w.conf >= DOUBTFUL || w.box.w < 8) return w;
      let pick = w;
      for (const lang of others) {
        const again = this.read(lang, w.box);
        if (again && again.conf >= 68 && count(again.text, OWN[lang]) >= 2 && again.conf > pick.conf + 12) pick = { text: again.text, conf: again.conf, box: w.box };
      }
      return pick;
    });
    return finish(line.lang, words);
  }
}

/** Urdu and Arabic look alike and count as one. */
export const script = (l: LangId): string => (l === "ur" || l === "un" ? "ar" : l);

const count = (s: string, re: RegExp): number => s.match(re)?.length ?? 0;

/**
 * A wrong model turns letters into digits and signs with a few of its own
 * letters in between.
 */
const believable = (l: Line): boolean => {
  if (l.lang === "la") return true;
  const all = l.text.replace(/\s/g, "").length;
  const own = count(l.text, OWN[l.lang]);
  const letters = count(l.text, /[\p{L}\p{M}]/gu);
  if (!letters) return own >= all * 0.4 && l.conf >= 75; // "১২৫০"
  // Dates and prices: few letters are fine if the model is sure.
  return own >= letters * 0.35 && (letters >= all * 0.5 || l.conf >= 68);
};

/** Another language than the rest of the page needs better evidence. */
const FOREIGN = 14;

const beats = (a: Line, b: Line, home: LangId | null): boolean => {
  if ((a.lang === "ar") !== (b.lang === "ar") && RIVALS[a.lang] && RIVALS[b.lang] && a.conf > 60 && b.conf > 60) {
    const [ur, ar] = a.lang === "ar" ? [b, a] : [a, b];
    const lead = count(ur.text, URDU_ONLY) - count(ar.text, ARABIC_ONLY);
    if (lead !== 0) return (lead > 0 ? ur : ar) === a;
  }
  const score = (l: Line): number => l.conf - (home && script(l.lang) !== script(home) ? FOREIGN : 0);
  return score(a) > score(b);
};

/** ℂ, ℚ … (number sets) look like C, Q; they only make sense after a set sign. */
const SETS: Record<string, string> = { "ℂ": "C", "ℚ": "Q", "ℝ": "R", "ℕ": "N", "ℤ": "Z" };
const plainSets = (words: Word[]): Word[] => {
  // A zero with a stroke, as in code, looks like θ. Without other Greek letters it is a zero.
  const text = words.map((w) => w.text).join(" ");
  const zero = !/[α-ηι-ωΓ-Ω∠°π]|sin|cos|tan|dθ/.test(text);
  return words.map((w, i) =>
    /[∈∉⊂⊃⊆⊇]$/.test(words[i - 1]?.text ?? "") ? w : { ...w, text: w.text.replace(/[ℂℚℝℕℤ]/g, (c) => SETS[c]!).replace(/θ/g, zero ? "0" : "θ") },
  );
};

const finish = (lang: LangId, words: Word[]): Line => {
  // Long words say more than single characters.
  const letters = words.reduce((n, w) => n + w.text.length, 0);
  const conf = words.reduce((n, w) => n + w.conf * w.text.length, 0) / letters;
  return { lang, words, conf, text: words.map((w) => w.text).join(" ") };
};
