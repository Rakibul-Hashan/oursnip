import "../shared/theme";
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

type Choice = { kind: "monitor"; index: number; w: number; h: number } | { kind: "window"; id: number };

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
let choice: Choice | null = null;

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
  if (choice?.kind === "monitor") return [choice.w, choice.h];
  const primary = sources.monitors.find((m) => m.primary) ?? sources.monitors[0];
  return primary ? [primary.width, primary.height] : [1920, 1080];
};

const updateSummary = (): void => {
  const s = current();
  startBtn.disabled = !choice || !s;
  if (!s) return;
  const original = s.videoQuality === "original";
  f.videoResolution.disabled = original;
  $("resolution-row").classList.toggle("is-off", original);
  $("quality-hint").textContent = qualityAt(Number(f.videoQuality.value)).hint;
  const [sw, sh] = sourceSize();
  const [w, h] = outputSize(sw, sh, effectiveResolution(s));
  const what = choice ? (choice.kind === "monitor" ? `${w}×${h}` : `up to ${w}×${h}`) : "Pick a screen or window";
  status.textContent = `${what}, about ${formatSize(mbPerHour(s, sw, sh))} per hour`;
};

const select = (next: Choice, button: HTMLButtonElement): void => {
  choice = next;
  document.querySelectorAll<HTMLButtonElement>(".source").forEach((b) => b.setAttribute("aria-selected", "false"));
  button.setAttribute("aria-selected", "true");
  updateSummary();
};

const sourceButton = (title: string, meta: string, badge: HTMLElement, onPick: (b: HTMLButtonElement) => void): HTMLButtonElement => {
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
  b.append(badge, text);
  b.addEventListener("click", () => onPick(b));
  b.addEventListener("dblclick", () => void start());
  return b;
};

const renderScreens = (): void => {
  screensBox.replaceChildren(
    ...sources.monitors.map((m) => {
      const shape = document.createElement("span");
      shape.className = "screen-shape";
      shape.style.width = `${Math.round((44 * m.width) / m.height)}px`;
      const label = sources.monitors.length > 1 ? `Screen ${m.index + 1}${m.primary ? " (main)" : ""}` : "Entire screen";
      return sourceButton(label, `${m.width}×${m.height}`, shape, (b) =>
        select({ kind: "monitor", index: m.index, w: m.width, h: m.height }, b),
      );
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
      const button = sourceButton(w.title, w.app, badge, (b) => select({ kind: "window", id: w.id }, b));
      if (choice?.kind === "window" && choice.id === w.id) button.setAttribute("aria-selected", "true");
      return button;
    }),
  );
  $("no-windows").hidden = list.length > 0;
  refreshWindowsFade();
};

const load = async (): Promise<void> => {
  sources = await invoke<VideoSources>("video_sources");
  if (choice?.kind === "window" && !sources.windows.some((w) => choice?.kind === "window" && w.id === choice.id)) choice = null;
  renderScreens();
  renderWindows();
  updateSummary();
};

const start = async (): Promise<void> => {
  const s = current();
  if (!choice || !s) return;
  startBtn.disabled = true;
  status.textContent = "Starting…";
  try {
    // Remember the choices for next time (and for area recordings from the editor).
    await invoke<SettingsPayload>("save_settings", { settings: s });
    if (choice.kind === "monitor") await invoke("start_video_monitor", { index: choice.index });
    else await invoke("start_video_window", { id: choice.id });
  } catch (e) {
    status.textContent = String(e);
    startBtn.disabled = false;
  }
};

// ------------------------------------------------------------------ wiring --
document.title = `${APP_NAME} · Record video`;
mountTitlebar($("titlebar"), "Record a screen or window");
filter.addEventListener("input", renderWindows);
for (const input of Object.values(f)) input.addEventListener("input", updateSummary);
startBtn.addEventListener("click", () => void start());
$("refresh").addEventListener("click", () => void load());
document.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && choice && document.activeElement !== filter) void start();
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
