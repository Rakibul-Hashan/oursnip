/** One text-reading thread. See client.ts. */
import createCore from "tesseract.js-core/tesseract-core-simd-lstm.js";
import { Reader, type Line, type TessModule } from "./engine";
import { arrange, findLines, flatten, type Box, type Gray, type Row } from "./layout";
import { loadPack, type LangId } from "./packs";

export type Request =
  | { id: number; type: "warm"; langs: LangId[] }
  | { id: number; type: "layout"; rgba: Uint8ClampedArray; width: number; height: number }
  | { id: number; type: "line"; picture: Gray; order: readonly LangId[]; home: LangId | null };
export type Layout = { boxes: Box[]; pictures: Gray[]; rows: Row[] };
export type Reply = { id: number; error?: string; result?: Layout | Line | null };

let reader: Promise<Reader> | null = null;
const getReader = (): Promise<Reader> =>
  (reader ??= (async () => {
    const wasmBinary = await loadPack("engine");
    if (!wasmBinary) throw new Error("The text reader is not downloaded yet");
    const tess = (await createCore({ wasmBinary, print: () => undefined, printErr: () => undefined })) as TessModule;
    return new Reader(tess, loadPack);
  })().catch((e: unknown) => {
    reader = null; // may work after the download
    throw e;
  }));

const handle = async (r: Request): Promise<Reply["result"]> => {
  switch (r.type) {
    case "warm": {
      const it = await getReader();
      for (const lang of r.langs) await it.ensure(lang);
      return null;
    }
    case "layout": {
      const lines = findLines(flatten(r.rgba, r.width, r.height));
      const boxes = lines.map((l) => l.box);
      return { boxes, pictures: lines.map((l) => l.picture), rows: arrange(boxes) };
    }
    case "line":
      return (await getReader()).readLine(r.picture, r.order, r.home);
  }
};

// One after the other: the engine holds a single picture.
let queue: Promise<void> = Promise.resolve();
self.onmessage = ({ data }: MessageEvent<Request>) => {
  queue = queue.then(async () => {
    let reply: Reply;
    try {
      reply = { id: data.id, result: await handle(data) };
    } catch (e) {
      reply = { id: data.id, error: e instanceof Error ? e.message : String(e) };
    }
    self.postMessage(reply);
  });
};
