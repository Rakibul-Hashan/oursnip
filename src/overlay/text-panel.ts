/**
 * "Text from screen": the panel with the text that was found, and an invisible
 * layer over the picture, so words can be selected right where they are.
 */
import { invoke, type Settings } from "../shared/api";
import { ICONS, type IconName } from "../shared/icons";
import { cancelReading, readText, warmUp, type Found } from "../ocr/client";
import { ensurePacks, installedPacks, LANGS, partsOf, type LangId } from "../ocr/packs";
import { clamp, type Rect } from "./geometry";

const GAP = 12;
const NAMES: Record<LangId, string> = { la: "Latin", bn: "বাংলা", hi: "हिन्दी", ur: "اردو", un: "اردو", ar: "العربية" };
/** Web addresses have a limit; longer text is cut for search and translate. */
const URL_TEXT = 1500;

const mb = (n: number): string => (n / 1_048_576).toFixed(1);

const button = (icon: IconName, label: string, run: () => void, cls = "btn btn--ghost"): HTMLButtonElement => {
  const b = document.createElement("button");
  b.type = "button";
  b.className = cls;
  b.innerHTML = ICONS[icon];
  b.append(label);
  b.addEventListener("click", run);
  return b;
};

export class TextPanel {
  readonly element = document.createElement("section");
  readonly layer = document.createElement("div");
  private readonly status = document.createElement("span");
  private readonly area = document.createElement("textarea");
  private readonly progress = document.createElement("progress");
  private readonly retry = button("update", "Try again", () => this.again?.(), "btn");
  private readonly joinBtn = button("text", "Join lines", () => this.toggleJoin());
  private readonly actions = document.createElement("div");
  private readonly copyBtn: HTMLButtonElement;
  private again: (() => void) | null = null;
  private found: Found | null = null;
  private joined = false;
  private run = 0;
  private selection: Rect | null = null;
  private k = 1;

  constructor(private readonly close: () => void) {
    this.element.className = "textpanel rim";
    this.element.setAttribute("aria-label", "Text from screen");
    this.layer.className = "textlayer";
    this.status.className = "textpanel__status";
    this.status.setAttribute("role", "status");
    this.area.className = "textpanel__text";
    this.area.spellcheck = false;
    this.area.dir = "auto";
    this.area.setAttribute("aria-label", "Text that was found");
    this.progress.max = 1;

    const head = document.createElement("header");
    head.className = "textpanel__head";
    const chip = document.createElement("span");
    chip.className = "chip";
    chip.dataset.tone = "green";
    chip.innerHTML = ICONS.scanText;
    const x = button("close", "", this.close, "btn btn--ghost textpanel__close");
    x.title = "Close (Esc)";
    x.setAttribute("aria-label", "Close");
    head.append(chip, this.status, x);

    this.copyBtn = button("copy", "Copy", () => void this.copy(true), "btn btn--primary");
    this.copyBtn.title = "Copy (Ctrl+C or Enter)";
    this.joinBtn.title = "One paragraph instead of separate lines";
    this.joinBtn.setAttribute("aria-pressed", "false");
    this.actions.className = "textpanel__actions";
    this.actions.append(
      this.copyBtn,
      this.joinBtn,
      button("search", "Search", () => this.web("https://www.google.com/search?q=")),
      button("globe", "Translate", () => this.web("https://translate.google.com/?sl=auto&op=translate&text=")),
    );
    this.element.append(head, this.progress, this.area, this.retry, this.actions);
    for (const box of [this.element, this.layer]) box.addEventListener("pointerdown", (e) => e.stopPropagation());
    this.hide();
  }

  get isOpen(): boolean {
    return !this.element.hidden;
  }

  /** Load the engine while the user is still selecting, if it is there. */
  prepare(settings: Settings): void {
    warmUp(langsOf(settings));
  }

  /** `picture`: what is selected, in screen pixels. */
  async read(picture: ImageData, settings: Settings): Promise<void> {
    const mine = ++this.run;
    const langs = langsOf(settings);
    this.again = () => void this.read(new ImageData(copy, picture.width, picture.height), settings);
    // The pixels are handed over to the reader; keep a copy for "Try again".
    const copy = new Uint8ClampedArray(picture.data);
    this.found = null;
    this.element.hidden = false;
    this.show("busy", "Reading…");
    this.layer.replaceChildren();
    this.place();
    try {
      await ensurePacks(langs, (done, total) => {
        if (mine !== this.run) return;
        this.show("load", `Getting ready, only once: ${mb(done)} of ${mb(total)} MB`);
        this.progress.value = done / total;
      }).catch(async (e: unknown) => {
        // Offline: go on with the languages that are here.
        const have = await installedPacks();
        if (!have.has("engine") || !langs.some((l) => have.has(l))) throw e;
      });
      if (mine !== this.run) return;
      this.show("busy", "Reading…");
      const found = await readText(picture, langs);
      if (!found || mine !== this.run) return;
      this.found = found;
      if (!found.text) {
        this.show("empty", "No text found here. Try a slightly larger area.");
        return;
      }
      this.fill();
      this.show("done", names(found));
      this.drawLayer();
      if (settings.ocrAutoCopy) await this.copy(false);
      if (mine === this.run) this.area.focus({ preventScroll: true });
    } catch (e) {
      if (mine === this.run) this.show("error", e instanceof Error ? e.message : String(e));
    } finally {
      if (mine === this.run) this.place();
    }
  }

  hide(): void {
    this.run++;
    cancelReading();
    this.found = null;
    this.again = null;
    this.element.hidden = true;
    this.layer.replaceChildren();
    this.area.value = "";
  }

  /** `k`: CSS pixels per screen pixel. */
  move(selection: Rect, k: number): void {
    this.selection = selection;
    this.k = k;
    if (!this.isOpen) return;
    this.place();
  }

  /** Copies what is selected, in the panel or on the picture, or everything. */
  async copy(leave: boolean): Promise<void> {
    if (!this.found?.text) return;
    const { selectionStart: a, selectionEnd: b, value } = this.area;
    const onPicture = window.getSelection()?.toString().trim();
    const text = (document.activeElement === this.area && a !== b ? value.slice(a, b) : onPicture) || value;
    await invoke("copy_text", { text });
    if (leave) return this.close();
    this.status.textContent = `${names(this.found)} · Copied`;
  }

  private show(state: "busy" | "load" | "done" | "empty" | "error", text: string): void {
    this.element.dataset.state = state;
    this.status.textContent = text;
    this.progress.hidden = state !== "busy" && state !== "load";
    if (state === "busy") this.progress.removeAttribute("value");
    this.area.hidden = this.actions.hidden = state !== "done";
    this.retry.hidden = state !== "error";
  }

  private toggleJoin(): void {
    this.joined = !this.joined;
    this.fill();
    this.place();
  }

  private fill(): void {
    const text = this.found?.text ?? "";
    this.joinBtn.setAttribute("aria-pressed", String(this.joined));
    this.joinBtn.hidden = !text.includes("\n");
    // "exam-\nple" becomes "example"; empty lines still start a new paragraph.
    this.area.value = this.joined
      ? text.replace(/(\p{Ll})-\n(?=\p{Ll})/gu, "$1").replace(/([^\n])\n(?!\n)/g, "$1 ")
      : text;
  }

  private web(base: string): void {
    const { selectionStart: a, selectionEnd: b, value } = this.area;
    const text = (a !== b ? value.slice(a, b) : value).slice(0, URL_TEXT);
    void invoke("open_url", { url: base + encodeURIComponent(text) }).then(this.close);
  }

  /** Beside the selection if it fits, otherwise below or above, or inside. */
  private place(): void {
    const s = this.selection;
    if (!s) return;
    const { k } = this;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const r = { left: s.x * k, top: s.y * k, right: (s.x + s.w) * k, bottom: (s.y + s.h) * k };
    // As tall as the text, up to a limit.
    this.area.style.height = "0px";
    const w = this.element.offsetWidth;
    const rest = this.element.offsetHeight;
    const wanted = this.area.hidden ? 0 : clamp(this.area.scrollHeight + 2, 64, Math.min(340, vh * 0.45));
    // Rather scroll the text than cover what was selected.
    const room = Math.max(vh - r.bottom, r.top) - 2 * GAP - rest;
    const height = room >= 110 ? Math.min(wanted, room) : wanted;
    this.area.style.height = `${height}px`;
    const h = rest + height;
    let x = clamp(r.left, GAP, vw - w - GAP);
    let y: number;
    if (r.bottom + GAP + h <= vh - GAP) y = r.bottom + GAP;
    else if (r.top - GAP - h >= GAP) y = r.top - GAP - h;
    else {
      y = clamp(r.top, GAP, vh - h - GAP);
      if (r.right + GAP + w <= vw - GAP) x = r.right + GAP;
      else if (r.left - GAP - w >= GAP) x = r.left - GAP - w;
      else {
        x = vw - w - GAP * 2;
        y = vh - h - GAP * 2;
      }
    }
    this.element.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
    this.layer.style.transform = `translate(${r.left}px, ${r.top}px)`;
    this.layer.style.width = `${s.w * k}px`;
    this.layer.style.height = `${s.h * k}px`;
  }

  /** Every word, see-through, exactly over the word on the screen. */
  private drawLayer(): void {
    const { k } = this;
    const measure = document.createElement("canvas").getContext("2d")!;
    this.layer.replaceChildren(
      ...this.found!.lines.map((line) => {
        const row = document.createElement("div");
        row.className = "textlayer__line";
        row.dir = line.lang === "ar" || line.lang === "ur" || line.lang === "un" ? "rtl" : "ltr";
        const size = Math.max(6, line.box.h * k * 0.8);
        measure.font = `${size}px sans-serif`;
        line.words.forEach((word, i) => {
          const span = document.createElement("span");
          // The space keeps the words apart when copied.
          span.textContent = i < line.words.length - 1 ? `${word.text} ` : word.text;
          span.style.font = `${size}px/${line.box.h * k}px sans-serif`;
          span.style.left = `${word.box.x * k}px`;
          span.style.top = `${line.box.y * k}px`;
          span.style.transform = `scaleX(${(word.box.w * k) / Math.max(1, measure.measureText(word.text).width)})`;
          row.append(span);
        });
        return row;
      }),
    );
  }
}

const langsOf = (s: Settings): LangId[] => {
  const on = LANGS.map((l) => l.id).filter((id) => s.ocrLangs.includes(id));
  return on.length ? on.flatMap(partsOf) : ["la"];
};

const names = (f: Found): string => [...new Set(f.langs.map((l) => NAMES[l]))].join(" · ");
