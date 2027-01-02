/** Mark, move and resize the parts that are hidden in the recording. */
import "../shared/theme";
import "./recshield.css";
import { invoke, type HiddenPart, type ToolInfo } from "../shared/api";
import { ICONS } from "../shared/icons";
import { watchTools } from "../shared/tools";

const shield = document.getElementById("shield")!;
const hint = document.getElementById("hint")!;
const MIN = 8;

type Box = { x: number; y: number; w: number; h: number };
type Drag = { kind: "new" | "move" | "size"; id: number; start: { x: number; y: number }; from: Box; now: Box; el: HTMLElement };

const nodes = new Map<number, HTMLElement>();
let drag: Drag | null = null;
let queued = false;

const ratio = (): number => window.devicePixelRatio || 1;
/** Rust counts in physical pixels from the corner of this window. */
const send = (id: number, b: Box, done: boolean): Promise<number> =>
  invoke("tools_part", {
    id,
    x: Math.round(b.x * ratio()),
    y: Math.round(b.y * ratio()),
    w: Math.round(b.w * ratio()),
    h: Math.round(b.h * ratio()),
    done,
  });

const place = (el: HTMLElement, b: Box): void => {
  el.style.transform = `translate(${b.x}px, ${b.y}px)`;
  el.style.width = `${b.w}px`;
  el.style.height = `${b.h}px`;
  el.classList.toggle("is-top", b.y < 22);
  el.classList.toggle("is-right", b.x + b.w > window.innerWidth - 14);
};

const create = (): HTMLElement => {
  const el = document.createElement("div");
  el.className = "part";
  const label = document.createElement("span");
  label.className = "part__label";
  label.textContent = "Hidden";
  const remove = document.createElement("button");
  remove.type = "button";
  remove.className = "part__remove";
  remove.title = "Show this part again";
  remove.setAttribute("aria-label", "Show this part again");
  remove.innerHTML = ICONS.close;
  const size = document.createElement("i");
  size.className = "part__size";
  el.append(label, remove, size);
  shield.append(el);
  return el;
};

const show = (parts: HiddenPart[]): void => {
  const k = ratio();
  for (const p of parts) {
    let el = nodes.get(p.id);
    if (!el) {
      el = create();
      el.dataset.id = String(p.id);
      nodes.set(p.id, el);
    }
    el.querySelector(".part__label")!.textContent = p.onWindow ? "Hidden, moves with the window" : "Hidden";
    if (drag?.id !== p.id) place(el, { x: p.x / k, y: p.y / k, w: p.w / k, h: p.h / k });
  }
  for (const [id, el] of nodes) {
    if (parts.some((p) => p.id === id)) continue;
    el.remove();
    nodes.delete(id);
  }
  hint.classList.toggle("is-empty", parts.length === 0);
};

const boxOf = (el: HTMLElement): Box => {
  const r = el.getBoundingClientRect();
  return { x: r.left, y: r.top, w: r.width, h: r.height };
};

shield.addEventListener("pointerdown", (e) => {
  if (e.button !== 0 || !shield.classList.contains("is-active")) return;
  const target = e.target as HTMLElement;
  const el = target.closest<HTMLElement>(".part");
  if (target.closest(".part__remove") && el) {
    void send(Number(el.dataset.id), { x: 0, y: 0, w: 0, h: 0 }, true);
    return;
  }
  shield.setPointerCapture(e.pointerId);
  const start = { x: e.clientX, y: e.clientY };
  if (el) {
    const from = boxOf(el);
    drag = { kind: target.closest(".part__size") ? "size" : "move", id: Number(el.dataset.id), start, from, now: from, el };
  } else {
    const from = { ...start, w: 0, h: 0 };
    drag = { kind: "new", id: 0, start, from, now: from, el: create() };
    place(drag.el, from);
    hint.classList.remove("is-empty");
  }
});

shield.addEventListener("pointermove", (e) => {
  const d = drag;
  if (!d) return;
  const [dx, dy] = [e.clientX - d.start.x, e.clientY - d.start.y];
  const { from } = d;
  if (d.kind === "new") {
    d.now = { x: Math.min(d.start.x, e.clientX), y: Math.min(d.start.y, e.clientY), w: Math.abs(dx), h: Math.abs(dy) };
  } else if (d.kind === "size") {
    d.now = { ...from, w: Math.max(MIN, from.w + dx), h: Math.max(MIN, from.h + dy) };
  } else {
    d.now = { ...from, x: from.x + dx, y: from.y + dy };
  }
  place(d.el, d.now);
  // The recording hides the new place at once, not only when the mouse is released.
  if (d.kind === "new" || queued) return;
  queued = true;
  requestAnimationFrame(() => {
    queued = false;
    if (drag === d) void send(d.id, d.now, false);
  });
});

const finish = (): void => {
  const d = drag;
  drag = null;
  if (!d) return;
  if (d.kind === "new") {
    d.el.remove(); // the real one comes back from Rust
    if (d.now.w >= MIN && d.now.h >= MIN) void send(0, d.now, true);
    else hint.classList.toggle("is-empty", nodes.size === 0);
    return;
  }
  void send(d.id, d.now, true);
};
shield.addEventListener("pointerup", finish);
shield.addEventListener("pointercancel", finish);
window.addEventListener("contextmenu", (e) => e.preventDefault());

watchTools((info: ToolInfo) => {
  shield.classList.toggle("is-active", info.running && info.tool === "hide");
  show(info.parts);
});
