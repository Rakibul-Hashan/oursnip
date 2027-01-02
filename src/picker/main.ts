import "../shared/theme";
import { ICONS, type IconName } from "../shared/icons";
import { invoke, listen, type Settings, type SettingsPayload, type VideoSources } from "../shared/api";
import { APP_NAME } from "../shared/brand";
import { EffectsForm } from "../shared/effects-form";
import { WebcamForm } from "../shared/webcam-form";
import { fillMic, readMic } from "../shared/mic";
import { mountTitlebar } from "../shared/titlebar";
import { attachEdgeFade, attachLevel, syncLevel } from "../shared/ui";
import { effectiveResolution, FPS_CHOICES, formatSize, mbPerHour, outputSize, QUALITIES, RESOLUTIONS } from "../shared/video";
import "./picker.css";

const $ = <T extends HTMLElement>(id: string): T => {
  const node = document.getElementById(id);
  if (!node) throw new Error(`#${id} missing`);
  return node as T;
};

type Choice = { kind: "monitor"; id: number; w: number; h: number } | { kind: "window"; id: number };
type Layout = "side" | "grid" | "small";

const MAX_SOURCES = 4; // same as in scene.rs
const LAYOUTS: Array<{ id: Layout; label: string; icon: IconName; note: string }> = [
  { id: "side", label: "Side by side", icon: "sideBySide", note: "All the same width, in the order you pick them." },
  { id: "grid", label: "Grid", icon: "grid", note: "Two in a row, in the order you pick them." },
  { id: "small", label: "One big", icon: "small", note: "The first one fills the picture, the others are small on the right." },
];

const screensBox = $("screens");
const windowsBox = $("windows");
const filter = $<HTMLInputElement>("filter");
const status = $("status");
const startBtn = $<HTMLButtonElement>("start");
const f = {
  videoResolution: $<HTMLSelectElement>("videoResolution"),
  videoFps: $<HTMLSelectElement>("videoFps"),
  /** Slider: index into QUALITIES. */
  videoQuality: $<HTMLInputElement>("videoQuality"),
  videoCodec: $<HTMLSelectElement>("videoCodec"),
  videoSystemAudio: $<HTMLInputElement>("videoSystemAudio"),
  videoMic: $<HTMLSelectElement>("videoMic"),
  videoShowCursor: $<HTMLInputElement>("videoShowCursor"),
  recCountdown: $<HTMLSelectElement>("recCountdown"),
  recBar: $<HTMLSelectElement>("recBar"),
};

const effects = new EffectsForm(() => undefined);
$("effects").append(effects.element);
$("webcam").querySelector("h2")!.after(new WebcamForm().element);

let settings: Settings | null = null;
let sources: VideoSources = { monitors: [], windows: [] };
/** In the order they were picked; more than one only in "Several at once". */
let picked: Choice[] = [];
let several = false;
let layout: Layout = "side";

const addOptions = (select: HTMLSelectElement, items: { value: string; label: string }[]): void => {
  select.replaceChildren(...items.map(({ value, label }) => new Option(label, value)));
};
addOptions(f.videoResolution, RESOLUTIONS);
addOptions(f.videoFps, FPS_CHOICES.map((n) => ({ value: String(n), label: `${n} fps` })));
const qualityAt = (index: number): (typeof QUALITIES)[number] => QUALITIES[index] ?? QUALITIES[2]!;
attachLevel(f.videoQuality, {
  segments: 10,
  format: (v) => qualityAt(v).label,
  thresholds: { warn: 2, crit: 3.2 },
});
attachEdgeFade($("scroll"));
const refreshWindowsFade = attachEdgeFade(windowsBox, 20);

const current = (): Settings | null =>
  settings && {
    ...settings,
    videoResolution: f.videoResolution.value as Settings["videoResolution"],
    videoFps: Number(f.videoFps.value),
    videoQuality: qualityAt(Number(f.videoQuality.value)).value,
    videoCodec: f.videoCodec.value === "hevc" ? "hevc" : "h264",
    videoSystemAudio: f.videoSystemAudio.checked,
    ...readMic(f.videoMic),
    ...effects.read(),
    recCountdown: Number(f.recCountdown.value),
    videoShowCursor: f.videoShowCursor.checked,
    recBar: f.recBar.value as Settings["recBar"],
  };

/** Size of what will be recorded, for the estimate (windows: assume a 1080p screen). */
const sourceSize = (): [number, number] => {
  // Several sources share a picture the size of the first screen among them.
  const screen = picked.find((p) => p.kind === "monitor");
  if (screen) return [screen.w, screen.h];
  const primary = sources.monitors.find((m) => m.primary) ?? sources.monitors[0];
  return primary ? [primary.width, primary.height] : [1920, 1080];
};

const updateSummary = (): void => {
  const s = current();
  startBtn.disabled = !s || picked.length < (several ? 2 : 1);
  if (!s) return;
  const original = s.videoQuality === "original";
  f.videoResolution.disabled = original;
  $("resolution-row").classList.toggle("is-off", original);
  $("quality-hint").textContent = qualityAt(Number(f.videoQuality.value)).hint;
  const [sw, sh] = sourceSize();
  const [w, h] = outputSize(sw, sh, effectiveResolution(s));
  const need = several ? `Pick 2 to ${MAX_SOURCES} screens or windows` : "Pick a screen or window";
  const exact = several || picked[0]?.kind === "monitor";
  const what = startBtn.disabled ? need : exact ? `${w}×${h}` : `up to ${w}×${h}`;
  status.textContent = `${what}, about ${formatSize(mbPerHour(s, sw, sh))} per hour`;
};

const same = (a: Choice, b: Choice): boolean => a.kind === b.kind && a.id === b.id;
const buttons = new Map<HTMLButtonElement, Choice>();

/** Marks the picked ones; with several, also shows their order. */
const showPicked = (): void => {
  for (const [b, source] of buttons) {
    const at = picked.findIndex((p) => same(p, source));
    b.setAttribute("aria-selected", String(at >= 0));
    b.querySelector(".source__order")!.textContent = several && at >= 0 ? String(at + 1) : "";
  }
  updateSummary();
};

const pick = (source: Choice): void => {
  const had = picked.some((p) => same(p, source));
  if (!several) picked = [source];
  else if (had) picked = picked.filter((p) => !same(p, source));
  else if (picked.length < MAX_SOURCES) picked = [...picked, source];
  showPicked();
};

const sourceButton = (title: string, meta: string, badge: HTMLElement, source: Choice): HTMLButtonElement => {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "source";
  b.setAttribute("role", "option");
  b.setAttribute("aria-selected", "false");
  const text = document.createElement("span");
  text.className = "source__text";
  const t = document.createElement("span");
  t.className = "source__title";
  t.textContent = title;
  t.title = title;
  const m = document.createElement("span");
  m.className = "source__meta";
  m.textContent = meta;
  text.append(t, m);
  const order = document.createElement("span");
  order.className = "source__order";
  b.append(badge, text, order);
  b.addEventListener("click", () => pick(source));
  b.addEventListener("dblclick", () => {
    if (!several) void start();
  });
  buttons.set(b, source);
  return b;
};

const renderScreens = (): void => {
  screensBox.replaceChildren(
    ...sources.monitors.map((m) => {
      const shape = document.createElement("span");
      shape.className = "screen-shape";
      shape.style.width = `${Math.round((44 * m.width) / m.height)}px`;
      const label = sources.monitors.length > 1 ? `Screen ${m.index + 1}${m.primary ? " (main)" : ""}` : "Entire screen";
      return sourceButton(label, `${m.width}×${m.height}`, shape, {
        kind: "monitor",
        id: m.index,
        w: m.width,
        h: m.height,
      });
    }),
  );
};

const renderWindows = (): void => {
  const q = filter.value.trim().toLowerCase();
  const list = sources.windows.filter((w) => !q || w.title.toLowerCase().includes(q) || w.app.toLowerCase().includes(q));
  windowsBox.replaceChildren(
    ...list.map((w) => {
      const badge = document.createElement("span");
      badge.className = "source__badge";
      badge.textContent = (w.app || w.title).slice(0, 2).toUpperCase();
      return sourceButton(w.title, w.app, badge, { kind: "window", id: w.id });
    }),
  );
  for (const b of buttons.keys()) if (!b.isConnected) buttons.delete(b);
  showPicked();
  $("no-windows").hidden = list.length > 0;
  refreshWindowsFade();
};

const load = async (): Promise<void> => {
  sources = await invoke<VideoSources>("video_sources");
  // Closed windows and unplugged screens are no longer there to pick.
  picked = picked.filter((p) =>
    p.kind === "window" ? sources.windows.some((w) => w.id === p.id) : sources.monitors.some((m) => m.index === p.id),
  );
  renderScreens();
  renderWindows();
};

const start = async (): Promise<void> => {
  const s = current();
  const [only] = picked;
  if (startBtn.disabled || !only || !s) return;
  startBtn.disabled = true;
  status.textContent = "Starting…";
  try {
    // Remember the choices for next time (and for area recordings from the editor).
    await invoke<SettingsPayload>("save_settings", { settings: s });
    if (several) await invoke("start_video_scene", { sources: picked.map(({ kind, id }) => ({ kind, id })), layout });
    else if (only.kind === "monitor") await invoke("start_video_monitor", { index: only.id });
    else await invoke("start_video_window", { id: only.id });
  } catch (e) {
    status.textContent = String(e);
    startBtn.disabled = false;
  }
};

// ------------------------------------------------------------------ wiring --
document.title = `${APP_NAME} · Record video`;
mountTitlebar($("titlebar"), "Record a screen or window");
filter.addEventListener("input", renderWindows);

const showLayout = (): void => {
  $("layout-note").textContent = LAYOUTS.find((l) => l.id === layout)!.note;
};
$("layouts").append(
  ...LAYOUTS.map(({ id, label, icon }) => {
    const option = document.createElement("label");
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "layout";
    input.checked = id === layout;
    input.addEventListener("change", () => {
      layout = id;
      showLayout();
    });
    const text = document.createElement("span");
    text.innerHTML = ICONS[icon];
    text.append(label);
    option.append(input, text);
    return option;
  }),
);
showLayout();
document.querySelectorAll<HTMLInputElement>('input[name="mode"]').forEach((input) =>
  input.addEventListener("change", () => {
    several = input.value === "many";
    if (!several) picked = picked.slice(0, 1);
    $("layout-card").hidden = !several;
    $("windows-title").textContent = several ? "Windows" : "Or one window";
    for (const box of [screensBox, windowsBox]) box.setAttribute("aria-multiselectable", String(several));
    showPicked();
  }),
);
for (const input of Object.values(f)) input.addEventListener("input", updateSummary);
startBtn.addEventListener("click", () => void start());
$("refresh").addEventListener("click", () => void load());
document.addEventListener("keydown", (e) => {
  // Enter on a button, link or field belongs to that one, except on a single chosen source.
  const on = document.activeElement;
  const free = on === document.body || on === null || (!several && on.classList.contains("source") && on.getAttribute("aria-selected") === "true");
  if (e.key === "Enter" && free) {
    e.preventDefault();
    void start();
  }
});
void listen("picker:refresh", () => void load());

invoke<SettingsPayload>("get_settings")
  .then((p) => {
    settings = p.settings;
    const s = p.settings;
    f.videoResolution.value = s.videoResolution;
    f.videoFps.value = String(s.videoFps);
    f.videoQuality.value = String(Math.max(0, QUALITIES.findIndex((q) => q.value === s.videoQuality)));
    syncLevel(f.videoQuality);
    f.videoCodec.value = s.videoCodec;
    f.videoSystemAudio.checked = s.videoSystemAudio;
    fillMic(f.videoMic, s);
    effects.fill(s);
    f.recCountdown.value = String(s.recCountdown);
    document.documentElement.dataset.level = s.advanced ? "advanced" : "simple";
    f.videoShowCursor.checked = s.videoShowCursor;
    f.recBar.value = s.recBar;
    updateSummary();
  })
  .catch((e) => (status.textContent = String(e)));
load().catch((e) => (status.textContent = String(e)));
