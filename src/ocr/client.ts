/**
 * Reads the text in a picture on a few threads. They start when text capture
 * is used and end by themselves, so nothing stays in memory.
 */
import type { Line, Word } from "./engine";
import { compose, type Box } from "./layout";
import type { LangId } from "./packs";
import type { Layout, Reply, Request } from "./worker";

/** A line in picture coordinates. */
export type FoundLine = { box: Box; words: Word[]; text: string; lang: LangId };
export type Found = { text: string; lines: FoundLine[]; langs: LangId[] };

const IDLE_MS = 45_000;
const ORDER_KEY = "ocr.order";
const THREADS = Math.min(4, Math.max(1, Math.floor((navigator.hardwareConcurrency || 4) / 2)));

type Ask = Request extends infer R ? (R extends Request ? Omit<R, "id"> : never) : never;

class Thread {
  private readonly worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  private readonly waiting = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();
  private next = 0;

  constructor() {
    this.worker.onmessage = ({ data }: MessageEvent<Reply>) => {
      const w = this.waiting.get(data.id);
      this.waiting.delete(data.id);
      if (data.error) w?.reject(new Error(data.error));
      else w?.resolve(data.result);
    };
    this.worker.onerror = (e) => this.fail(new Error(e.message || "The text reader stopped"));
  }

  ask<T>(request: Ask, transfer: Transferable[] = []): Promise<T> {
    const id = this.next++;
    return new Promise<T>((resolve, reject) => {
      this.waiting.set(id, { resolve: resolve as (v: unknown) => void, reject });
      this.worker.postMessage({ ...request, id }, transfer);
    });
  }

  end(): void {
    this.worker.terminate();
    this.fail(new Error("The text reader was stopped"));
  }

  private fail(e: Error): void {
    for (const w of this.waiting.values()) w.reject(e);
    this.waiting.clear();
  }
}

let threads: Thread[] = [];
let idle = 0;
/** Only the newest reading counts. */
let turn = 0;

const thread = (i: number): Thread => (threads[i] ??= new Thread());

/** Frees the memory. Also needed after a language was removed. */
export const stopReader = (): void => {
  window.clearTimeout(idle);
  const old = threads;
  threads = [];
  for (const t of old) t?.end();
};

const restIn = (ms: number): void => {
  window.clearTimeout(idle);
  idle = window.setTimeout(stopReader, ms);
};

/** The language used last comes first: most people read one or two. */
const savedOrder = (langs: readonly LangId[]): LangId[] => {
  const last = (localStorage.getItem(ORDER_KEY) ?? "").split(",").filter((l): l is LangId => langs.includes(l as LangId));
  return [...new Set([...last, ...langs])];
};

/** Get ready while the user is still selecting. */
export const warmUp = (langs: readonly LangId[]): void => {
  thread(0)
    .ask({ type: "warm", langs: savedOrder(langs).slice(0, 2) })
    .catch(() => undefined); // not downloaded yet
  restIn(IDLE_MS);
};

/** Null when a newer reading (or `cancelReading`) overtook this one. */
export const readText = async (picture: ImageData, langs: readonly LangId[]): Promise<Found | null> => {
  const mine = ++turn;
  window.clearTimeout(idle);
  try {
    const { data: rgba, width, height } = picture;
    const { boxes, pictures, rows } = await thread(0).ask<Layout>({ type: "layout", rgba, width, height }, [rgba.buffer]);
    if (mine !== turn) return null;

    let order = savedOrder(langs);
    const results: (Line | null)[] = [];
    const all = rows.flatMap((r) => r.cells);
    const take = async (t: Thread, todo: number[]): Promise<void> => {
      for (let i = todo.shift(); i !== undefined && mine === turn; i = todo.shift()) {
        const line = await t.ask<Line | null>({ type: "line", picture: pictures[i]!, order });
        results[i] = line;
        if (line && line.conf > 70) order = [line.lang, ...order.filter((l) => l !== line.lang)];
      }
    };
    // The first line tells the language; then all threads join in.
    await take(thread(0), all.slice(0, 1));
    const rest = all.slice(1);
    const count = Math.min(THREADS, Math.ceil(rest.length / 3));
    await Promise.all(Array.from({ length: count }, (_, i) => take(thread(i), rest)));
    if (mine !== turn) return null;

    localStorage.setItem(ORDER_KEY, order.join(","));
    const kept = results.map((l) => (l && isText(l) ? l : null));
    const lines = all.flatMap((i): FoundLine[] => {
      const l = kept[i];
      const b = boxes[i]!;
      if (!l) return [];
      const words = l.words.map((w) => ({ ...w, box: { ...w.box, x: w.box.x + b.x, y: w.box.y + b.y } }));
      return [{ box: b, words, text: l.text, lang: l.lang }];
    });
    return { text: compose(rows, boxes, kept.map((l) => l?.text)), lines, langs: [...new Set(lines.map((l) => l.lang))] };
  } finally {
    if (mine === turn) restIn(IDLE_MS);
  }
};

export const cancelReading = (): void => {
  turn++;
  restIn(IDLE_MS);
};

/** Icons and lines are read as odd signs with little confidence. */
const isText = (l: Line): boolean => l.conf >= (/[\p{L}\p{N}]/u.test(l.text) ? 28 : 60);
