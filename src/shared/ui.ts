/** Small UI building blocks shared by the app's windows. */
import "./ui.css";
import appIcon from "../assets/app-icon.png";
import { invoke } from "./api";
import { SUPPORT_LINKS } from "./brand";

// ------------------------------------------------- slider + level indicator --

type LevelOptions = {
  segments?: number;
  /** Text next to the slider for a value. */
  format?: (value: number) => string;
  /** Colour by threshold: green, then yellow, then red. Plain cyan otherwise. */
  thresholds?: { warn: number; crit: number };
};

const syncs = new WeakMap<HTMLInputElement, () => void>();

/** Turn `<input type="range">` into a slider that sits on a segmented level bar. */
export const attachLevel = (input: HTMLInputElement, opts: LevelOptions = {}): void => {
  const min = Number(input.min);
  const max = Number(input.max);
  const n = opts.segments ?? 12;
  const wrap = document.createElement("span");
  wrap.className = "slider";
  const level = document.createElement("span");
  level.className = "level";
  const bar = document.createElement("span");
  bar.className = "level__bar";
  bar.setAttribute("aria-hidden", "true");
  const cells = Array.from({ length: n }, () => document.createElement("i"));
  bar.append(...cells);
  const out = document.createElement("output");
  input.replaceWith(wrap);
  level.append(bar, input);
  wrap.append(level, out);

  const sync = (): void => {
    const v = Number(input.value);
    const filled = Math.max(1, Math.round(((v - min) / (max - min)) * n));
    cells.forEach((cell, i) => {
      if (i >= filled) {
        delete cell.dataset.on;
        return;
      }
      const at = min + ((i + 1) / n) * (max - min);
      const t = opts.thresholds;
      cell.dataset.on = !t ? "" : at > t.crit ? "crit" : at > t.warn ? "warn" : "ok";
    });
    const text = opts.format?.(v) ?? String(v);
    out.textContent = text;
    input.setAttribute("aria-valuetext", text);
  };
  syncs.set(input, sync);
  input.addEventListener("input", sync);
  sync();
};

/** Call after setting `input.value` from code. */
export const syncLevel = (input: HTMLInputElement): void => syncs.get(input)?.();

// --------------------------------------------------------- scroll-edge fade --

/** Fade content out at the top/bottom edge, only where there is more to scroll. */
export const attachEdgeFade = (box: HTMLElement, size = 28): (() => void) => {
  box.classList.add("edge-fade");
  const sync = (): void => {
    const below = box.scrollHeight - box.clientHeight - box.scrollTop;
    box.style.setProperty("--fade-top", `${Math.min(size, box.scrollTop)}px`);
    box.style.setProperty("--fade-bottom", `${Math.max(0, Math.min(size, below))}px`);
  };
  box.addEventListener("scroll", sync, { passive: true });
  const ro = new ResizeObserver(sync);
  ro.observe(box);
  for (const child of box.children) ro.observe(child);
  sync();
  return sync;
};

// -------------------------------------------------------------------- alert --

export type AlertOptions = {
  title: string;
  text: string;
  confirm: string;
  cancel?: string;
  /** Adds the "Don't ask me again" checkbox. */
  suppress?: boolean;
};

const CAUTION =
  '<svg viewBox="0 0 28 28" aria-hidden="true"><path d="M12.3 4.200a2 2 0 013.4 0l9 16.300A2 2 0 0123 23.500H5a2 2 0 01-1.7-3z" fill="#fbbf24" stroke="#0c1526" stroke-width="1.5"/><path d="M14 10.500v6" stroke="#231a02" stroke-width="2.4" stroke-linecap="round"/><circle cx="14" cy="19.8" r="1.4" fill="#231a02"/></svg>';

/** Fill `box` with an alert: badged app icon, bold question, consequence, buttons. */
export const renderAlert = (
  box: HTMLElement,
  o: AlertOptions,
  done: (confirmed: boolean, suppress: boolean) => void,
): void => {
  box.classList.add("alert");
  const iconBox = document.createElement("span");
  iconBox.className = "alert__icon";
  iconBox.innerHTML = CAUTION;
  const img = new Image();
  img.src = appIcon;
  img.alt = "";
  iconBox.prepend(img);

  const title = document.createElement("h2");
  title.className = "alert__title";
  title.id = "alert-title";
  title.textContent = o.title;
  const text = document.createElement("p");
  text.className = "alert__text";
  text.id = "alert-text";
  text.textContent = o.text;
  box.setAttribute("aria-labelledby", title.id);
  box.setAttribute("aria-describedby", text.id);
  box.replaceChildren(iconBox, title, text);

  let check: HTMLInputElement | null = null;
  if (o.suppress) {
    const label = document.createElement("label");
    label.className = "alert__suppress";
    check = document.createElement("input");
    check.type = "checkbox";
    label.append(check, "Don’t ask me again");
    box.append(label);
  }

  const buttons = document.createElement("div");
  buttons.className = "alert__buttons";
  const button = (label: string, primary: boolean, confirmed: boolean): HTMLButtonElement => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = primary ? "btn btn--primary" : "btn";
    b.textContent = label;
    b.addEventListener("click", () => done(confirmed, check?.checked ?? false));
    return b;
  };
  if (o.cancel) buttons.append(button(o.cancel, false, false));
  const confirm = button(o.confirm, true, true);
  buttons.append(confirm);
  box.append(buttons);
  confirm.focus();
};

/** In-page alert. Enter = default button, Esc = cancel. */
export const showAlert = (o: AlertOptions): Promise<{ confirmed: boolean; suppress: boolean }> =>
  new Promise((resolve) => {
    const dialog = document.createElement("dialog");
    dialog.setAttribute("role", "alertdialog");
    document.body.append(dialog);
    const finish = (confirmed: boolean, suppress: boolean): void => {
      dialog.close();
      dialog.remove();
      resolve({ confirmed, suppress });
    };
    dialog.addEventListener("cancel", (e) => {
      e.preventDefault();
      finish(false, false);
    });
    dialog.showModal();
    renderAlert(dialog, o, finish);
  });

// ------------------------------------------------------------------ support --

export const openUrl = (url: string): void => {
  void invoke("open_url", { url }).catch((e) => console.error(e));
};

/** Buttons for the author's links. `compact` shows icons only (except the first). */
export const renderSupport = (box: HTMLElement, compact = false): void => {
  box.classList.add("support");
  box.replaceChildren(
    ...SUPPORT_LINKS.map((l) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = l.primary ? "btn btn--primary" : "btn";
      b.innerHTML = l.icon;
      b.title = l.url;
      if (compact && !l.primary) b.setAttribute("aria-label", l.label);
      else b.append(l.label);
      b.addEventListener("click", () => openUrl(l.url));
      return b;
    }),
  );
};
