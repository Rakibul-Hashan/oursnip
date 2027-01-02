import { invoke, type Region, type Settings } from "../shared/api";
import type { Action, Editor } from "./editor";

const toBlob = (canvas: HTMLCanvasElement, type: string, quality?: number): Promise<Blob> =>
  new Promise((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("Encoding failed"))), type, quality),
  );

const encode = async (canvas: HTMLCanvasElement, settings: Settings): Promise<Uint8Array> => {
  const blob =
    settings.format === "jpg"
      ? await toBlob(canvas, "image/jpeg", settings.jpegQuality / 100)
      : await toBlob(canvas, "image/png");
  return new Uint8Array(await blob.arrayBuffer());
};

/** [w u32 LE][h u32 LE][rgba] — raw pixels avoid a PNG round-trip for the clipboard. */
const rawRgba = (canvas: HTMLCanvasElement): Uint8Array => {
  const { width: w, height: h } = canvas;
  const pixels = canvas.getContext("2d")!.getImageData(0, 0, w, h).data;
  const out = new Uint8Array(8 + pixels.length);
  const view = new DataView(out.buffer);
  view.setUint32(0, w, true);
  view.setUint32(4, h, true);
  out.set(pixels, 8);
  return out;
};

type UploadResult = { viewUrl: string; directUrl: string };

/** ImgBB free API (https://api.imgbb.com/). Replaceable by any other host later. */
const uploadToImgbb = async (canvas: HTMLCanvasElement, apiKey: string): Promise<UploadResult> => {
  const form = new FormData();
  form.append("image", await toBlob(canvas, "image/png"), "screenshot.png");
  const res = await fetch(`https://api.imgbb.com/1/upload?key=${encodeURIComponent(apiKey)}`, {
    method: "POST",
    body: form,
  });
  const json = (await res.json().catch(() => null)) as
    | { success?: boolean; data?: { url?: string; url_viewer?: string }; error?: { message?: string } }
    | null;
  if (!res.ok || !json?.success || !json.data?.url) {
    throw new Error(json?.error?.message ?? `Upload failed (HTTP ${res.status})`);
  }
  return { viewUrl: json.data.url_viewer ?? json.data.url, directUrl: json.data.url };
};

const errorText = (e: unknown): string => (e instanceof Error ? e.message : String(e));

export class Actions {
  constructor(
    private readonly editor: Editor,
    private readonly getSettings: () => Settings,
    private readonly close: () => void,
  ) {}

  async run(action: Action): Promise<void> {
    if (action === "close") return this.close();
    if (!this.editor.hasSelection && action !== "copy" && action !== "save") {
      this.editor.toast("Select an area first");
      return;
    }
    this.editor.setBusy(true);
    try {
      switch (action) {
        case "copy":
          await this.copy();
          break;
        case "save":
          await this.save();
          break;
        case "upload":
          await this.upload(false);
          break;
        case "search":
          await this.upload(true);
          break;
        case "print":
          await this.print();
          break;
        case "gif":
        case "video":
          if (this.getSettings().recSetup) this.editor.enterSetup(action, this.getSettings());
          else await this.record(action === "gif" ? "start_gif" : "start_video");
          break;
        case "text":
          this.editor.enterText(this.getSettings());
          break;
        case "start":
          await this.startFromSetup();
          break;
        case "window":
          await this.editor.applySetup();
          await invoke("open_video_picker");
          this.close();
          break;
        case "scroll":
          await this.record("start_scroll");
          break;
      }
    } catch (e) {
      this.editor.toast(errorText(e), 4000);
    } finally {
      this.editor.setBusy(false);
    }
  }

  /**
   * Hand the selected area to Rust, then get out of the way: the recording bar
   * takes over. If Rust refuses (too small, already recording) we stay open.
   */
  private async record(command: "start_gif" | "start_scroll" | "start_video"): Promise<void> {
    const region: Region | null = this.editor.selectionRegion;
    if (!region) return;
    const hide = command === "start_scroll" ? undefined : this.editor.hiddenParts;
    await invoke(command, { region, hide });
    this.close();
  }

  /** "Start" in the options bar. */
  private async startFromSetup(): Promise<void> {
    const kind = this.editor.setupKind;
    if (!kind) return;
    await this.editor.applySetup();
    const screen = this.editor.setupScreen;
    if (screen === null) return this.record(kind === "gif" ? "start_gif" : "start_video");
    await invoke("start_video_monitor", { index: screen });
    this.close();
  }

  private async copy(): Promise<void> {
    await invoke("copy_image", rawRgba(this.editor.exportCanvas()));
    this.close();
  }

  private async save(): Promise<void> {
    const canvas = this.editor.exportCanvas();
    const bytes = await encode(canvas, this.getSettings());
    const path = await invoke<string | null>("save_image", bytes);
    if (!path) return; // dialog cancelled: keep editing
    if (this.getSettings().copyAfterSave) await invoke("copy_image", rawRgba(canvas));
    this.close();
  }

  private async upload(searchSimilar: boolean): Promise<void> {
    const key = this.getSettings().imgbbApiKey.trim();
    if (!key) {
      const msg = document.createElement("span");
      msg.textContent = "Upload needs a free ImgBB API key. ";
      const link = document.createElement("button");
      link.className = "toast-link";
      link.textContent = "Open Settings";
      link.addEventListener("click", () => {
        void invoke("open_settings");
        this.close();
      });
      msg.append(link);
      this.editor.toast(msg, 5000);
      return;
    }
    this.editor.toast("Uploading…", 0);
    const { viewUrl, directUrl } = await uploadToImgbb(this.editor.exportCanvas(), key);
    await invoke("copy_text", { text: viewUrl });
    if (searchSimilar) {
      await invoke("open_url", { url: `https://lens.google.com/uploadbyurl?url=${encodeURIComponent(directUrl)}` });
      this.close();
      return;
    }
    this.editor.toast(this.linkPanel(viewUrl), 0);
  }

  private linkPanel(url: string): HTMLElement {
    const box = document.createElement("div");
    box.className = "link-panel";
    const label = document.createElement("div");
    label.textContent = "Link copied to clipboard";
    const input = document.createElement("input");
    input.readOnly = true;
    input.value = url;
    input.addEventListener("focus", () => input.select());
    const row = document.createElement("div");
    row.className = "link-panel__row";
    const open = document.createElement("button");
    open.textContent = "Open";
    open.addEventListener("click", () => void invoke("open_url", { url }));
    const done = document.createElement("button");
    done.textContent = "Done";
    done.addEventListener("click", () => this.close());
    row.append(open, done);
    box.append(label, input, row);
    return box;
  }

  /** Prints only the image via a print-only element (see overlay.css @media print). */
  private async print(): Promise<void> {
    const blob = await toBlob(this.editor.exportCanvas(), "image/png");
    const url = URL.createObjectURL(blob);
    const root = document.getElementById("print-root")!;
    const img = new Image();
    img.src = url;
    await img.decode();
    root.replaceChildren(img);
    const cleanup = (): void => {
      root.replaceChildren();
      URL.revokeObjectURL(url);
    };
    window.addEventListener(
      "afterprint",
      () => {
        cleanup();
        this.close();
      },
      { once: true },
    );
    window.print();
  }
}
