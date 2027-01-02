/**
 * Options bar shown before a GIF or video starts: what to record, sound,
 * microphone, pointer, timer. Choices are saved for next time.
 */
import { invoke, type Settings, type VideoSources } from "../shared/api";
import { ICONS, type IconName } from "../shared/icons";
import { activeEffects, EffectsForm } from "../shared/effects-form";
import { WebcamForm } from "../shared/webcam-form";
import { fillMic, readMic } from "../shared/mic";
import { FPS_CHOICES, QUALITIES } from "../shared/video";

export type SetupKind = "gif" | "video";
export type SetupSource = { type: "area" } | { type: "full" } | { type: "window" } | { type: "screen"; index: number };

type Hooks = {
  /** Source picked: the editor changes the selection or hands over to the window list. */
  onSource: (source: SetupSource) => void;
  /** Mark parts that the recording hides. */
  onHide: (on: boolean) => void;
  onStart: () => void;
  onCancel: () => void;
};

const TIMERS = [0, 3, 5, 10];
const GIF_FPS = [8, 12, 15, 20, 24];

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, cls: string): HTMLElementTagNameMap[K] => {
  const node = document.createElement(tag);
  node.className = cls;
  return node;
};

export class SetupBar {
  readonly element = make("div", "setup dock rim");
  private settings: Settings | null = null;
  private kind: SetupKind = "video";
  private source: HTMLSelectElement | null = null;
  /** Reads the form back into settings. */
  private webcamForm: WebcamForm | null = null;
  private webcamOn = false;
  private webcamMark: HTMLElement | null = null;
  private readers: Array<() => Partial<Settings>> = [];

  constructor(private readonly hooks: Hooks) {
    this.element.setAttribute("role", "toolbar");
    this.element.setAttribute("aria-label", "Recording options");
    this.element.addEventListener("pointerdown", (e) => e.stopPropagation());
  }

  get isOpen(): boolean {
    return this.element.classList.contains("setup--show");
  }

  open(kind: SetupKind, settings: Settings, fullScreen: boolean): void {
    this.kind = kind;
    this.settings = settings;
    this.readers = [];
    const parts: HTMLElement[] = [this.sourceField(fullScreen), make("span", "dock__sep")];
    if (kind === "video") {
      parts.push(
        this.toggle("speaker", "speakerOff", "Computer sound", settings.videoSystemAudio, (on) => ({ videoSystemAudio: on })),
        this.micField(settings),
        this.toggle("cursor", "cursor", "Mouse pointer", settings.videoShowCursor, (on) => ({ videoShowCursor: on })),
        make("span", "dock__sep"),
        this.field("options", "Quality", QUALITIES.map((q) => [q.value, q.label]), settings.videoQuality, (v) => ({
          videoQuality: v as Settings["videoQuality"],
        })),
      );
      if (settings.advanced) {
        parts.push(
          this.field("", "Frames per second", FPS_CHOICES.map((n) => [String(n), `${n} fps`]), String(settings.videoFps), (v) => ({
            videoFps: Number(v),
          })),
          this.field("", "Codec", [["h264", "H.264"], ["hevc", "HEVC"]], settings.videoCodec, (v) => ({
            videoCodec: v as Settings["videoCodec"],
          })),
        );
      }
    } else {
      parts.push(this.toggle("cursor", "cursor", "Mouse pointer", settings.gifShowCursor, (on) => ({ gifShowCursor: on })));
      if (settings.advanced) {
        const rates = [...new Set([...GIF_FPS, settings.gifFps])].sort((a, b) => a - b);
        parts.push(
          this.field("", "Frames per second", rates.map((n) => [String(n), `${n} fps`]), String(settings.gifFps), (v) => ({
            gifFps: Number(v),
          })),
        );
      }
    }
    parts.push(
      this.effectsButton(settings),
      this.webcamButton(),
      this.hideButton(),
      this.field("timer", "Timer", TIMERS.map((t) => [String(t), t ? `${t} s` : "No timer"]), String(settings.recCountdown), (v) => ({
        recCountdown: Number(v),
      })),
      make("span", "dock__sep"),
      this.startButton(),
      this.cancelButton(),
    );
    this.element.replaceChildren(...parts);
    this.element.classList.add("setup--show");
  }

  close(): void {
    this.element.classList.remove("setup--show");
  }

  /** The user changed the selection by hand. */
  showSource(fullScreen: boolean): void {
    if (this.source) this.source.value = fullScreen ? "full" : "area";
  }

  /** Save the choices; the recording reads them from the settings. */
  async apply(): Promise<Settings> {
    if (!this.settings) throw new Error("Nothing to set up");
    const next: Settings = Object.assign({ ...this.settings }, ...this.readers.map((read) => read()));
    await invoke("save_settings", { settings: next });
    this.settings = next;
    return next;
  }

  // --------------------------------------------------------------- fields --

  private sourceField(fullScreen: boolean): HTMLElement {
    const items: Array<[string, string]> = [
      ["area", "Selected area"],
      ["full", "Full screen"],
    ];
    if (this.kind === "video") items.push(["window", "One window…"]);
    const box = this.field(this.kind, "What to record", items, fullScreen ? "full" : "area", () => ({}));
    const select = box.querySelector("select")!;
    this.source = select;
    select.addEventListener("change", () => {
      const v = select.value;
      this.hooks.onSource(
        v.startsWith("screen:") ? { type: "screen", index: Number(v.slice(7)) } : { type: v as "area" | "full" | "window" },
      );
    });
    if (this.kind === "video") void this.addOtherScreens(select);
    return box;
  }

  private async addOtherScreens(select: HTMLSelectElement): Promise<void> {
    const { monitors } = await invoke<VideoSources>("video_sources");
    if (monitors.length < 2) return;
    select.append(...monitors.map((m) => new Option(`Screen ${m.index + 1} (${m.width}×${m.height})`, `screen:${m.index}`)));
  }

  private micField(settings: Settings): HTMLElement {
    const box = this.field("mic", "Microphone", [], "", () => ({}));
    const select = box.querySelector("select")!;
    const icon = box.querySelector(".setup__icon")!;
    const sync = (): void => {
      icon.innerHTML = ICONS[readMic(select).videoMic ? "mic" : "micOff"];
    };
    fillMic(select, settings);
    select.addEventListener("change", sync);
    sync();
    this.readers.push(() => readMic(select));
    return box;
  }

  private field(
    icon: IconName | "",
    label: string,
    items: ReadonlyArray<readonly [string, string]>,
    value: string,
    read: (value: string) => Partial<Settings>,
  ): HTMLElement {
    const box = make("label", "setup__field");
    box.title = label;
    if (icon) {
      const mark = make("span", "setup__icon");
      mark.innerHTML = ICONS[icon];
      box.append(mark);
    }
    const select = document.createElement("select");
    select.setAttribute("aria-label", label);
    select.append(...items.map(([v, text]) => new Option(text, v)));
    if (items.length) select.value = value;
    box.append(select);
    this.readers.push(() => read(select.value));
    return box;
  }

  private toggle(on: IconName, off: IconName, label: string, checked: boolean, read: (on: boolean) => Partial<Settings>): HTMLElement {
    const b = make("button", "dock__tile setup__toggle");
    b.type = "button";
    let value = checked;
    const sync = (): void => {
      b.innerHTML = ICONS[value ? on : off];
      b.title = `${label}: ${value ? "on" : "off"}`;
      b.setAttribute("aria-label", label);
      b.setAttribute("aria-pressed", String(value));
    };
    b.addEventListener("click", () => {
      value = !value;
      sync();
    });
    sync();
    this.readers.push(() => read(value));
    return b;
  }

  /** The picture itself is a window of its own; it appears on the area at once. */
  private webcamButton(): HTMLElement {
    const panel = make("div", "setup__panel setup__panel--webcam");
    panel.popover = "auto";
    const title = document.createElement("h2");
    title.textContent = "Webcam";
    const b = make("button", "dock__tile setup__webcam");
    b.type = "button";
    b.innerHTML = ICONS.webcam;
    b.title = "Webcam";
    b.setAttribute("aria-label", "Webcam");
    b.popoverTargetElement = panel;
    const mark = make("span", "badge-count setup__on");
    b.append(mark);
    mark.hidden = !this.webcamOn;
    this.webcamMark = mark;
    this.webcamForm ??= new WebcamForm(({ cam }) => {
      this.webcamOn = cam.on;
      if (this.webcamMark) this.webcamMark.hidden = !cam.on;
    });
    panel.append(title, this.webcamForm.element);
    const box = make("span", "setup__effects-box");
    box.append(b, panel);
    return box;
  }

  private hideTile: HTMLButtonElement | null = null;
  private hideCount: HTMLElement | null = null;

  private hideButton(): HTMLElement {
    const b = make("button", "dock__tile");
    b.type = "button";
    b.innerHTML = ICONS.hidePart;
    const count = make("span", "badge-count");
    b.append(count);
    b.addEventListener("click", () => this.hooks.onHide(b.getAttribute("aria-pressed") !== "true"));
    this.hideTile = b;
    this.hideCount = count;
    this.showHide(false, 0);
    return b;
  }

  /** Marking is on or off, and how many parts there are. */
  showHide(on: boolean, count: number): void {
    const b = this.hideTile;
    if (!b || !this.hideCount) return;
    b.classList.toggle("is-active", on);
    b.setAttribute("aria-pressed", String(on));
    b.title = on ? "Done hiding" : "Hide a part in the recording: drag over what nobody should see (B)";
    b.setAttribute("aria-label", "Hide a part in the recording");
    this.hideCount.textContent = String(count);
    this.hideCount.hidden = count === 0;
  }

  /** Opens a small panel above the bar. */
  private effectsButton(settings: Settings): HTMLElement {
    const panel = make("div", "setup__panel");
    panel.popover = "auto";
    const title = document.createElement("h2");
    title.textContent = "Mouse and keys";
    const b = make("button", "dock__tile setup__effects");
    b.type = "button";
    b.innerHTML = ICONS.effects;
    b.title = "Mouse and keys: highlight, zoom, pressed keys, click sound";
    b.setAttribute("aria-label", "Mouse and keys");
    b.popoverTargetElement = panel;
    const badge = make("span", "badge-count");
    const sync = (): void => {
      const n = activeEffects(form.read());
      badge.textContent = String(n);
      badge.hidden = n === 0;
    };
    const form = new EffectsForm(sync, this.kind === "gif");
    form.fill(settings);
    sync();
    b.append(badge);
    panel.append(title, form.element);
    this.readers.push(() => form.read());
    const box = make("span", "setup__effects-box");
    box.append(b, panel);
    return box;
  }

  private startButton(): HTMLElement {
    const b = make("button", "setup__start");
    b.type = "button";
    b.textContent = "Start";
    b.title = "Start recording (Enter)";
    b.addEventListener("click", () => this.hooks.onStart());
    return b;
  }

  private cancelButton(): HTMLElement {
    const b = make("button", "dock__tile");
    b.type = "button";
    b.innerHTML = ICONS.close;
    b.title = "Cancel (Esc)";
    b.setAttribute("aria-label", "Cancel");
    b.addEventListener("click", () => this.hooks.onCancel());
    return b;
  }
}
