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
const LINE = 7;
const WORD = 8;
/** Result level: words. */
const RIL_WORD = 3;
const MARGIN = 10;

/** Sure enough to not try another model. A wrong model stays far below this. */
const SURE = 82;
/** The models trained for this app are more modest. */
const SURE_OWN = 70;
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

const tidy = (s: string): string =>
  s
    // "অড্ার" cannot be written; the hook above the letter (reph) was meant: "অর্ডার".
    .replace(/([\u0995-\u09b9\u09dc-\u09df])\u09cd(?=[\u09be-\u09cc])/g, "\u09b0\u09cd$1")
    .replace(/([\u0915-\u0939])\u094d(?=[\u093e-\u094c])/g, "\u0930\u094d$1")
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
      const text = tidy(it.GetUTF8Text(RIL_WORD) ?? "");
      if (text) words.push({ text, conf: it.Confidence(RIL_WORD), box: this.boxOf(it, RIL_WORD) });
    } while (it.Next(RIL_WORD));
    this.tess.destroy(it);
    return words.length ? finish(lang, words) : null;
  }

  /** `order`: the languages to try, the most likely first. */
  async readLine(line: Gray, order: readonly LangId[]): Promise<Line | null> {
    this.setLine(line);
    let best: Line | null = null;
    const tried = new Set<LangId>();
    const attempt = async (lang: LangId): Promise<void> => {
      if (tried.has(lang) || !order.includes(lang) || !(await this.ensure(lang))) return;
      tried.add(lang);
      const line = this.read(lang);
      if (!line || (lang !== "la" && count(line.text, OWN[lang]) < line.text.replace(/\s/g, "").length * 0.3)) return;
      if (!best || beats(line, best)) best = line;
    };
    const current = (): Line | null => best;
    for (const lang of order) {
      await attempt(lang);
      const found = current();
      if (!found || found.conf < (found.lang === "la" || found.lang === "un" ? SURE_OWN : SURE)) continue;
      for (const rival of RIVALS[found.lang] ?? []) await attempt(rival);
      break;
    }
    const found = current();
    if (!found) return null;
    const { words, ...rest } = finish(found.lang, plainC((await this.mend(found, order)).words));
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

const count = (s: string, re: RegExp): number => s.match(re)?.length ?? 0;

const beats = (a: Line, b: Line): boolean => {
  if ((a.lang === "ar") !== (b.lang === "ar") && RIVALS[a.lang] && RIVALS[b.lang] && a.conf > 60 && b.conf > 60) {
    const [ur, ar] = a.lang === "ar" ? [b, a] : [a, b];
    const lead = count(ur.text, URDU_ONLY) - count(ar.text, ARABIC_ONLY);
    if (lead !== 0) return (lead > 0 ? ur : ar) === a;
  }
  return a.conf > b.conf;
};

/** ℂ (complex numbers) looks like C; it only makes sense after a set sign. */
const plainC = (words: Word[]): Word[] =>
  words.map((w, i) => (w.text.includes("ℂ") && !/[∈∉⊂⊃⊆⊇]$/.test(words[i - 1]?.text ?? "") ? { ...w, text: w.text.replaceAll("ℂ", "C") } : w));

const finish = (lang: LangId, words: Word[]): Line => {
  // Long words say more than single characters.
  const letters = words.reduce((n, w) => n + w.text.length, 0);
  const conf = words.reduce((n, w) => n + w.conf * w.text.length, 0) / letters;
  return { lang, words, conf, text: words.map((w) => w.text).join(" ") };
};
