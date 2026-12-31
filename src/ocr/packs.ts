/**
 * The text reader is not part of the installer: the engine and the languages
 * are downloaded once, when first needed, and kept in the app's own storage.
 * After that everything works offline and no picture ever leaves the computer.
 */
import manifest from "../../ocr/manifest.json";

/** "ur" is Urdu in the plain Naskh style, "un" in the slanted Nastaliq style. */
export type LangId = "la" | "bn" | "hi" | "ur" | "un" | "ar";
export type PackId = "engine" | LangId;
type Pack = { file: string; size: number; sha256: string };

export const LANGS: readonly { id: LangId; name: string; own: string }[] = [
  { id: "la", name: "English, Spanish, math and science signs", own: "∑ ñ" },
  { id: "bn", name: "Bangla", own: "বাংলা" },
  { id: "hi", name: "Hindi", own: "हिन्दी" },
  { id: "ur", name: "Urdu", own: "اردو" },
  { id: "ar", name: "Arabic", own: "العربية" },
];

const PACKS = manifest.packs as Record<PackId, Pack>;
const REPO = "Rakibul-Hashan/oursnip";
/** `ref`: the release that brought these files, so old versions keep working. */
const SOURCES = [
  `https://raw.githubusercontent.com/${REPO}/${manifest.ref}/ocr/`,
  `https://cdn.jsdelivr.net/gh/${REPO}@${manifest.ref}/ocr/`,
  `https://raw.githubusercontent.com/${REPO}/main/ocr/`,
];

/** What a language in the settings needs. */
export const partsOf = (id: LangId): LangId[] => (id === "ur" ? ["ur", "un"] : [id]);

export const packSize = (id: LangId): number => partsOf(id).reduce((n, p) => n + PACKS[p].size, 0);

// ---------------------------------------------------------------- storage --

type Stored = { sha256: string; data: ArrayBuffer };

const withStore = async <T>(mode: IDBTransactionMode, run: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> => {
  const db = await new Promise<IDBDatabase>((resolve, reject) => {
    const open = indexedDB.open("oursnip-ocr", 1);
    open.onupgradeneeded = () => open.result.createObjectStore("packs");
    open.onsuccess = () => resolve(open.result);
    open.onerror = () => reject(open.error);
  });
  try {
    return await new Promise<T>((resolve, reject) => {
      const tx = db.transaction("packs", mode);
      const request = run(tx.objectStore("packs"));
      tx.oncomplete = () => resolve(request.result);
      tx.onabort = tx.onerror = () => reject(tx.error ?? new Error("Could not use the app's storage"));
    });
  } finally {
    db.close();
  }
};

/** Packs that are here and up to date. */
export const installedPacks = async (): Promise<Set<PackId>> => {
  const ids = Object.keys(PACKS) as PackId[];
  const have = await Promise.all(ids.map((id) => withStore<Stored | undefined>("readonly", (s) => s.get(id))));
  return new Set(ids.filter((id, i) => have[i]?.sha256 === PACKS[id].sha256));
};

export const removePack = (id: PackId): Promise<undefined> => withStore("readwrite", (s) => s.delete(id));

/** Unpacked file, or null when it has not been downloaded. */
export const loadPack = async (id: PackId): Promise<Uint8Array<ArrayBuffer> | null> => {
  const found = await withStore<Stored | undefined>("readonly", (s) => s.get(id));
  if (!found || found.sha256 !== PACKS[id].sha256) return null;
  const stream = new Blob([found.data]).stream().pipeThrough(new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
};

// --------------------------------------------------------------- download --

const hex = (buf: ArrayBuffer): string => [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, "0")).join("");

const fetchPack = async (pack: Pack, onBytes: (n: number) => void): Promise<ArrayBuffer> => {
  let problem: unknown;
  for (const base of SOURCES) {
    let got = 0;
    try {
      const res = await fetch(base + pack.file, { cache: "no-store" });
      if (!res.ok || !res.body) throw new Error(`HTTP ${res.status}`);
      const data = new Uint8Array(pack.size);
      for (const reader = res.body.getReader(); ; ) {
        const { done, value } = await reader.read();
        if (done) break;
        if (got + value.length > pack.size) throw new Error("The file is not what was expected");
        data.set(value, got);
        got += value.length;
        onBytes(value.length);
      }
      if (hex(await crypto.subtle.digest("SHA-256", data)) !== pack.sha256) throw new Error("The file is not what was expected");
      return data.buffer;
    } catch (e) {
      onBytes(-got);
      problem = e;
    }
  }
  console.warn("text reader download", problem);
  throw new Error("Could not download the text reader. Check the internet connection and try again.");
};

let running: Promise<void> | null = null;

/** Downloads what is missing. `onProgress`: bytes done and total. */
export const ensurePacks = async (langs: readonly LangId[], onProgress?: (done: number, total: number) => void): Promise<void> => {
  // One download at a time in this window.
  while (running) await running.catch(() => undefined);
  const work = (async () => {
    const have = await installedPacks();
    const missing = (["engine", ...langs] as PackId[]).filter((id) => !have.has(id));
    if (!missing.length) return;
    const total = missing.reduce((n, id) => n + PACKS[id].size, 0);
    let done = 0;
    onProgress?.(0, total);
    // Wait for all of them, so no progress is reported after a failure.
    const results = await Promise.allSettled(
      missing.map(async (id) => {
        const data = await fetchPack(PACKS[id], (n) => onProgress?.((done += n), total));
        await withStore("readwrite", (s) => s.put({ sha256: PACKS[id].sha256, data } satisfies Stored, id));
      }),
    );
    const failed = results.find((r) => r.status === "rejected");
    if (failed) throw failed.reason;
  })();
  running = work;
  try {
    await work;
  } finally {
    if (running === work) running = null;
  }
};
