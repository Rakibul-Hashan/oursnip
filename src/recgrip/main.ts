/** The "Move" grip above a recorded area. Rust moves the area, outline and grip together. */
import "../shared/theme.css";
import "./recgrip.css";
import { invoke } from "../shared/api";
import { ICONS } from "../shared/icons";

const grip = document.getElementById("grip")!;
grip.innerHTML = ICONS.move;
grip.append("Move");

const send = (start: boolean, dx = 0, dy = 0): void => {
  void invoke("move_area", { start, dx: Math.round(dx), dy: Math.round(dy) });
};

let from: { x: number; y: number } | null = null;
let queued = 0;
let last = { x: 0, y: 0 };

// Screen coordinates stay valid although the window moves under the pointer.
const flush = (): void => {
  queued = 0;
  if (from) send(false, (last.x - from.x) * devicePixelRatio, (last.y - from.y) * devicePixelRatio);
};

grip.addEventListener("pointerdown", (e) => {
  if (e.button !== 0) return;
  grip.setPointerCapture(e.pointerId);
  from = { x: e.screenX, y: e.screenY };
  last = from;
  send(true);
});
grip.addEventListener("pointermove", (e) => {
  if (!from) return;
  last = { x: e.screenX, y: e.screenY };
  queued ||= requestAnimationFrame(flush);
});
const end = (): void => {
  if (!from) return;
  cancelAnimationFrame(queued);
  flush();
  from = null;
};
grip.addEventListener("pointerup", end);
grip.addEventListener("pointercancel", end);

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};
document.addEventListener("keydown", (e) => {
  const step = ARROWS[e.key];
  if (!step || from) return;
  e.preventDefault();
  const px = e.shiftKey ? 50 : 10;
  send(true);
  send(false, step[0] * px, step[1] * px);
});
window.addEventListener("contextmenu", (e) => e.preventDefault());
