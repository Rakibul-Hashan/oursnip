/** Buttons for the webcam picture. This window is never recorded. */
import "../shared/theme";
import "./webcamctl.css";
import { invoke } from "../shared/api";
import { ICONS } from "../shared/icons";
import { changeWebcam, SHAPES, watchWebcam, type WebcamChange } from "../shared/webcam";

const dock = document.getElementById("dock")!;

const tile = (icon: string, title: string, change: () => WebcamChange): HTMLButtonElement => {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "dock__tile";
  b.innerHTML = icon;
  b.title = title;
  b.setAttribute("aria-label", title);
  b.addEventListener("click", () => changeWebcam(change()));
  return b;
};
const line = (): HTMLElement => {
  const s = document.createElement("span");
  s.className = "dock__sep";
  return s;
};
const press = (b: HTMLElement, on: boolean): void => {
  b.classList.toggle("is-active", on);
  b.setAttribute("aria-pressed", String(on));
};

const shapes = SHAPES.map((s) => ({ id: s.id, button: tile(s.icon, s.label, () => ({ shape: s.id })) }));
let mirrored = false;
let bordered = false;
const mirror = tile(ICONS.mirror, "Mirror my picture", () => ({ mirror: !mirrored }));
const border = tile(ICONS.border, "White border", () => ({ border: !bordered }));

dock.append(
  ...shapes.map((s) => s.button),
  line(),
  tile(ICONS.minus, "Smaller (mouse wheel works too)", () => ({ grow: 1 / 1.15 })),
  tile(ICONS.plus, "Larger (mouse wheel works too)", () => ({ grow: 1.15 })),
  line(),
  mirror,
  border,
  tile(ICONS.close, "Turn the webcam off", () => ({ on: false })),
);

watchWebcam(({ cam }) => {
  ({ mirror: mirrored, border: bordered } = cam);
  for (const s of shapes) press(s.button, s.id === cam.shape);
  press(mirror, mirrored);
  press(border, bordered);
});

document.documentElement.addEventListener("pointerenter", () => void invoke("webcam_hover", { inside: true }));
document.documentElement.addEventListener("pointerleave", () => void invoke("webcam_hover", { inside: false }));
window.addEventListener("contextmenu", (e) => e.preventDefault());
