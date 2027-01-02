/** Webcam choices, used in Settings, the options bar and the picker. They apply at once. */
import type { WebcamInfo } from "./api";
import { ICONS } from "./icons";
import { changeWebcam, SHAPES, watchWebcam } from "./webcam";

export class WebcamForm {
  readonly element = document.createElement("div");
  private readonly on = this.checkbox((on) => changeWebcam({ on }));
  private readonly mirror = this.checkbox((mirror) => changeWebcam({ mirror }));
  private readonly border = this.checkbox((border) => changeWebcam({ border }));
  private readonly device = document.createElement("select");
  private readonly shapes = document.createElement("span");
  private readonly problem = document.createElement("p");

  constructor(private readonly onState: (info: WebcamInfo) => void = () => undefined) {
    this.element.className = "effects webcam-form";
    this.device.addEventListener("change", () => changeWebcam({ device: this.device.value }));
    this.shapes.className = "shapes";
    this.shapes.setAttribute("role", "group");
    this.shapes.setAttribute("aria-label", "Shape");
    for (const { id, label, icon } of SHAPES) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "shape";
      b.dataset.shape = id;
      b.title = label;
      b.setAttribute("aria-label", label);
      b.innerHTML = icon;
      b.addEventListener("click", () => changeWebcam({ shape: id }));
      this.shapes.append(b);
    }
    this.problem.className = "note is-warning";
    this.problem.setAttribute("role", "status");

    const main = this.row("switch", "Show my webcam", "Drag it to move, drag a corner to resize", this.on);
    const chip = document.createElement("span");
    chip.className = "chip";
    chip.dataset.tone = "green";
    chip.innerHTML = ICONS.webcam;
    const name = main.firstElementChild!;
    name.className = "effects__name";
    name.prepend(chip);

    this.element.append(
      main,
      this.problem,
      this.row("row", "Camera", "", this.device),
      this.row("row", "Shape", "", this.shapes),
      this.row("switch", "Mirror my picture", "", this.mirror),
      this.row("switch", "White border", "", this.border),
    );
    // Saved by itself: a surrounding form must not count it as its own change.
    for (const type of ["input", "change"]) this.element.addEventListener(type, (e) => e.stopPropagation());
    watchWebcam((info) => this.show(info));
  }

  private show(info: WebcamInfo): void {
    const { cam, devices, problem, live } = info;
    this.on.checked = cam.on;
    this.mirror.checked = cam.mirror;
    this.border.checked = cam.border;
    for (const b of this.shapes.querySelectorAll<HTMLElement>("[data-shape]")) {
      b.setAttribute("aria-pressed", String(b.dataset.shape === cam.shape));
    }
    const names = [...new Set([...devices, ...(cam.device ? [cam.device] : [])])];
    this.device.replaceChildren(new Option("Default camera", ""), ...names.map((n) => new Option(n, n)));
    this.device.value = cam.device;
    this.problem.textContent = live ? problem : "";
    this.problem.hidden = !this.problem.textContent;
    this.onState(info);
  }

  private checkbox(onChange: (on: boolean) => void): HTMLInputElement {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.addEventListener("change", () => onChange(input.checked));
    return input;
  }

  private row(cls: "row" | "switch", title: string, hint: string, control: HTMLElement): HTMLElement {
    // A label around several buttons would press the first one.
    const row = document.createElement(control === this.shapes ? "div" : "label");
    row.className = cls;
    const name = document.createElement("span");
    const text = document.createElement("span");
    text.append(title);
    if (hint) {
      const small = document.createElement("small");
      small.textContent = hint;
      text.append(small);
    }
    name.append(text);
    row.append(name, control);
    return row;
  }
}
