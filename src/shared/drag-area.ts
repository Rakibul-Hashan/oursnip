/** Dragging `handle` moves the recorded area; Rust moves area, outline and pill together. */
import { invoke } from "./api";

const send = (start: boolean, dx = 0, dy = 0): void => {
  void invoke("move_area", { start, dx: Math.round(dx), dy: Math.round(dy) });
};

export const attachAreaDrag = (handle: HTMLElement): void => {
  let from: { x: number; y: number } | null = null;
  let last = { x: 0, y: 0 };
  let queued = 0;

  // Screen coordinates stay valid although the window moves under the pointer.
  const flush = (): void => {
    queued = 0;
    if (from) send(false, (last.x - from.x) * devicePixelRatio, (last.y - from.y) * devicePixelRatio);
  };
  const end = (): void => {
    if (!from) return;
    cancelAnimationFrame(queued);
    flush();
    from = null;
  };

  handle.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    handle.setPointerCapture(e.pointerId);
    from = { x: e.screenX, y: e.screenY };
    last = from;
    send(true);
  });
  handle.addEventListener("pointermove", (e) => {
    if (!from) return;
    last = { x: e.screenX, y: e.screenY };
    queued ||= requestAnimationFrame(flush);
  });
  handle.addEventListener("pointerup", end);
  handle.addEventListener("pointercancel", end);
};

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** Arrow keys move the area by 10 px, with Shift by 50 px. */
export const attachAreaKeys = (): void => {
  document.addEventListener("keydown", (e) => {
    const step = ARROWS[e.key];
    if (!step) return;
    e.preventDefault();
    const px = e.shiftKey ? 50 : 10;
    send(true);
    send(false, step[0] * px, step[1] * px);
  });
};
