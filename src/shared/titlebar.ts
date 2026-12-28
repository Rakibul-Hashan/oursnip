/** The app's own title bar (the windows have no system one). */
import { getCurrentWindow } from "@tauri-apps/api/window";
import appIcon from "../assets/app-icon.png";
import { isTauri } from "./api";
import { ICONS, type IconName } from "./icons";

/** Fill `bar`. Dragging it moves the window and a double-click maximizes it. */
export const mountTitlebar = (bar: HTMLElement, title: string): void => {
  const win = isTauri() ? getCurrentWindow() : null;
  bar.classList.add("titlebar");
  bar.setAttribute("data-tauri-drag-region", "");

  const icon = new Image(20, 20);
  icon.src = appIcon;
  icon.alt = "";
  icon.setAttribute("data-tauri-drag-region", "");
  const name = document.createElement("span");
  name.className = "titlebar__name";
  name.textContent = title;
  name.setAttribute("data-tauri-drag-region", "");

  const button = (glyph: IconName, label: string, run: () => void, cls = ""): HTMLButtonElement => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = `titlebar__btn ${cls}`.trim();
    b.innerHTML = ICONS[glyph];
    b.title = label;
    b.setAttribute("aria-label", label);
    b.addEventListener("click", run);
    return b;
  };
  const max = button("maximize", "Maximize", () => void win?.toggleMaximize());
  bar.replaceChildren(
    icon,
    name,
    button("minimize", "Minimize", () => void win?.minimize()),
    max,
    button("close", "Close", () => void win?.close(), "titlebar__btn--close"),
  );

  if (!win) return;
  const sync = async (): Promise<void> => {
    const on = await win.isMaximized();
    max.innerHTML = ICONS[on ? "restore" : "maximize"];
    max.title = on ? "Restore" : "Maximize";
    max.setAttribute("aria-label", max.title);
  };
  window.addEventListener("resize", () => void sync());
  void sync();
};
