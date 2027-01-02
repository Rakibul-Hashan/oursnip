/** Drawing and writing over the recorded area. */
import "./recboard.css";
import { invoke, listen, type ToolInfo } from "../shared/api";
import { changeTools, watchTools } from "../shared/tools";
import { contains, snap45, snapSquare, type Point } from "../overlay/geometry";
import { drawShape, FONT_STACK, textBox, TEXT_LINE_HEIGHT, type Shape, type TextShape } from "../overlay/shapes";

const canvas = document.getElementById("board") as HTMLCanvasElement;
const ctx = canvas.getContext("2d")!;
const scratch = document.createElement("canvas");

let shapes: Shape[] = [];
let drawing: Shape | null = null;
let info: ToolInfo | null = null;
let session = -1;
let queued = false;
let typing: { el: HTMLTextAreaElement; at: Point; size: number; color: string; old: TextShape | null } | null = null;

const render = (): void => {
  queued = false;
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  for (const s of shapes) if (s !== typing?.old) drawShape(ctx, s, scratch);
  if (drawing) drawShape(ctx, drawing, scratch);
};
const requestRender = (): void => {
  if (queued) return;
  queued = true;
  requestAnimationFrame(render);
};

const fitCanvas = (): void => {
  const k = window.devicePixelRatio || 1;
  const [w, h] = [Math.round(window.innerWidth * k), Math.round(window.innerHeight * k)];
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
    requestRender();
  }
};
window.addEventListener("resize", fitCanvas);
fitCanvas();

const setShapes = (next: Shape[]): void => {
  shapes = next;
  requestRender();
  void invoke("tools_ink", { count: shapes.length });
};

const pos = (e: PointerEvent): Point => {
  const k = canvas.width / (window.innerWidth || 1);
  return { x: e.clientX * k, y: e.clientY * k };
};

// -------------------------------------------------------------------- text --

const finishText = (keep: boolean): void => {
  const t = typing;
  if (!t) return;
  typing = null;
  const text = t.el.value.replace(/\s+$/, "");
  t.el.remove();
  const next: TextShape = { kind: "text", color: t.color, size: t.size, at: t.at, text };
  const { old } = t;
  if (!keep) requestRender();
  else if (old) setShapes(text ? shapes.map((s) => (s === old ? next : s)) : shapes.filter((s) => s !== old));
  else if (text) setShapes([...shapes, next]);
};

const startText = (p: Point): void => {
  if (!info) return;
  const old = ([...shapes].reverse().find((s) => s.kind === "text" && contains(textBox(ctx, s), p)) as TextShape | undefined) ?? null;
  const k = window.devicePixelRatio || 1;
  const el = document.createElement("textarea");
  el.rows = 1;
  el.spellcheck = false;
  el.setAttribute("aria-label", "Text");
  el.value = old?.text ?? "";
  const size = old?.size ?? Math.round((14 + info.prefs.width * 4) * k);
  const at = old?.at ?? p;
  const color = old?.color ?? info.prefs.color;
  typing = { el, at, size, color, old };
  // -1px makes up for the dashed border, so the text does not jump when done.
  el.style.transform = `translate(${at.x / k - 1}px, ${at.y / k - 1}px)`;
  el.style.font = `${size / k}px ${FONT_STACK}`;
  el.style.lineHeight = String(TEXT_LINE_HEIGHT);
  el.style.color = color;
  const grow = (): void => {
    el.style.width = "0";
    el.style.height = "0";
    el.style.width = `${Math.max(24, el.scrollWidth + 8)}px`;
    el.style.height = `${el.scrollHeight}px`;
  };
  el.addEventListener("input", grow);
  el.addEventListener("keydown", (e) => {
    e.stopPropagation();
    if (e.key === "Escape") finishText(false);
    else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) finishText(true);
  });
  el.addEventListener("blur", () => finishText(true));
  document.body.append(el);
  grow();
  requestRender();
  requestAnimationFrame(() => {
    el.focus();
    el.setSelectionRange(el.value.length, el.value.length);
  });
};

// ----------------------------------------------------------------- drawing --

canvas.addEventListener("pointerdown", (e) => {
  if (!info || e.button !== 0 || info.tool === "none" || info.tool === "hide") return;
  if (typing) return finishText(true);
  const p = pos(e);
  const { tool, prefs } = info;
  if (tool === "text") {
    e.preventDefault(); // keep the focus for the text
    return startText(p);
  }
  canvas.setPointerCapture(e.pointerId);
  const width = Math.max(1, Math.round(prefs.width * (window.devicePixelRatio || 1)));
  drawing =
    tool === "pen" || tool === "marker"
      ? { kind: tool, color: prefs.color, width, points: [p] }
      : { kind: tool, color: prefs.color, width, a: p, b: p };
  requestRender();
});
canvas.addEventListener("pointermove", (e) => {
  const s = drawing;
  if (!s) return;
  const p = pos(e);
  if ("points" in s) s.points.push(p);
  else if ("b" in s) s.b = !e.shiftKey ? p : s.kind === "arrow" ? snap45(s.a, p) : snapSquare(s.a, p);
  requestRender();
});
const finish = (): void => {
  const s = drawing;
  drawing = null;
  if (!s) return;
  // A click with the arrow or box draws nothing.
  const empty = "b" in s && Math.hypot(s.b.x - s.a.x, s.b.y - s.a.y) < 3;
  if (empty) requestRender();
  else setShapes([...shapes, s]);
};
canvas.addEventListener("pointerup", finish);
canvas.addEventListener("pointercancel", finish);

const undo = (): void => setShapes(shapes.slice(0, -1));
document.addEventListener("keydown", (e) => {
  if (typing) return;
  if (e.key === "Escape") changeTools({ tool: "none" });
  else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") undo();
});
window.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  changeTools({ tool: "none" }); // right click puts the tool away
});

void listen<string>("tools:do", (what) => {
  finishText(true);
  if (what === "clear") setShapes([]);
  else undo();
});

watchTools((next) => {
  const color = info?.prefs.color;
  info = next;
  if (next.session !== session) {
    // Another recording: an empty board.
    session = next.session;
    finishText(false);
    shapes = [];
    drawing = null;
    requestRender();
  }
  const active = next.running && next.tool !== "none" && next.tool !== "hide";
  if (!active || next.tool !== "text") finishText(true);
  // A colour chosen while typing applies to this text.
  if (typing && color && next.prefs.color !== color) {
    typing.color = next.prefs.color;
    typing.el.style.color = next.prefs.color;
  }
  canvas.classList.toggle("is-active", active);
  canvas.classList.toggle("is-text", next.tool === "text");
});
