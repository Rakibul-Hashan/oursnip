import { invoke } from "../shared/api";
import type { Features, OverlayConfig, Settings } from "../shared/api";
import {
  clamp,
  clipToScreen,
  contains,
  handlePoint,
  HANDLE_CURSOR,
  HANDLES,
  keepInside,
  rectFromPoints,
  resizeRect,
  roundRect,
  snap45,
  snapSquare,
  type Handle,
  type Point,
  type Rect,
} from "./geometry";
import { ICONS, type IconName, type Tone } from "../shared/icons";
import { TextPanel } from "./text-panel";
import { SetupBar, type SetupKind, type SetupSource } from "./setup";
import { drawMark, type Mark } from "../shared/mark";
import { drawShape, FONT_STACK, textBox, TEXT_LINE_HEIGHT, type Shape, type TextShape } from "./shapes";

export type Tool = "select" | "pen" | "line" | "arrow" | "rect" | "ellipse" | "marker" | "text" | "pixelate";
export type Action = "scroll" | "gif" | "video" | "start" | "window" | "upload" | "search" | "print" | "text" | "copy" | "save" | "close";

type Mode =
  | { type: "idle" }
  | { type: "creating"; start: Point }
  | { type: "moving"; start: Point; orig: Rect }
  | { type: "resizing"; handle: Handle; start: Point; orig: Rect }
  | { type: "drawing"; shape: Shape }
  /** Dragging a text that is already there. */
  | { type: "text"; start: Point; orig: TextShape; now: TextShape };

/** `old`: the text that is being changed; it is not drawn meanwhile. */
type TextEdit = { el: HTMLTextAreaElement; at: Point; size: number; color: string; old: TextShape | null };

const TOOLS: ReadonlyArray<{ tool: Exclude<Tool, "select">; icon: IconName; title: string; key: string }> = [
  { tool: "pen", icon: "pen", title: "Pen", key: "P" },
  { tool: "line", icon: "line", title: "Line", key: "L" },
  { tool: "arrow", icon: "arrow", title: "Arrow", key: "A" },
  { tool: "rect", icon: "rect", title: "Rectangle", key: "R" },
  { tool: "ellipse", icon: "ellipse", title: "Ellipse", key: "E" },
  { tool: "marker", icon: "marker", title: "Marker", key: "M" },
  { tool: "text", icon: "text", title: "Text. Double-click a text to change it", key: "T" },
  { tool: "pixelate", icon: "pixelate", title: "Pixelate (hide private info)", key: "B" },
];

/** `key` works in the editor without Ctrl; the others are in the title. */
const ACTIONS: ReadonlyArray<{ action: Action; icon: IconName; title: string; tone: Tone; key?: string }> = [
  { action: "scroll", icon: "scroll", tone: "violet", key: "S", title: "Scrolling capture: one tall image (S)" },
  { action: "text", icon: "scanText", tone: "green", key: "O", title: "Copy the text in this area (O)" },
  { action: "gif", icon: "gif", tone: "orange", key: "G", title: "Record this area as a GIF (G)" },
  { action: "video", icon: "video", tone: "red", key: "V", title: "Record this area as a video (V)" },
  { action: "upload", icon: "upload", tone: "blue", title: "Upload and copy the link (Ctrl+D)" },
  { action: "search", icon: "search", tone: "blue", title: "Search similar images (Ctrl+F)" },
  { action: "print", icon: "print", tone: "slate", title: "Print (Ctrl+P)" },
  { action: "copy", icon: "copy", tone: "cyan", title: "Copy (Ctrl+C)" },
  { action: "save", icon: "save", tone: "amber", title: "Save (Ctrl+S)" },
  { action: "close", icon: "close", tone: "slate", title: "Close (Esc)" },
];

export const PALETTE = [
  "#ff1e1e", "#ff8a00", "#ffd400", "#22c55e", "#06b6d4",
  "#2563eb", "#9333ea", "#ec4899", "#000000", "#ffffff",
] as const;

const HINT = "Drag to select an area. Ctrl+A selects the full screen, Esc cancels.";
const INTENT_HINT = {
  gif: "Drag over the area to record as a GIF. Esc cancels.",
  video: "Drag over the area to record as a video. Ctrl+A records the full screen, Esc cancels.",
  scroll: "Drag over the part that scrolls. Esc cancels.",
  text: "Drag over the text you want to copy. Ctrl+A reads the full screen, Esc cancels.",
  full: "",
} as const;

const HANDLE_CSS = 7; // handle square size in CSS px
const MIN_SELECTION = 3; // smaller drags count as a click
const GAP = 10; // toolbar distance from the selection, CSS px

const el = <K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string): HTMLElementTagNameMap[K] => {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  return node;
};

export class Editor {
  private readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly source = document.createElement("canvas");
  private readonly scratch = document.createElement("canvas");

  private W = 0;
  private H = 0;
  private selection: Rect | null = null;
  private mode: Mode = { type: "idle" };
  private tool: Tool = "select";
  private shapes: Shape[] = [];
  /** Earlier and undone states. A state is never changed afterwards, only replaced. */
  private past: Shape[][] = [];
  private future: Shape[][] = [];
  /** Logo and text for screenshots. */
  private mark: Mark | null = null;
  private color = PALETTE[0] as string;
  private lineWidth = 3; // UI units (CSS px)
  private fontSize = 20; // UI units (CSS px)
  private text: TextEdit | null = null;
  private renderQueued = false;
  private busy = false;
  private active = false;

  // DOM
  private readonly vbar = el("div", "toolbar toolbar--v dock rim");
  private readonly hbar = el("div", "toolbar toolbar--h dock rim");
  private readonly sizeLabel = el("div", "size-label");
  private readonly hint = el("div", "hint");
  private readonly colorBtn = el("button", "dock__tile color-btn");
  private readonly colorPop = el("div", "color-pop");
  private readonly toastEl = el("div", "toast");
  private readonly toolButtons = new Map<Tool, HTMLButtonElement>();
  private readonly actionButtons = new Map<Action, HTMLButtonElement>();
  private readonly captureSep = el("span", "dock__sep");
  private readonly undoBtn = el("button", "dock__tile");
  private readonly redoBtn = el("button", "dock__tile");
  /** How many annotations can be undone. */
  private readonly undoBadge = el("span", "badge-count");
  /** Launcher chose GIF / video / scrolling first: start it after the selection. */
  private intent: OverlayConfig["intent"] = null;
  /** Setting up a recording: only the area and the options bar are shown. */
  private setup: SetupKind | null = null;
  /** Selection to go back to from "Full screen". */
  private lastArea: Rect | null = null;
  private readonly setupBar = new SetupBar({
    onSource: (source) => this.onSetupSource(source),
    onHide: (on) => this.setHiding(on),
    onStart: () => this.onAction("start"),
    onCancel: () => this.onAction("close"),
  });
  /** Text from screen: only the area and the found text are shown. */
  private textMode: Settings | null = null;
  private readonly textPanel = new TextPanel(() => this.onAction("close"));
  private toastTimer = 0;
  private shrinkTimer = 0;
  /** Start time of the dim fade-in (screen darkens over ~120 ms when opening). */
  private dimStart = 0;
  private customColor: HTMLInputElement | null = null;

  constructor(
    private readonly root: HTMLElement,
    private readonly onAction: (action: Action) => void,
  ) {
    this.canvas = el("canvas", "stage");
    // alpha: the canvas is cleared to transparent between captures (see reset).
    const ctx = this.canvas.getContext("2d", { alpha: true });
    if (!ctx) throw new Error("Canvas 2D not available");
    this.ctx = ctx;
    this.root.append(this.canvas, this.sizeLabel, this.vbar, this.hbar, this.colorPop, this.textPanel.layer, this.hint, this.setupBar.element, this.textPanel.element, this.toastEl);
    this.buildToolbars();
    this.bindEvents();
  }

  // ------------------------------------------------------------ lifecycle --

  /** `buffer` = [width u32 LE][height u32 LE][RGBA pixels]. */
  open(buffer: ArrayBuffer, { settings, features, intent }: OverlayConfig): void {
    const view = new DataView(buffer);
    const w = view.getUint32(0, true);
    const h = view.getUint32(4, true);
    const pixels = new Uint8ClampedArray(buffer, 8, w * h * 4);

    window.clearTimeout(this.shrinkTimer);
    this.W = w;
    this.H = h;
    // Re-allocating a 4K canvas is slow and repaints; only resize when needed.
    if (this.source.width !== w || this.source.height !== h) {
      this.source.width = w;
      this.source.height = h;
    }
    this.source.getContext("2d")!.putImageData(new ImageData(pixels, w, h), 0, 0);
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }

    this.selection = null;
    this.mode = { type: "idle" };
    this.shapes = [];
    this.past = [];
    this.future = [];
    this.tool = "select";
    this.color = settings.defaultColor || PALETTE[0];
    this.lineWidth = settings.defaultLineWidth || 3;
    this.busy = false;
    this.active = true;
    this.applyFeatures(features, settings);
    this.cancelText();
    this.closeColorPop();
    this.hideToast();
    this.leaveSetup();
    this.leaveText();
    if (intent === "text") this.textPanel.prepare(settings);
    this.intent = intent;
    this.hint.textContent = intent ? INTENT_HINT[intent] : HINT;
    this.hint.classList.add("hint--show");
    this.dimStart = matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : performance.now();
    this.syncUi();
    this.renderNow();
    if (intent === "full") {
      this.intent = null;
      this.selectAll();
    }
  }

  /**
   * Drop everything; the window is about to be hidden. The canvas is cleared
   * to transparent (not black) so the next capture opens without a flash.
   */
  reset(): void {
    this.active = false;
    this.leaveSetup();
    this.leaveText();
    this.cancelText();
    this.closeColorPop();
    this.hideToast();
    this.selection = null;
    this.shapes = [];
    this.past = [];
    this.future = [];
    this.syncUi();
    this.ctx.setTransform(1, 0, 0, 1, 0, 0);
    this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
    // Free the big buffers if no new capture comes soon (keeps idle RAM low)
    // while back-to-back captures reuse them without re-allocating.
    window.clearTimeout(this.shrinkTimer);
    this.shrinkTimer = window.setTimeout(() => {
      for (const c of [this.canvas, this.source]) {
        c.width = 1;
        c.height = 1;
      }
    }, 30_000);
  }

  setMark(mark: Mark | null): void {
    this.mark = mark;
    this.requestRender();
  }

  /** Hide buttons for modules that are not compiled in or switched off in Settings. */
  private applyFeatures(f: Features, s: Settings): void {
    const show: [Action, boolean][] = [
      ["gif", f.gif && s.enableGif],
      ["scroll", f.scrolling && s.enableScrolling],
      ["video", f.video && s.enableVideo],
    ];
    for (const [action, on] of show) this.actionButtons.get(action)!.hidden = !on;
    this.captureSep.hidden = !show.some(([, on]) => on);
  }

  /** Selection in screenshot pixels (= physical pixels of the monitor). */
  get selectionRegion(): { x: number; y: number; w: number; h: number } | null {
    return this.selection ? roundRect(this.selection) : null;
  }

  setBusy(busy: boolean): void {
    this.busy = busy;
    this.root.classList.toggle("is-busy", busy);
  }

  get hasSelection(): boolean {
    return this.selection !== null;
  }

  // --------------------------------------------------------------- setup --

  /** Options before recording; the area can still be moved and resized. */
  enterSetup(kind: SetupKind, settings: Settings): void {
    this.commitText();
    this.tool = "select";
    this.setup = kind;
    this.setupBar.open(kind, settings, this.isFullScreen());
    this.setHiding(false);
    this.stageWebcam();
    this.syncUi();
    this.requestRender();
  }

  /** Options bar: dragging marks a part that the recording hides. */
  private setHiding(on: boolean): void {
    this.tool = on ? "pixelate" : "select";
    this.setupBar.showHide(on, this.hiddenParts.length);
    this.syncUi();
    this.requestRender();
  }

  /** On a plain background the pixels alone would not be visible. */
  private frameHidden(ctx: CanvasRenderingContext2D): void {
    const shapes = this.mode.type === "drawing" ? [...this.shapes, this.mode.shape] : this.shapes;
    const k = window.devicePixelRatio || 1;
    ctx.save();
    ctx.lineWidth = 2 * k;
    ctx.strokeStyle = "#ff4d5e";
    ctx.setLineDash([6 * k, 4 * k]);
    for (const s of shapes) {
      if (s.kind !== "pixelate") continue;
      const r = rectFromPoints(s.a, s.b);
      ctx.strokeRect(r.x, r.y, r.w, r.h);
    }
    ctx.restore();
  }

  /** Pixelated parts inside the selection, in screenshot pixels. */
  get hiddenParts(): Rect[] {
    const sel = this.selection;
    if (!sel) return [];
    return this.shapes.flatMap((s) => {
      if (s.kind !== "pixelate") return [];
      const r = rectFromPoints(s.a, s.b);
      const x = Math.max(r.x, sel.x);
      const y = Math.max(r.y, sel.y);
      const w = Math.min(r.x + r.w, sel.x + sel.w) - x;
      const h = Math.min(r.y + r.h, sel.y + sel.h) - y;
      return w >= 4 && h >= 4 ? [roundRect({ x, y, w, h })] : [];
    });
  }

  /** Tell the webcam window which area it belongs to. */
  private stageWebcam(): void {
    const region = this.setup && this.setupScreen === null && this.selection ? roundRect(this.selection) : null;
    void invoke("webcam_stage", { region });
  }

  private leaveSetup(): void {
    const was = this.setup;
    this.setup = null;
    this.setupScreen = null;
    if (was) this.stageWebcam();
    this.lastArea = null;
    this.setupBar.close();
  }

  // ----------------------------------------------------- text from screen --

  /** Read the selection. Moving it or selecting elsewhere reads again. */
  enterText(settings: Settings): void {
    this.commitText();
    this.tool = "select";
    this.textMode = settings;
    this.syncUi();
    this.requestRender();
    this.readSelection();
  }

  private readSelection(): void {
    const r = this.selection && roundRect(this.selection);
    if (!r || !this.textMode) return;
    this.textPanel.move(r, this.cssPerPx());
    const picture = this.source.getContext("2d")!.getImageData(r.x, r.y, r.w, r.h);
    void this.textPanel.read(picture, this.textMode);
  }

  private leaveText(): void {
    this.textMode = null;
    this.textPanel.hide();
  }

  get setupKind(): SetupKind | null {
    return this.setup;
  }

  /** Save the options shown in the bar. */
  applySetup(): Promise<Settings> {
    return this.setupBar.apply();
  }

  /** Another screen, chosen in the options bar. */
  setupScreen: number | null = null;

  private isFullScreen(): boolean {
    const s = this.selection;
    return !!s && s.w >= this.W && s.h >= this.H;
  }

  private onSetupSource(source: SetupSource): void {
    // Marked parts would silently not be hidden there.
    if ((source.type === "screen" || source.type === "window") && this.hiddenParts.length) {
      this.setupScreen = null;
      this.setupBar.showSource(this.isFullScreen());
      this.toast("The parts you hid belong to this screen. Undo them first (Ctrl+Z), then hide parts with the brush on the recording toolbar.", 6000);
      return;
    }
    this.setupScreen = source.type === "screen" ? source.index : null;
    if (source.type === "window") return this.onAction("window");
    if (source.type === "full") {
      if (!this.isFullScreen()) this.lastArea = this.selection;
      this.selection = { x: 0, y: 0, w: this.W, h: this.H };
    } else if (source.type === "area" && this.isFullScreen()) {
      const { W, H } = this;
      this.selection = this.lastArea ?? roundRect({ x: W * 0.2, y: H * 0.2, w: W * 0.6, h: H * 0.6 });
    }
    this.stageWebcam();
    this.syncUi();
    this.requestRender();
  }

  // -------------------------------------------------------------- export --

  /** Final image: the selection (or whole screen) with annotations burned in. */
  exportCanvas(): HTMLCanvasElement {
    this.commitText();
    const r = roundRect(this.selection ?? { x: 0, y: 0, w: this.W, h: this.H });
    const out = document.createElement("canvas");
    out.width = Math.max(1, r.w);
    out.height = Math.max(1, r.h);
    const g = out.getContext("2d")!;
    g.drawImage(this.source, r.x, r.y, r.w, r.h, 0, 0, r.w, r.h);
    g.translate(-r.x, -r.y);
    for (const s of this.shapes) drawShape(g, s, this.scratch);
    if (this.mark) drawMark(g, this.mark, r);
    return out;
  }

  // -------------------------------------------------------------- toasts --

  toast(message: string | HTMLElement, ms = 1600): void {
    window.clearTimeout(this.toastTimer);
    this.toastEl.replaceChildren(message);
    this.toastEl.classList.add("toast--show");
    if (ms > 0) this.toastTimer = window.setTimeout(() => this.hideToast(), ms);
  }

  hideToast(): void {
    window.clearTimeout(this.toastTimer);
    this.toastEl.classList.remove("toast--show");
  }

  // ------------------------------------------------------------- toolbars --

  private buildToolbars(): void {
    for (const t of TOOLS) {
      const b = el("button", "dock__tile");
      b.type = "button";
      b.innerHTML = ICONS[t.icon];
      b.title = `${t.title} (${t.key})`;
      b.setAttribute("aria-label", t.title);
      b.addEventListener("click", () => this.setTool(t.tool));
      this.toolButtons.set(t.tool, b);
      this.vbar.append(b);
    }

    this.colorBtn.type = "button";
    this.colorBtn.title = "Color (C)";
    this.colorBtn.setAttribute("aria-label", "Color");
    this.colorBtn.innerHTML = '<span class="swatch"></span>';
    this.colorBtn.addEventListener("click", () => this.toggleColorPop());
    this.vbar.append(el("span", "dock__sep"), this.colorBtn);

    this.undoBtn.type = "button";
    this.undoBtn.innerHTML = ICONS.undo;
    this.undoBtn.title = "Undo (Ctrl+Z)";
    this.undoBtn.append(this.undoBadge);
    this.undoBtn.addEventListener("click", () => this.undo());
    this.redoBtn.type = "button";
    this.redoBtn.innerHTML = ICONS.redo;
    this.redoBtn.title = "Redo (Ctrl+Y)";
    this.redoBtn.addEventListener("click", () => this.redo());
    this.vbar.append(this.undoBtn, this.redoBtn);

    for (const a of ACTIONS) {
      const b = el("button", "dock__tile");
      b.dataset.tone = a.tone;
      b.type = "button";
      b.innerHTML = ICONS[a.icon];
      b.title = a.title;
      b.setAttribute("aria-label", a.title);
      b.addEventListener("click", () => this.onAction(a.action));
      this.actionButtons.set(a.action, b);
      this.hbar.append(b);
      if (a.action === "video") this.hbar.append(this.captureSep);
    }

    // Color popover: palette + any custom color.
    const grid = el("div", "color-grid");
    for (const c of PALETTE) {
      const s = el("button", "color-swatch");
      s.type = "button";
      s.style.background = c;
      s.title = c;
      s.addEventListener("click", () => this.setColor(c));
      grid.append(s);
    }
    const custom = el("input", "color-custom");
    this.customColor = custom;
    custom.type = "color";
    custom.title = "Custom color";
    custom.addEventListener("input", () => this.setColor(custom.value, false));
    custom.addEventListener("change", () => this.closeColorPop());
    this.colorPop.append(grid, custom);

    // Toolbar clicks must not start a new selection underneath.
    for (const bar of [this.vbar, this.hbar, this.colorPop]) {
      bar.addEventListener("pointerdown", (e) => e.stopPropagation());
    }
  }

  private setColor(c: string, close = true): void {
    this.color = c;
    if (this.text) this.text.el.style.color = c;
    this.syncUi();
    if (close) this.closeColorPop();
  }

  private toggleColorPop(): void {
    if (this.colorPop.classList.contains("color-pop--show")) {
      this.closeColorPop();
      return;
    }
    if (this.customColor) this.customColor.value = this.color;
    const b = this.colorBtn.getBoundingClientRect();
    this.colorPop.classList.add("color-pop--show");
    const p = this.colorPop.getBoundingClientRect();
    const left = b.left - p.width - GAP > 0 ? b.left - p.width - GAP : b.right + GAP;
    const top = clamp(b.top, 4, window.innerHeight - p.height - 4);
    this.colorPop.style.transform = `translate(${left}px, ${top}px)`;
  }

  private closeColorPop(): void {
    this.colorPop.classList.remove("color-pop--show");
  }

  setTool(tool: Tool): void {
    if (!this.selection || this.setup || this.textMode) return;
    this.commitText();
    this.tool = this.tool === tool ? "select" : tool;
    this.syncUi();
  }

  private syncUi(): void {
    for (const [tool, btn] of this.toolButtons) {
      btn.classList.toggle("is-active", tool === this.tool);
      btn.setAttribute("aria-pressed", String(tool === this.tool));
    }
    (this.colorBtn.firstElementChild as HTMLElement).style.background = this.color;
    this.undoBtn.disabled = this.past.length === 0;
    this.undoBadge.hidden = this.past.length === 0;
    this.undoBadge.textContent = String(this.past.length);
    this.redoBtn.disabled = this.future.length === 0;

    const showBars = this.active && this.selection !== null && this.mode.type !== "creating";
    const editing = showBars && !this.setup && !this.textMode;
    this.vbar.classList.toggle("toolbar--show", editing);
    this.hbar.classList.toggle("toolbar--show", editing);
    this.setupBar.element.classList.toggle("setup--show", showBars && this.setup !== null);
    this.sizeLabel.classList.toggle("size-label--show", this.active && this.selection !== null);
    if (!showBars) this.closeColorPop();
    this.positionOverlays();
  }

  /** Tools beside the selection; the action dock always at the bottom centre of the screen. */
  private positionOverlays(): void {
    const sel = this.selection;
    if (!sel) return;
    const k = this.cssPerPx();
    const r = { left: sel.x * k, top: sel.y * k, right: (sel.x + sel.w) * k, bottom: (sel.y + sel.h) * k };
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    this.sizeLabel.textContent = `${Math.round(sel.w)} × ${Math.round(sel.h)}`;
    const lh = this.sizeLabel.offsetHeight || 20;
    const labelTop = r.top - lh - 4 >= 0 ? r.top - lh - 4 : r.top + 4;
    this.sizeLabel.style.transform = `translate(${Math.max(0, r.left)}px, ${labelTop}px)`;

    if (this.textMode) this.textPanel.move(sel, k);
    if (!this.vbar.classList.contains("toolbar--show")) return;

    const vW = this.vbar.offsetWidth;
    const vH = this.vbar.offsetHeight;
    let vx = r.right + GAP;
    if (vx + vW > vw) vx = r.left - GAP - vW >= 0 ? r.left - GAP - vW : r.right - vW - GAP;
    vx = Math.max(4, vx);
    let vy = clamp(r.bottom - vH, 4, vh - vH - 4);

    const hW = this.hbar.offsetWidth;
    const hH = this.hbar.offsetHeight;
    const hx = Math.max(4, (vw - hW) / 2);
    const hy = vh - hH - 18;
    this.hbar.style.transform = `translate(${hx}px, ${hy}px)`;

    // Keep the tools clear of the dock.
    if (vx < hx + hW + GAP && vx + vW > hx - GAP && vy + vH > hy - GAP) vy = Math.max(4, hy - GAP - vH);
    this.vbar.style.transform = `translate(${vx}px, ${vy}px)`;
  }

  // --------------------------------------------------------------- events --

  private bindEvents(): void {
    this.canvas.addEventListener("pointerdown", (e) => this.onPointerDown(e));
    this.canvas.addEventListener("pointermove", (e) => this.onPointerMove(e));
    this.canvas.addEventListener("pointerup", (e) => this.onPointerUp(e));
    this.canvas.addEventListener("pointercancel", (e) => this.onPointerUp(e));
    this.canvas.addEventListener("dblclick", (e) => {
      if (!this.active || this.busy || this.setup || this.textMode || this.tool !== "select") return;
      const text = this.textAt(this.pos(e));
      if (text) this.startText(text.at, text);
    });
    this.canvas.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      this.onRightClick();
    });
    this.canvas.addEventListener("wheel", (e) => this.onWheel(e), { passive: false });
    document.addEventListener("keydown", (e) => this.onKeyDown(e));
    window.addEventListener("resize", () => this.syncUi());
  }

  private cssPerPx(): number {
    const rect = this.canvas.getBoundingClientRect();
    return rect.width / (this.W || 1);
  }

  private pos(e: MouseEvent): Point {
    const rect = this.canvas.getBoundingClientRect();
    return {
      x: clamp(((e.clientX - rect.left) * this.W) / rect.width, 0, this.W),
      y: clamp(((e.clientY - rect.top) * this.H) / rect.height, 0, this.H),
    };
  }

  private hitHandle(p: Point): Handle | null {
    if (!this.selection) return null;
    const tol = (HANDLE_CSS + 3) / this.cssPerPx();
    for (const h of HANDLES) {
      const hp = handlePoint(this.selection, h);
      if (Math.abs(hp.x - p.x) <= tol && Math.abs(hp.y - p.y) <= tol) return h;
    }
    return null;
  }

  private onPointerDown(e: PointerEvent): void {
    if (!this.active || this.busy || e.button !== 0) return;
    this.closeColorPop();
    this.hint.classList.remove("hint--show");

    // Clicking anywhere finishes the text being typed (Lightshot behavior).
    if (this.text) {
      this.commitText();
      return;
    }

    const p = this.pos(e);
    const sel = this.selection;
    this.canvas.setPointerCapture(e.pointerId);

    // The old text no longer fits the new area.
    if (this.textMode) this.textPanel.hide();
    const handle = this.hitHandle(p);
    const text = sel && !this.setup && !this.textMode && contains(sel, p) ? this.textAt(p) : null;
    if (sel && handle) {
      this.mode = { type: "resizing", handle, start: p, orig: { ...sel } };
    } else if (sel && this.tool !== "select" && contains(sel, p)) {
      if (this.tool === "text") {
        this.canvas.releasePointerCapture(e.pointerId);
        e.preventDefault(); // keep focus for the textarea
        this.startText(text ? text.at : p, text);
        return;
      }
      this.mode = { type: "drawing", shape: this.newShape(p) };
    } else if (text) {
      this.mode = { type: "text", start: p, orig: text, now: text };
    } else if (sel && contains(sel, p)) {
      this.mode = { type: "moving", start: p, orig: { ...sel } };
    } else {
      this.mode = { type: "creating", start: p };
      this.selection = { x: p.x, y: p.y, w: 0, h: 0 };
    }
    this.syncUi();
    this.requestRender();
  }

  private newShape(p: Point): Shape {
    const k = 1 / this.cssPerPx(); // UI units -> image px
    const width = Math.max(1, Math.round(this.lineWidth * k));
    switch (this.tool) {
      case "pen":
      case "marker":
        return { kind: this.tool, color: this.color, width, points: [p] };
      case "line":
      case "arrow":
      case "rect":
      case "ellipse":
      case "pixelate":
        return { kind: this.tool, color: this.color, width, a: p, b: p };
      default:
        throw new Error(`No shape for tool ${this.tool}`);
    }
  }

  private onPointerMove(e: PointerEvent): void {
    if (!this.active) return;
    const p = this.pos(e);
    const m = this.mode;

    switch (m.type) {
      case "idle":
        this.updateCursor(p);
        return;
      case "creating": {
        const end = e.shiftKey ? snapSquare(m.start, p) : p;
        this.selection = clipToScreen(rectFromPoints(m.start, end), this.W, this.H);
        break;
      }
      case "moving":
        this.selection = keepInside(
          { ...m.orig, x: m.orig.x + p.x - m.start.x, y: m.orig.y + p.y - m.start.y },
          this.W,
          this.H,
        );
        break;
      case "resizing":
        this.selection = clipToScreen(
          resizeRect(m.orig, m.handle, p.x - m.start.x, p.y - m.start.y),
          this.W,
          this.H,
        );
        break;
      case "text":
        m.now = { ...m.orig, at: { x: m.orig.at.x + p.x - m.start.x, y: m.orig.at.y + p.y - m.start.y } };
        break;
      case "drawing": {
        const s = m.shape;
        if ("points" in s) {
          const last = s.points[s.points.length - 1];
          if (!last || Math.hypot(p.x - last.x, p.y - last.y) >= 1.5) s.points.push(p);
        } else if ("b" in s) {
          s.b = !e.shiftKey ? p : s.kind === "line" || s.kind === "arrow" ? snap45(s.a, p) : snapSquare(s.a, p);
        }
        break;
      }
    }
    this.positionOverlays();
    this.requestRender();
  }

  private onPointerUp(e: PointerEvent): void {
    if (this.canvas.hasPointerCapture(e.pointerId)) this.canvas.releasePointerCapture(e.pointerId);
    const m = this.mode;
    this.mode = { type: "idle" };

    if (m.type === "creating" || m.type === "moving" || m.type === "resizing") {
      const sel = this.selection;
      if (sel && (sel.w < MIN_SELECTION || sel.h < MIN_SELECTION)) {
        this.selection = m.type === "creating" ? null : m.orig;
      } else if (sel) {
        this.selection = roundRect(sel);
      }
    } else if (m.type === "drawing" && this.isMeaningful(m.shape)) {
      this.change([...this.shapes, m.shape]);
    } else if (m.type === "text" && Math.hypot(m.now.at.x - m.orig.at.x, m.now.at.y - m.orig.at.y) >= 2) {
      this.change(this.shapes.map((s) => (s === m.orig ? m.now : s)));
    }
    if (this.setup) {
      this.setupScreen = null;
      this.setupBar.showSource(this.isFullScreen());
      this.stageWebcam();
      this.setupBar.showHide(this.tool === "pixelate", this.hiddenParts.length);
    }
    this.syncUi();
    this.updateCursor(this.pos(e));
    this.requestRender();
    if (m.type === "creating") this.runIntent();
    if (this.textMode && m.type !== "idle") this.readSelection();
  }

  /** Runs once; if it fails (area too small…) the normal editor stays open. */
  private runIntent(): void {
    const action = this.intent;
    if (!action || action === "full" || !this.selection) return;
    this.intent = null;
    this.onAction(action);
  }

  private isMeaningful(s: Shape): boolean {
    if ("points" in s) return s.points.length > 0;
    if ("text" in s) return s.text.trim().length > 0;
    return Math.hypot(s.b.x - s.a.x, s.b.y - s.a.y) >= 2;
  }

  private updateCursor(p: Point): void {
    const sel = this.selection;
    const h = this.hitHandle(p);
    let cursor = "crosshair";
    if (sel && h) cursor = HANDLE_CURSOR[h];
    else if (sel && contains(sel, p)) cursor = this.tool === "select" ? "move" : this.tool === "text" ? "text" : "crosshair";
    this.canvas.style.cursor = cursor;
  }

  private onRightClick(): void {
    if (!this.active || this.busy) return;
    if (this.text) return this.cancelText();
    if (this.setup && this.tool !== "select") {
      this.setHiding(false);
    } else if (this.tool !== "select") {
      this.tool = "select";
    } else if (this.selection) {
      this.selection = null;
    } else {
      this.onAction("close");
      return;
    }
    this.syncUi();
    this.requestRender();
  }

  private onWheel(e: WheelEvent): void {
    if (!this.active || !this.selection || this.tool === "select") return;
    e.preventDefault();
    const dir = e.deltaY < 0 ? 1 : -1;
    if (this.tool === "text") {
      this.fontSize = clamp(this.fontSize + dir * 2, 8, 160);
      if (this.text) this.styleTextInput(this.text);
      this.toast(`Text size: ${this.fontSize}`, 900);
    } else {
      this.lineWidth = clamp(this.lineWidth + dir, 1, 40);
      this.toast(`Line width: ${this.lineWidth}`, 900);
    }
  }

  private onKeyDown(e: KeyboardEvent): void {
    if (!this.active) return;
    if (this.text) return; // textarea handles its own keys
    if (this.busy) {
      e.preventDefault();
      return;
    }
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (this.textMode) {
      const typing = document.activeElement instanceof HTMLTextAreaElement;
      if (e.key === "Escape") {
        e.preventDefault();
        this.onAction("close");
      } else if ((mod && key === "c") || (e.key === "Enter" && !typing && !(document.activeElement instanceof HTMLButtonElement))) {
        e.preventDefault();
        void this.textPanel.copy(true);
      } else if (mod && key === "a" && !typing) {
        e.preventDefault();
        this.selectAll();
        this.readSelection();
      }
      return;
    }
    // While setting up a recording only Esc, Enter and the arrow keys do something.
    if (this.setup) {
      // Esc first closes an open list or panel.
      if (e.key === "Escape" && this.setupBar.element.querySelector("select:open, :popover-open")) return;
      const inBar = this.setupBar.element.contains(document.activeElement);
      if (e.key === "Enter" && !inBar) {
        e.preventDefault();
        this.onAction("start");
        return;
      }
      if (mod && key === "z") {
        e.preventDefault();
        if (e.shiftKey) this.redo();
        else this.undo();
        this.setupBar.showHide(this.tool === "pixelate", this.hiddenParts.length);
        return;
      }
      if (key === "b" && !mod && !inBar) {
        e.preventDefault();
        this.setHiding(this.tool !== "pixelate");
        return;
      }
      if (e.key === "Escape" && this.tool === "pixelate") {
        e.preventDefault();
        this.setHiding(false);
        return;
      }
      if (e.key !== "Escape" && (inBar || !e.key.startsWith("Arrow"))) return;
    }

    if (e.key === "Escape") {
      e.preventDefault();
      if (this.colorPop.classList.contains("color-pop--show")) this.closeColorPop();
      else this.onAction("close");
      return;
    }
    if (mod) {
      const map: Record<string, () => void> = {
        c: () => this.onAction("copy"),
        s: () => this.onAction("save"),
        d: () => this.onAction("upload"),
        p: () => this.onAction("print"),
        z: () => (e.shiftKey ? this.redo() : this.undo()),
        y: () => this.redo(),
        f: () => this.onAction("search"),
        a: () => this.selectAll(),
      };
      const fn = map[key];
      if (fn) {
        e.preventDefault();
        fn();
      }
      return;
    }
    if (e.key === "Enter" && this.selection) {
      e.preventDefault();
      this.onAction("copy");
      return;
    }
    if (e.key.startsWith("Arrow") && this.selection) {
      e.preventDefault();
      const step = e.shiftKey ? 10 : 1;
      const dx = e.key === "ArrowLeft" ? -step : e.key === "ArrowRight" ? step : 0;
      const dy = e.key === "ArrowUp" ? -step : e.key === "ArrowDown" ? step : 0;
      this.selection = keepInside({ ...this.selection, x: this.selection.x + dx, y: this.selection.y + dy }, this.W, this.H);
      if (this.setup) this.stageWebcam();
      this.syncUi();
      this.requestRender();
      return;
    }
    const t = TOOLS.find((x) => x.key.toLowerCase() === key);
    if (t && !e.altKey) {
      e.preventDefault();
      this.setTool(t.tool);
      return;
    }
    if (e.altKey || !this.selection) return;
    if (key === "c") {
      e.preventDefault();
      this.toggleColorPop();
      return;
    }
    const a = ACTIONS.find((x) => x.key?.toLowerCase() === key);
    if (a && !this.actionButtons.get(a.action)!.hidden) {
      e.preventDefault();
      this.onAction(a.action);
    }
  }

  // ---------------------------------------------------------- history ------

  private change(next: Shape[]): void {
    this.past.push(this.shapes);
    this.future = [];
    this.shapes = next;
  }

  undo(): void {
    const before = this.past.pop();
    if (!before) return;
    this.future.push(this.shapes);
    this.shapes = before;
    this.syncUi();
    this.requestRender();
  }

  redo(): void {
    const next = this.future.pop();
    if (!next) return;
    this.past.push(this.shapes);
    this.shapes = next;
    this.syncUi();
    this.requestRender();
  }

  selectAll(): void {
    this.selection = { x: 0, y: 0, w: this.W, h: this.H };
    this.hint.classList.remove("hint--show");
    this.syncUi();
    this.requestRender();
    this.runIntent();
  }

  // ----------------------------------------------------------------- text --

  /** The topmost text at a point. */
  private textAt(p: Point): TextShape | null {
    for (const s of [...this.shapes].reverse()) {
      if (s.kind === "text" && contains(textBox(this.ctx, s), p)) return s;
    }
    return null;
  }

  /** Type a new text, or change `old`. */
  private startText(at: Point, old: TextShape | null = null): void {
    const input = el("textarea", "text-input");
    input.spellcheck = false;
    input.rows = 1;
    input.setAttribute("aria-label", "Text");
    if (old) {
      input.value = old.text;
      this.color = old.color;
      this.fontSize = old.size * this.cssPerPx();
      this.syncUi();
      this.requestRender();
    }
    const edit: TextEdit = { el: input, at, size: 0, color: this.color, old };
    this.text = edit;
    this.styleTextInput(edit);
    input.addEventListener("input", () => this.autosizeText(input));
    input.addEventListener("keydown", (e) => {
      e.stopPropagation();
      if (e.key === "Escape") {
        e.preventDefault();
        this.cancelText();
      } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        this.commitText();
      }
    });
    input.addEventListener("blur", () => this.commitText());
    input.addEventListener("pointerdown", (e) => e.stopPropagation());
    this.root.append(input);
    this.autosizeText(input);
    requestAnimationFrame(() => {
      input.focus();
      input.setSelectionRange(input.value.length, input.value.length);
    });
  }

  private styleTextInput(edit: TextEdit): void {
    const k = this.cssPerPx();
    edit.size = Math.max(6, Math.round(this.fontSize / k)); // image px
    const s = edit.el.style;
    // -1px compensates the dashed border so typed text sits exactly where it will be drawn.
    s.transform = `translate(${edit.at.x * k - 1}px, ${edit.at.y * k - 1}px)`;
    s.font = `${edit.size * k}px ${FONT_STACK}`;
    s.lineHeight = String(TEXT_LINE_HEIGHT);
    s.color = this.color;
    this.autosizeText(edit.el);
  }

  private autosizeText(input: HTMLTextAreaElement): void {
    input.style.width = "0px";
    input.style.height = "0px";
    input.style.width = `${Math.max(24, input.scrollWidth + 8)}px`;
    input.style.height = `${input.scrollHeight}px`;
  }

  private commitText(): void {
    const edit = this.text;
    if (!edit) return;
    this.text = null;
    const value = edit.el.value.replace(/\s+$/, "");
    edit.el.remove();
    const next: TextShape = { kind: "text", color: this.color, size: edit.size, at: edit.at, text: value };
    const { old } = edit;
    if (old) {
      const same = old.text === value && old.color === next.color && old.size === next.size;
      // Emptied: the text goes.
      if (!same) this.change(value ? this.shapes.map((s) => (s === old ? next : s)) : this.shapes.filter((s) => s !== old));
    } else if (value) {
      this.change([...this.shapes, next]);
    }
    this.syncUi();
    this.requestRender();
  }

  private cancelText(): void {
    const edit = this.text;
    if (!edit) return;
    this.text = null;
    edit.el.remove();
    this.requestRender();
  }

  // ------------------------------------------------------------- render ----

  private requestRender(): void {
    if (this.renderQueued) return;
    this.renderQueued = true;
    requestAnimationFrame(() => {
      this.renderQueued = false;
      this.renderNow();
    });
  }

  private renderNow(): void {
    if (!this.active) return;
    const { ctx, W, H } = this;
    const sel = this.selection;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(this.source, 0, 0);

    if (sel && sel.w > 0 && sel.h > 0) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(sel.x, sel.y, sel.w, sel.h);
      ctx.clip();
      const { mode, text } = this;
      for (const s of this.shapes) {
        // Drawings are not part of a recording that starts later.
        if (s === text?.old || (this.setup && s.kind !== "pixelate")) continue;
        drawShape(ctx, mode.type === "text" && s === mode.orig ? mode.now : s, this.scratch);
      }
      if (this.mark && !this.setup && !this.textMode) drawMark(ctx, this.mark, sel);
      if (this.mode.type === "drawing") drawShape(ctx, this.mode.shape, this.scratch);
      if (this.setup) this.frameHidden(ctx);
      ctx.restore();
    }

    // Dim everything outside the selection (even-odd hole), fading in on open.
    const fade = this.dimStart ? Math.min(1, (performance.now() - this.dimStart) / 120) : 1;
    if (fade < 1) this.requestRender();
    ctx.save();
    ctx.globalAlpha = fade;
    ctx.fillStyle = getComputedStyle(this.root).getPropertyValue("--dim").trim() || "rgba(0,0,0,.45)";
    ctx.beginPath();
    ctx.rect(0, 0, W, H);
    if (sel) ctx.rect(sel.x, sel.y, sel.w, sel.h);
    ctx.fill("evenodd");
    ctx.restore();

    if (sel && sel.w > 0 && sel.h > 0) this.drawFrame(sel);
  }

  private drawFrame(sel: Rect): void {
    const { ctx } = this;
    const px = 1 / this.cssPerPx(); // one CSS px in image px
    const half = px / 2;
    ctx.save();
    ctx.lineWidth = px;
    ctx.strokeStyle = "#ffffff";
    ctx.strokeRect(sel.x - half, sel.y - half, sel.w + px, sel.h + px);
    ctx.setLineDash([4 * px, 4 * px]);
    ctx.strokeStyle = "#2b2b2b";
    ctx.strokeRect(sel.x - half, sel.y - half, sel.w + px, sel.h + px);
    ctx.setLineDash([]);

    const size = HANDLE_CSS * px;
    for (const h of HANDLES) {
      const p = handlePoint(sel, h);
      ctx.fillStyle = "#ffffff";
      ctx.fillRect(p.x - size / 2, p.y - size / 2, size, size);
      ctx.strokeStyle = "#2b2b2b";
      ctx.strokeRect(p.x - size / 2, p.y - size / 2, size, size);
    }
    ctx.restore();
  }
}

