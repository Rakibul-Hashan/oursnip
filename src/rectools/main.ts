/** Mini tools bar: hide, draw and write during a recording. Never recorded. */
import "../shared/theme";
import "./rectools.css";
import { invoke, type HideStyle, type ToolInfo, type ToolName } from "../shared/api";
import { ICONS, type IconName } from "../shared/icons";
import { changeTools, COLOR_NAMES, INK_COLORS, watchTools } from "../shared/tools";

const dock = document.getElementById("dock")!;
let info: ToolInfo | null = null;

const button = (cls: string, title: string, html: string, onClick: () => void): HTMLButtonElement => {
  const b = document.createElement("button");
  b.type = "button";
  b.className = cls;
  b.innerHTML = html;
  b.title = title;
  b.setAttribute("aria-label", title);
  b.addEventListener("click", onClick);
  return b;
};
const group = (label: string, ...items: HTMLElement[]): HTMLElement => {
  const g = document.createElement("span");
  g.className = "group";
  g.setAttribute("role", "group");
  g.setAttribute("aria-label", label);
  g.append(...items);
  return g;
};
const line = (): HTMLElement => {
  const s = document.createElement("span");
  s.className = "dock__sep";
  return s;
};

const TOOLS: Array<{ tool: ToolName; icon: IconName; title: string }> = [
  { tool: "none", icon: "cursor", title: "Mouse: work normally" },
  { tool: "hide", icon: "pixelate", title: "Hide a part in the recording" },
  { tool: "pen", icon: "pen", title: "Pen" },
  { tool: "marker", icon: "marker", title: "Marker" },
  { tool: "arrow", icon: "arrow", title: "Arrow" },
  { tool: "rect", icon: "rect", title: "Box" },
  { tool: "text", icon: "text", title: "Text" },
];
const tools = TOOLS.map(({ tool, icon, title }) => ({
  tool,
  b: button("dock__tile", title, ICONS[icon], () => changeTools({ tool: info?.tool === tool ? "none" : tool })),
}));

const colors = INK_COLORS.map((c) => {
  const b = button("dot", COLOR_NAMES[c] ?? c, "", () => changeTools({ color: c }));
  b.style.setProperty("--c", c);
  return { c, b };
});
const resize = (by: number): void => {
  if (info) changeTools({ width: Math.min(20, Math.max(2, info.prefs.width + by)) });
};
const ink = group(
  "Color and size",
  ...colors.map((c) => c.b),
  button("dock__tile", "Thinner", ICONS.minus, () => resize(-2)),
  button("dock__tile", "Thicker", ICONS.plus, () => resize(2)),
);

const STYLES: Array<{ style: HideStyle; label: string; title: string }> = [
  { style: "pixelate", label: "Pixels", title: "Pixels: large squares" },
  { style: "blur", label: "Blur", title: "Blur" },
  { style: "solid", label: "Solid", title: "Solid: one dark colour. The safest choice, nothing can be guessed" },
];
const styles = STYLES.map(({ style, label, title }) => {
  const b = button("choice", title, "", () => changeTools({ style }));
  b.textContent = label;
  return { style, b };
});
const stick = button("choice", "", ICONS.pin, () => changeTools({ stick: !info?.prefs.stick }));
const stickText = document.createElement("span");
stick.append(stickText);
const stickLine = line();
const hide = group("How to hide", ...styles.map((s) => s.b), stickLine, stick);

const grip = document.createElement("span");
grip.className = "grip";
grip.title = "Drag to move";
grip.setAttribute("data-tauri-drag-region", "");
grip.innerHTML = ICONS.move;

const undo = button("dock__tile", "Undo", ICONS.undo, () => void invoke("tools_do", { what: "undo" }));
const clear = button("dock__tile", "Remove all", ICONS.trash, () => void invoke("tools_do", { what: "clear" }));
dock.append(
  grip,
  group("Tools", ...tools.map((t) => t.b)),
  line(),
  ink,
  hide,
  line(),
  undo,
  clear,
  button("dock__tile", "Close the tools", ICONS.close, () => changeTools({ open: false })),
);

let fitted = 0;
const fitWindow = (): void => {
  const width = Math.ceil(dock.offsetWidth) + 16;
  if (width === fitted) return;
  fitted = width;
  void invoke("tools_fit", { width });
};

const press = (b: HTMLElement, on: boolean): void => {
  b.classList.toggle("is-active", on && b.classList.contains("dock__tile"));
  b.setAttribute("aria-pressed", String(on));
};

watchTools((next) => {
  info = next;
  const { tool, prefs, canDraw, parts } = next;
  for (const t of tools) {
    press(t.b, t.tool === tool);
    // A recording of a window does not contain what lies on it.
    t.b.hidden = !canDraw && t.tool !== "none" && t.tool !== "hide";
  }
  const hiding = tool === "hide" || !canDraw;
  hide.hidden = !hiding;
  ink.hidden = hiding;
  for (const c of colors) press(c.b, c.c === prefs.color);
  for (const s of styles) press(s.b, s.style === prefs.style);
  press(stick, prefs.stick);
  stickText.textContent = prefs.stick ? "On the window" : "On the screen";
  stick.title = prefs.stick ? "On the window: new parts move with the window under them" : "On the screen: new parts stay where they are";
  stick.setAttribute("aria-label", stick.title);
  stick.hidden = stickLine.hidden = !canDraw;
  const count = hiding || next.ink === 0 ? parts.length : next.ink;
  undo.disabled = clear.disabled = count === 0;
  fitWindow();
});
window.addEventListener("contextmenu", (e) => e.preventDefault());
