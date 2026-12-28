/**
 * Mouse and key effects, as rows of switches and choices. The same form is used
 * in Settings, in the options bar and in the screen / window picker.
 */
import type { Settings } from "./api";
import { ICONS, type IconName, type Tone } from "./icons";

export type EffectSettings = Pick<Settings, "fxMouse" | "fxClickSound" | "fxKeys" | "fxZoom">;

/** How many effects are on. */
export const activeEffects = (s: EffectSettings): number =>
  Number(s.fxMouse) + Number(s.fxClickSound) + Number(s.fxKeys !== "off") + Number(s.fxZoom !== "off");

export class EffectsForm {
  readonly element = document.createElement("div");
  private readonly mouse: HTMLInputElement;
  private readonly keys: HTMLSelectElement;
  private readonly zoom: HTMLSelectElement;
  private readonly sound: HTMLInputElement;
  private readonly keysHint: HTMLElement;

  /** `gif`: only what a GIF can show (no zoom, no sound). */
  constructor(onChange: () => void, gif = false) {
    this.element.className = "effects";
    this.mouse = this.checkbox();
    this.sound = this.checkbox();
    this.keys = this.select([
      ["off", "Off"],
      ["shortcuts", "Shortcuts only"],
      ["all", "Everything I type"],
    ]);
    this.zoom = this.select([
      ["off", "Off"],
      ["clicks", "When I click"],
      ["always", "All the time"],
    ]);
    const keysRow = this.row("keyboard", "slate", "Show pressed keys", "", this.keys);
    this.keysHint = keysRow.querySelector("small")!;
    this.element.append(
      this.row("cursor", "amber", "Highlight the mouse", "A soft circle, and a ring for every click", this.mouse),
      keysRow,
    );
    if (!gif) {
      this.element.append(
        this.row("zoom", "violet", "Zoom and follow the mouse", "Moves in on what you are doing", this.zoom),
        this.row("volume", "green", "Mouse click sound", "Added to the video, not played while you record", this.sound),
      );
    }
    this.element.addEventListener("input", () => {
      this.sync();
      onChange();
    });
    this.sync();
  }

  fill(s: EffectSettings): void {
    this.mouse.checked = s.fxMouse;
    this.sound.checked = s.fxClickSound;
    this.keys.value = s.fxKeys;
    this.zoom.value = s.fxZoom;
    this.sync();
  }

  read(): EffectSettings {
    return {
      fxMouse: this.mouse.checked,
      fxClickSound: this.sound.checked,
      fxKeys: this.keys.value as Settings["fxKeys"],
      fxZoom: this.zoom.value as Settings["fxZoom"],
    };
  }

  private sync(): void {
    this.keysHint.textContent =
      this.keys.value === "all" ? "Careful: passwords you type are shown too" : "Such as Ctrl + C, at the bottom of the picture";
    this.keysHint.classList.toggle("is-warning", this.keys.value === "all");
  }

  private checkbox(): HTMLInputElement {
    const input = document.createElement("input");
    input.type = "checkbox";
    return input;
  }

  private select(items: Array<[string, string]>): HTMLSelectElement {
    const select = document.createElement("select");
    select.append(...items.map(([value, label]) => new Option(label, value)));
    return select;
  }

  private row(icon: IconName, tone: Tone, title: string, hint: string, control: HTMLElement): HTMLElement {
    const row = document.createElement("label");
    row.className = control instanceof HTMLSelectElement ? "row" : "switch";
    const name = document.createElement("span");
    name.className = "effects__name";
    const chip = document.createElement("span");
    chip.className = "chip";
    chip.dataset.tone = tone;
    chip.innerHTML = ICONS[icon];
    const text = document.createElement("span");
    const small = document.createElement("small");
    small.textContent = hint;
    text.append(title, small);
    name.append(chip, text);
    row.append(name, control);
    return row;
  }
}
