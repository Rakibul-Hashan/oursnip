import { currentTheme, onTheme, setTheme, type Theme } from "../shared/theme";
import {
  DEFAULT_SETTINGS,
  invoke,
  listen,
  type Settings,
  type SettingsPayload,
  type UpdateStatus,
} from "../shared/api";
import { APP_NAME, AUTHOR } from "../shared/brand";
import { HOTKEY_GROUPS, shortKey, type HotkeyField } from "../shared/hotkeys";
import { ICONS, type IconName, type Tone } from "../shared/icons";
import { EffectsForm } from "../shared/effects-form";
import { WebcamForm } from "../shared/webcam-form";
import { fillMic, readMic } from "../shared/mic";
import { RELEASES, ROADMAP } from "../shared/news";
import { mountTitlebar } from "../shared/titlebar";
import { attachEdgeFade, attachLevel, openUrl, renderSupport, showAlert, syncLevel } from "../shared/ui";
import { mountFiles } from "./files";
import { LangForm } from "./langs";
import { MarkForm } from "./mark-form";
import { mountSystem } from "./system";
import { attachRecorder } from "./hotkey";
import { FPS_CHOICES, formatSize, mbPerHour, QUALITIES, RESOLUTIONS } from "../shared/video";
import "./settings.css";

const $ = <T extends HTMLElement>(id: string): T => {
  const node = document.getElementById(id);
  if (!node) throw new Error(`#${id} missing`);
  return node as T;
};

// One row per hotkey, built from the shared list.
const hotkeyInputs = {} as Record<HotkeyField, HTMLInputElement>;
$("hotkey-groups").append(
  ...HOTKEY_GROUPS.map((g) => {
    const card = document.createElement("div");
    card.className = "card";
    card.toggleAttribute("data-adv", g.keys.every((k) => k.advanced));
    const title = document.createElement("h2");
    title.textContent = g.title;
    card.append(title);
    for (const k of g.keys) {
      const row = document.createElement("div");
      row.className = "row";
      row.toggleAttribute("data-adv", !!k.advanced);
      const name = document.createElement("span");
      const chip = document.createElement("span");
      chip.className = "chip";
      chip.dataset.tone = k.tone;
      chip.innerHTML = ICONS[k.icon];
      name.append(chip, k.label);
      const box = document.createElement("span");
      box.className = "hotkey";
      const input = document.createElement("input");
      input.className = "hotkey__input";
      input.readOnly = true;
      input.placeholder = "Off";
      input.setAttribute("aria-label", `${k.label}: press new keys`);
      const clear = document.createElement("button");
      clear.type = "button";
      clear.className = "btn btn--ghost";
      clear.textContent = "Clear";
      clear.setAttribute("aria-label", `Clear the keys for ${k.label}`);
      clear.addEventListener("click", () => {
        input.value = "";
        onHotkeyChange();
      });
      attachRecorder(input, () => onHotkeyChange());
      hotkeyInputs[k.field] = input;
      box.append(input, clear);
      row.append(name, box);
      card.append(row);
    }
    if (g.note) {
      const note = document.createElement("p");
      note.className = "note";
      note.textContent = g.note;
      card.append(note);
    }
    return card;
  }),
);
let toastTimer = 0;
const HOTKEY_FIELDS = Object.keys(hotkeyInputs) as HotkeyField[];

const f = {
  format: $<HTMLSelectElement>("format"),
  jpegQuality: $<HTMLInputElement>("jpegQuality"),
  saveDir: $<HTMLInputElement>("saveDir"),
  askSaveLocation: $<HTMLInputElement>("askSaveLocation"),
  copyAfterSave: $<HTMLInputElement>("copyAfterSave"),
  defaultColor: $<HTMLInputElement>("defaultColor"),
  defaultLineWidth: $<HTMLInputElement>("defaultLineWidth"),
  imgbbApiKey: $<HTMLInputElement>("imgbbApiKey"),
  autostart: $<HTMLInputElement>("autostart"),
  autoUpdate: $<HTMLInputElement>("autoUpdate"),
  enableGif: $<HTMLInputElement>("enableGif"),
  enableScrolling: $<HTMLInputElement>("enableScrolling"),
  gifFps: $<HTMLInputElement>("gifFps"),
  gifMaxSeconds: $<HTMLInputElement>("gifMaxSeconds"),
  gifShowCursor: $<HTMLInputElement>("gifShowCursor"),
  scrollStep: $<HTMLInputElement>("scrollStep"),
  scrollDelayMs: $<HTMLInputElement>("scrollDelayMs"),
  scrollMaxShots: $<HTMLInputElement>("scrollMaxShots"),
  enableVideo: $<HTMLInputElement>("enableVideo"),
  videoResolution: $<HTMLSelectElement>("videoResolution"),
  videoFps: $<HTMLSelectElement>("videoFps"),
  /** Slider: index into QUALITIES. */
  videoQuality: $<HTMLInputElement>("videoQuality"),
  videoCodec: $<HTMLSelectElement>("videoCodec"),
  videoSystemAudio: $<HTMLInputElement>("videoSystemAudio"),
  videoMic: $<HTMLSelectElement>("videoMic"),
  videoShowCursor: $<HTMLInputElement>("videoShowCursor"),
  videoDir: $<HTMLInputElement>("videoDir"),
  videoMaxMinutes: $<HTMLSelectElement>("videoMaxMinutes"),
  recCountdown: $<HTMLSelectElement>("recCountdown"),
  recBar: $<HTMLSelectElement>("recBar"),
  confirmDiscard: $<HTMLInputElement>("confirmDiscard"),
  recSetup: $<HTMLInputElement>("recSetup"),
  recBigCountdown: $<HTMLInputElement>("recBigCountdown"),
  recDashed: $<HTMLInputElement>("recDashed"),
  recPulse: $<HTMLInputElement>("recPulse"),
  recGrip: $<HTMLInputElement>("recGrip"),
  ocrAutoCopy: $<HTMLInputElement>("ocrAutoCopy"),
  openAfterUpdate: $<HTMLInputElement>("openAfterUpdate"),
  fxZoomLevel: $<HTMLInputElement>("fxZoomLevel"),
};

const addOptions = (select: HTMLSelectElement, items: { value: string; label: string }[]): void => {
  select.replaceChildren(...items.map(({ value, label }) => new Option(label, value)));
};
addOptions(f.videoResolution, RESOLUTIONS);
addOptions(f.videoFps, FPS_CHOICES.map((n) => ({ value: String(n), label: `${n} fps` })));
const MINUTES = [0, 1, 5, 10, 15, 30, 60, 120, 180];
addOptions(
  f.videoMaxMinutes,
  MINUTES.map((m) => ({ value: String(m), label: m === 0 ? "Never" : m < 60 ? `${m} min` : `${m / 60} h` })),
);

const qualityAt = (index: number): (typeof QUALITIES)[number] => QUALITIES[index] ?? QUALITIES[2]!;

// Sliders on level bars. Green/yellow/red shows how fast files grow.
attachLevel(f.jpegQuality, { format: (v) => `${v}%`, thresholds: { warn: 88, crit: 96 } });
attachLevel(f.defaultLineWidth, { format: (v) => `${v} px` });
attachLevel(f.scrollStep, { segments: 10, format: (v) => (v === 1 ? "1 notch" : `${v} notches`) });
attachLevel(f.scrollDelayMs, { format: (v) => `${v} ms` });
attachLevel(f.scrollMaxShots);
attachLevel(f.gifFps, { segments: 15, format: (v) => `${v} fps`, thresholds: { warn: 14, crit: 22 } });
attachLevel(f.gifMaxSeconds, { format: (v) => `${v} s` });
attachLevel(f.videoQuality, {
  segments: 10,
  format: (v) => qualityAt(v).label,
  thresholds: { warn: 2, crit: 3.2 },
});
attachLevel(f.fxZoomLevel, { segments: 8, format: (v) => `${v / 100}×` });
attachLevel($("markSize"), { segments: 15, format: (v) => `${v}%` });
attachLevel($("markOpacity"), { format: (v) => `${v}%` });
const SLIDERS = document.querySelectorAll<HTMLInputElement>('.level input[type="range"]');

/** Size estimate and hints, updated as options change. */
const syncVideoEstimate = (): void => {
  const s = read();
  const original = s.videoQuality === "original";
  $("video-estimate").textContent = `About ${formatSize(mbPerHour(s, 1920, 1080))}`;
  $("quality-hint").textContent = qualityAt(Number(f.videoQuality.value)).hint;
  $("resolution-hint").textContent = original
    ? "Original always records at full size"
    : "Smaller than your screen means softer text";
  $("resolution-row").classList.toggle("is-off", original);
  f.videoResolution.disabled = original;
};

const BAR_HINTS: Record<Settings["recBar"], string> = {
  full: "You can still collapse or hide it with one click",
  dot: "Drag it anywhere, even onto the taskbar. Click it for the toolbar",
  hidden: "Stop with the capture hotkey or from the tray",
};
const syncBarHint = (): void => {
  $("bar-hint").textContent = BAR_HINTS[f.recBar.value as Settings["recBar"]] ?? "";
};

/** Number input → clamped integer, falling back to the default. */
const num = (input: HTMLInputElement, min: number, max: number, fallback: number): number => {
  const v = Math.round(Number(input.value));
  return Number.isFinite(v) && input.value !== "" ? Math.min(max, Math.max(min, v)) : fallback;
};

const status = $<HTMLSpanElement>("status");
const errorsBox = $<HTMLDivElement>("hotkey-errors");
const saveBtn = $<HTMLButtonElement>("save");

// ------------------------------------------------------------- navigation --
const content = $("content");
const refreshFade = attachEdgeFade(content);
const navButtons = new Map<string, HTMLButtonElement>();

/** Pages without anything to save. */
const PLAIN_PANES = ["home", "recent"];
let openId = "home";
const openPane = (id: string): void => {
  if (!navButtons.has(id)) return;
  openId = id;
  $("foot").hidden = PLAIN_PANES.includes(id);
  document.querySelectorAll<HTMLElement>(".pane").forEach((p) => p.classList.toggle("is-open", p.dataset.pane === id));
  navButtons.forEach((b, key) => (key === id ? b.setAttribute("aria-current", "page") : b.removeAttribute("aria-current")));
  content.scrollTop = 0;
  refreshFade();
};

document.querySelectorAll<HTMLElement>(".pane").forEach((pane) => {
  const { pane: id = "", title = "", icon = "home", tint = "cyan" } = pane.dataset;
  const heading = document.createElement("h1");
  heading.className = "pane__title";
  heading.textContent = title;
  pane.prepend(heading);
  const b = document.createElement("button");
  b.type = "button";
  b.className = "nav";
  b.toggleAttribute("data-adv", pane.hasAttribute("data-adv"));
  const chip = document.createElement("span");
  chip.className = "chip";
  chip.dataset.tone = tint;
  chip.innerHTML = ICONS[icon as IconName];
  b.append(chip, title);
  b.addEventListener("click", () => openPane(id));
  navButtons.set(id, b);
  $("nav").append(b);
});
attachEdgeFade($("nav"));

// Simple / Advanced: applies at once. Hidden options keep their values.
const root = document.documentElement;
let advanced = false;
const showLevel = (on: boolean): void => {
  advanced = on;
  root.dataset.level = on ? "advanced" : "simple";
  document.querySelectorAll<HTMLInputElement>('input[name="level"]').forEach((i) => (i.checked = (i.value === "advanced") === on));
  if (!on && navButtons.get(openId)?.hasAttribute("data-adv")) openPane("home");
};
$("level").append(
  ...["simple", "advanced"].map((value) => {
    const option = document.createElement("label");
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "level";
    input.value = value;
    input.addEventListener("change", () => {
      showLevel(value === "advanced");
      invoke("set_advanced", { advanced }).catch((e) => setStatus(String(e), "error"));
    });
    const text = document.createElement("span");
    text.textContent = value === "advanced" ? "Advanced" : "Simple";
    option.append(input, text);
    return option;
  }),
);
showLevel(false);

// Light / dark: applies at once, no Save needed.
const THEMES: Array<{ value: Theme; label: string; icon: IconName }> = [
  { value: "light", label: "Light", icon: "sun" },
  { value: "dark", label: "Dark", icon: "moon" },
];
$("theme").append(
  ...THEMES.map(({ value, label, icon }) => {
    const option = document.createElement("label");
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "theme";
    input.addEventListener("change", () => setTheme(value));
    onTheme((theme) => (input.checked = theme === value));
    const text = document.createElement("span");
    text.innerHTML = ICONS[icon];
    text.append(label);
    option.append(input, text);
    return option;
  }),
);

/** Red count next to a section that needs attention. */
const setBadge = (id: string, count: number): void => {
  const b = navButtons.get(id);
  b?.querySelector(".badge-count")?.remove();
  if (!b || !count) return;
  const badge = document.createElement("span");
  badge.className = "badge-count";
  badge.textContent = String(count);
  b.append(badge);
};

const setStatus = (text: string, kind: "ok" | "error" | "" = ""): void => {
  status.textContent = text;
  status.dataset.kind = kind;
};

openPane("home");

const markDirty = (): void => setStatus("Unsaved changes");

const effects = new EffectsForm(markDirty);
$("effects").append(effects.element);
$("webcam").querySelector("h2")!.after(new WebcamForm().element);
const langForm = new LangForm($("ocr-langs"), markDirty);
const markForm = new MarkForm(markDirty);
mountSystem($("system"), $("system-name"), $("system-copy"));

const fill = (s: Settings): void => {
  for (const k of HOTKEY_FIELDS) hotkeyInputs[k].value = s[k];
  f.format.value = s.format;
  f.jpegQuality.value = String(s.jpegQuality);
  f.saveDir.value = s.saveDir;
  f.askSaveLocation.checked = s.askSaveLocation;
  f.copyAfterSave.checked = s.copyAfterSave;
  f.defaultColor.value = s.defaultColor;
  f.defaultLineWidth.value = String(s.defaultLineWidth);
  f.imgbbApiKey.value = s.imgbbApiKey;
  f.autostart.checked = s.autostart;
  f.autoUpdate.checked = s.autoUpdate;
  f.enableGif.checked = s.enableGif;
  f.enableScrolling.checked = s.enableScrolling;
  f.gifFps.value = String(s.gifFps);
  f.gifMaxSeconds.value = String(s.gifMaxSeconds);
  f.gifShowCursor.checked = s.gifShowCursor;
  f.scrollStep.value = String(s.scrollStep);
  f.scrollDelayMs.value = String(s.scrollDelayMs);
  f.scrollMaxShots.value = String(s.scrollMaxShots);
  f.enableVideo.checked = s.enableVideo;
  f.videoResolution.value = s.videoResolution;
  f.videoFps.value = String(s.videoFps);
  f.videoQuality.value = String(Math.max(0, QUALITIES.findIndex((q) => q.value === s.videoQuality)));
  f.videoCodec.value = s.videoCodec;
  f.videoSystemAudio.checked = s.videoSystemAudio;
  fillMic(f.videoMic, s);
  f.videoShowCursor.checked = s.videoShowCursor;
  f.videoDir.value = s.videoDir;
  // Keep a hand-edited value selectable instead of silently changing it.
  if (!MINUTES.includes(s.videoMaxMinutes)) {
    f.videoMaxMinutes.append(new Option(`${s.videoMaxMinutes} min`, String(s.videoMaxMinutes)));
  }
  f.videoMaxMinutes.value = String(s.videoMaxMinutes);
  f.recCountdown.value = String(s.recCountdown);
  f.recBar.value = s.recBar;
  f.confirmDiscard.checked = s.confirmDiscard;
  f.recSetup.checked = s.recSetup;
  f.recBigCountdown.checked = s.recBigCountdown;
  f.recDashed.checked = s.recDashed;
  f.recPulse.checked = s.recPulse;
  f.recGrip.checked = s.recGrip;
  f.ocrAutoCopy.checked = s.ocrAutoCopy;
  langForm.fill(s);
  f.openAfterUpdate.checked = s.openAfterUpdate;
  f.fxZoomLevel.value = String(s.fxZoomLevel);
  effects.fill(s);
  markForm.fill(s);
  SLIDERS.forEach(syncLevel);
  syncBarHint();
  syncHotkeyTile();
  syncQuality();
  syncVideoEstimate();
};

const read = (): Settings => ({
  ...(Object.fromEntries(HOTKEY_FIELDS.map((k) => [k, hotkeyInputs[k].value.trim()])) as Record<HotkeyField, string>),
  format: f.format.value === "jpg" ? "jpg" : "png",
  jpegQuality: Number(f.jpegQuality.value) || DEFAULT_SETTINGS.jpegQuality,
  saveDir: f.saveDir.value.trim(),
  askSaveLocation: f.askSaveLocation.checked,
  copyAfterSave: f.copyAfterSave.checked,
  defaultColor: f.defaultColor.value,
  defaultLineWidth: Math.min(40, Math.max(1, Number(f.defaultLineWidth.value) || 3)),
  imgbbApiKey: f.imgbbApiKey.value.trim(),
  autostart: f.autostart.checked,
  autoUpdate: f.autoUpdate.checked,
  enableGif: f.enableGif.checked,
  enableScrolling: f.enableScrolling.checked,
  gifFps: num(f.gifFps, 1, 30, DEFAULT_SETTINGS.gifFps),
  gifMaxSeconds: num(f.gifMaxSeconds, 1, 300, DEFAULT_SETTINGS.gifMaxSeconds),
  gifShowCursor: f.gifShowCursor.checked,
  scrollStep: num(f.scrollStep, 1, 10, DEFAULT_SETTINGS.scrollStep),
  scrollDelayMs: num(f.scrollDelayMs, 100, 3000, DEFAULT_SETTINGS.scrollDelayMs),
  scrollMaxShots: num(f.scrollMaxShots, 2, 300, DEFAULT_SETTINGS.scrollMaxShots),
  enableVideo: f.enableVideo.checked,
  videoResolution: (f.videoResolution.value || DEFAULT_SETTINGS.videoResolution) as Settings["videoResolution"],
  videoFps: Number(f.videoFps.value) || DEFAULT_SETTINGS.videoFps,
  videoQuality: qualityAt(Number(f.videoQuality.value)).value,
  videoCodec: f.videoCodec.value === "hevc" ? "hevc" : "h264",
  videoSystemAudio: f.videoSystemAudio.checked,
  ...readMic(f.videoMic),
  videoShowCursor: f.videoShowCursor.checked,
  videoDir: f.videoDir.value.trim(),
  videoMaxMinutes: Number(f.videoMaxMinutes.value) || 0,
  recCountdown: Number(f.recCountdown.value),
  recBar: f.recBar.value as Settings["recBar"],
  confirmDiscard: f.confirmDiscard.checked,
  recSetup: f.recSetup.checked,
  recBigCountdown: f.recBigCountdown.checked,
  recDashed: f.recDashed.checked,
  recPulse: f.recPulse.checked,
  recGrip: f.recGrip.checked,
  ocrLangs: langForm.read(),
  ocrAutoCopy: f.ocrAutoCopy.checked,
  openAfterUpdate: f.openAfterUpdate.checked,
  ...effects.read(),
  fxZoomLevel: num(f.fxZoomLevel, 125, 300, DEFAULT_SETTINGS.fxZoomLevel),
  mark: markForm.read(),
  webcam: DEFAULT_SETTINGS.webcam, // these two have their own commands
  tools: DEFAULT_SETTINGS.tools,
  advanced,
  lastVersion: "",
  theme: currentTheme(),
});

/** Grey out modules that this build does not contain. */
const showFeatures = (features: SettingsPayload["features"]): void => {
  const starters: Array<[string, boolean]> = [
    ["videoArea", features.video],
    ["gif", features.gif],
    ["scroll", features.scrolling],
  ];
  for (const [action, on] of starters) document.querySelector<HTMLElement>(`.starter[data-run="${action}"]`)!.hidden = !on;
  const cards: Array<[string, boolean]> = [
    ["card-gif", features.gif],
    ["card-scroll", features.scrolling],
    ["card-video", features.video],
    ["card-update", features.autoUpdate],
  ];
  for (const [id, available] of cards) {
    const card = $(id);
    card.classList.toggle("is-unavailable", !available);
    card.querySelectorAll<HTMLInputElement | HTMLButtonElement | HTMLSelectElement>("input, button, select").forEach((i) => {
      if (!available) i.disabled = true;
    });
    card.querySelector<HTMLElement>(".feature-missing")!.hidden = available;
  }
};

const syncQuality = (): void => {
  $("quality-row").hidden = f.format.value !== "jpg";
};

/** What the app can capture, all equally important. */
const STARTERS: Array<{ action: string; title: string; text: string; icon: IconName; tone: Tone; key: HotkeyField }> = [
  { action: "capture", title: "Screenshot", text: "Mark it up, copy, save", icon: "area", tone: "cyan", key: "hotkeyCapture" },
  { action: "videoArea", title: "Video", text: "Area, window or screen", icon: "video", tone: "red", key: "hotkeyVideo" },
  { action: "text", title: "Copy text", text: "Read text from any picture", icon: "scanText", tone: "green", key: "hotkeyText" },
  { action: "gif", title: "GIF", text: "Short loops to share", icon: "gif", tone: "orange", key: "hotkeyGif" },
  { action: "scroll", title: "Scrolling", text: "A long page in one image", icon: "scroll", tone: "violet", key: "hotkeyScroll" },
];
$("starters").append(
  ...STARTERS.map((s) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "card starter";
    b.dataset.run = s.action;
    b.dataset.key = s.key;
    const icon = document.createElement("span");
    icon.className = "chip starter__icon";
    icon.dataset.tone = s.tone;
    icon.innerHTML = ICONS[s.icon];
    const title = document.createElement("strong");
    title.textContent = s.title;
    const text = document.createElement("span");
    text.className = "muted";
    text.textContent = s.text;
    b.append(icon, title, text, document.createElement("kbd"));
    return b;
  }),
);

const syncHotkeyTile = (): void => {
  document.querySelectorAll<HTMLElement>(".starter").forEach((b) => {
    const keys = shortKey(hotkeyInputs[b.dataset.key as HotkeyField].value);
    const kbd = b.querySelector("kbd")!;
    kbd.textContent = keys;
    kbd.hidden = !keys;
  });
};

function onHotkeyChange(): void {
  markDirty();
  syncHotkeyTile();
}

let warnedAboutHotkeys = false;
const showPayload = (p: SettingsPayload): void => {
  fill(p.settings);
  showFeatures(p.features);
  f.saveDir.placeholder = p.resolvedSaveDir;
  f.videoDir.placeholder = p.resolvedVideoDir;
  $("settings-file").textContent = p.settingsFile;
  $("version").textContent = `OurSnip ${p.version}`;
  showLevel(p.settings.advanced);
  $("news").hidden = !p.justUpdated;
  $("news-title").textContent = `Updated to ${p.version}. What’s new:`;
  errorsBox.hidden = p.hotkeyErrors.length === 0;
  setBadge("hotkeys", p.hotkeyErrors.length);
  if (p.hotkeyErrors.some((e) => e.startsWith("Capture area")) && !warnedAboutHotkeys) {
    warnedAboutHotkeys = true;
    void showAlert({
      title: "A hotkey is already taken",
      text: "Another app, such as Lightshot, is using the capture key. Quit that app or choose other keys here.",
      confirm: "Choose keys",
      cancel: "Later",
    }).then(({ confirmed }) => confirmed && openPane("hotkeys"));
  }
  errorsBox.replaceChildren(
    ...p.hotkeyErrors.map((msg) => {
      const line = document.createElement("div");
      line.textContent = msg;
      return line;
    }),
  );
};

const save = async (): Promise<void> => {
  saveBtn.disabled = true;
  try {
    await markForm.save();
    const payload = await invoke<SettingsPayload>("save_settings", { settings: read() });
    showPayload(payload);
    if (payload.hotkeyErrors.length) setStatus("Saved, but a hotkey could not be registered", "error");
    else setStatus("Saved", "ok");
  } catch (e) {
    setStatus(String(e), "error");
  } finally {
    saveBtn.disabled = false;
  }
};

// ------------------------------------------------------------------ wiring --
document.title = APP_NAME;
mountTitlebar($("titlebar"), APP_NAME);
const refreshFiles = mountFiles($("files"), $("home-files"), $("files-filter"), (text, kind = "ok") => {
  // The footer is hidden on these pages.
  const toast = $("toast");
  toast.textContent = text;
  toast.dataset.kind = kind;
  toast.classList.add("is-shown");
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => toast.classList.remove("is-shown"), 3500);
});
// Files may have been moved or deleted in Explorer meanwhile.
window.addEventListener("focus", refreshFiles);
const bullets = (list: HTMLElement, changes: string[]): void =>
  list.append(
    ...changes.map((text) => {
      const li = document.createElement("li");
      li.textContent = text;
      return li;
    }),
  );
bullets(document.querySelector<HTMLElement>("[data-news]")!, RELEASES[0]!.changes);
$("releases").append(
  ...RELEASES.map((r, i) => {
    const box = document.createElement("details");
    box.className = "release";
    box.name = "release"; // one open at a time
    box.open = i === 0;
    const title = document.createElement("summary");
    const date = document.createElement("small");
    date.className = "muted";
    date.textContent = r.date;
    title.append(`Version ${r.version}`, date);
    const list = document.createElement("ul");
    list.className = "bullets";
    bullets(list, r.changes);
    box.append(title, list);
    return box;
  }),
);
$("news-close").addEventListener("click", () => {
  $("news").hidden = true;
  void invoke("dismiss_whats_new");
});
$("roadmap").append(
  ...ROADMAP.map((plan) => {
    const row = document.createElement("div");
    row.className = "plan";
    const chip = document.createElement("span");
    chip.className = "chip";
    chip.dataset.tone = plan.tone;
    chip.innerHTML = ICONS[plan.icon];
    const text = document.createElement("span");
    const about = document.createElement("small");
    about.className = "muted";
    about.textContent = plan.text;
    text.append(plan.title, about);
    row.append(chip, text);
    return row;
  }),
);
document.querySelector("[data-author]")!.textContent = AUTHOR;
document.querySelectorAll<HTMLElement>("[data-support]").forEach((box) => renderSupport(box));
$("repo-link").addEventListener("click", () => openUrl("https://github.com/Rakibul-Hashan/oursnip"));

document.querySelectorAll<HTMLButtonElement>("[data-goto]").forEach((b) =>
  b.addEventListener("click", () => openPane(b.dataset.goto!)),
);
document.querySelectorAll<HTMLButtonElement>("[data-run]").forEach((b) =>
  b.addEventListener("click", () => {
    invoke("launcher_run", { action: b.dataset.run, delay: 0 }).catch((e) => setStatus(String(e), "error"));
  }),
);
f.recBar.addEventListener("change", syncBarHint);

for (const input of Object.values(f)) {
  input.addEventListener("input", markDirty);
  input.addEventListener("change", markDirty);
}
f.format.addEventListener("change", syncQuality);
for (const input of [f.videoResolution, f.videoFps, f.videoQuality, f.videoCodec, f.videoSystemAudio, f.videoMic]) {
  input.addEventListener("input", syncVideoEstimate);
}
$("browse-video").addEventListener("click", async () => {
  const dir = await invoke<string | null>("pick_folder");
  if (dir) {
    f.videoDir.value = dir;
    markDirty();
  }
});

$("browse").addEventListener("click", async () => {
  const dir = await invoke<string | null>("pick_folder");
  if (dir) {
    f.saveDir.value = dir;
    markDirty();
  }
});
$("open-folder").addEventListener("click", () => {
  invoke("open_save_folder").catch((e) => setStatus(String(e), "error"));
});
$("toggle-key").addEventListener("click", (e) => {
  const btn = e.currentTarget as HTMLButtonElement;
  const hidden = f.imgbbApiKey.type === "password";
  f.imgbbApiKey.type = hidden ? "text" : "password";
  btn.textContent = hidden ? "Hide" : "Show";
});
$("imgbb-link").addEventListener("click", (e) => {
  e.preventDefault();
  void invoke("open_url", { url: "https://api.imgbb.com/" });
});
$("reset").addEventListener("click", () => {
  void showAlert({
    title: "Restore all default settings?",
    text: "Your hotkeys, folders and ImgBB key go back to their defaults when you press Save.",
    confirm: "Restore",
    cancel: "Cancel",
  }).then(({ confirmed }) => {
    if (!confirmed) return;
    fill({ ...DEFAULT_SETTINGS });
    markDirty();
  });
});
saveBtn.addEventListener("click", () => void save());
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
    e.preventDefault();
    void save();
  }
});

// ------------------------------------------------------------------ updates --
const updateText = $("update-text");
const updateCheck = $<HTMLButtonElement>("update-check");
const updateInstall = $<HTMLButtonElement>("update-install");
const updateProgress = $<HTMLProgressElement>("update-progress");
const updateNotes = $<HTMLPreElement>("update-notes");

const renderUpdate = (u: UpdateStatus): void => {
  updateInstall.hidden = u.state !== "available";
  updateCheck.disabled = u.state === "checking" || u.state === "downloading" || u.state === "unavailable";
  updateProgress.hidden = u.state !== "downloading";
  updateProgress.value = u.progress ?? 0;
  updateNotes.hidden = !(u.state === "available" && u.notes);
  updateNotes.textContent = u.notes ?? "";
  const text: Record<UpdateStatus["state"], string> = {
    idle: `Version ${u.current}`,
    checking: "Checking…",
    none: `You have the latest version (${u.current}).`,
    available: `Version ${u.version} is available (you have ${u.current}).`,
    downloading: `Downloading ${u.version}… ${Math.round(u.progress ?? 0)}%. The app restarts when done.`,
    error: u.message ?? "Update failed",
    unavailable: "Auto-update is not included in this build.",
  };
  updateText.textContent = text[u.state];
  $("home-update").textContent = text[u.state];
  setBadge("updates", u.state === "available" ? 1 : 0);
};

updateCheck.addEventListener("click", () => {
  invoke<UpdateStatus>("check_update").then(renderUpdate).catch((e) => setStatus(String(e), "error"));
});
updateInstall.addEventListener("click", () => {
  updateInstall.disabled = true;
  invoke("install_update")
    .catch((e) => setStatus(String(e), "error"))
    .finally(() => (updateInstall.disabled = false));
});
void listen<UpdateStatus>("update:status", renderUpdate);
// Tray "Update…" item: bring the Updates card into view (and check if we haven't yet).
void listen("update:focus", () => {
  openPane("updates");
  invoke<UpdateStatus>("update_status")
    .then((u) => (u.state === "idle" || u.state === "none" ? invoke<UpdateStatus>("check_update") : u))
    .then(renderUpdate)
    .catch(() => undefined);
});
invoke<UpdateStatus>("update_status").then(renderUpdate).catch(() => undefined);

// Launcher and tray open a section directly ("settings" keeps the current one).
void listen<string>("settings:pane", openPane);
// "Don't ask me again" was ticked in the alert window.
void listen("settings:changed", () => {
  f.confirmDiscard.checked = false;
});

invoke<SettingsPayload>("get_settings")
  .then(showPayload)
  .catch((e) => setStatus(String(e), "error"));
