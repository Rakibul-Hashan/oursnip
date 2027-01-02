/**
 * Light / dark theme of every window. Rust stores the choice and tells all
 * windows when it changes; localStorage only avoids a flash on the first paint.
 */
import "./theme.css";
import "./select.css";
import "./contrast.css";
import { invoke, isTauri, listen } from "./api";

export type Theme = "dark" | "light";

const KEY = "theme";
const EVENT = "theme:changed";
const root = document.documentElement;
const watchers: Array<(theme: Theme) => void> = [];

const parse = (value: unknown): Theme => (value === "light" ? "light" : "dark");

const remembered = (): Theme => {
  try {
    return parse(localStorage.getItem(KEY));
  } catch {
    return "dark"; // storage can be blocked
  }
};

const apply = (theme: Theme): void => {
  root.dataset.theme = theme;
  try {
    localStorage.setItem(KEY, theme);
  } catch {
    // only a cache
  }
  for (const w of watchers) w(theme);
};

export const currentTheme = (): Theme => parse(root.dataset.theme);

/** Runs now and after every change. */
export const onTheme = (watcher: (theme: Theme) => void): void => {
  watchers.push(watcher);
  watcher(currentTheme());
};

export const setTheme = (theme: Theme): void => {
  apply(theme); // at once here; the other windows follow through the event
  invoke("set_theme", { theme }).catch((e) => console.error(e));
};

const preview = isTauri() ? null : new URLSearchParams(location.search).get("theme");
apply(preview ? parse(preview) : remembered());
void listen<string>(EVENT, (theme) => apply(parse(theme)));
if (isTauri()) {
  invoke<string>("get_theme")
    .then((theme) => apply(parse(theme)))
    .catch(() => undefined);
}
