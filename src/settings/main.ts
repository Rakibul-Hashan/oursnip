import "../shared/theme.css";
import "./settings.css";
import {
  DEFAULT_SETTINGS,
  invoke,
  listen,
  type Settings,
  type SettingsPayload,
  type UpdateStatus,
} from "../shared/api";
import { APP_NAME } from "../shared/brand";
import { attachRecorder } from "./hotkey";
import { FPS_CHOICES, formatSize, mbPerHour, QUALITIES, RESOLUTIONS } from "../shared/video";

const $ = <T extends HTMLElement>(id: string): T => {
  const node = document.getElementById(id);
  if (!node) throw new Error(`#${id} missing`);
  return node as T;
};

const f = {
  hotkeyCapture: $<HTMLInputElement>("hotkeyCapture"),
  hotkeyInstantSave: $<HTMLInputElement>("hotkeyInstantSave"),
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
  videoQuality: $<HTMLSelectElement>("videoQuality"),
  videoCodec: $<HTMLSelectElement>("videoCodec"),
  videoSystemAudio: $<HTMLInputElement>("videoSystemAudio"),
  videoMic: $<HTMLInputElement>("videoMic"),
  videoShowCursor: $<HTMLInputElement>("videoShowCursor"),
  videoDir: $<HTMLInputElement>("videoDir"),
};

const addOptions = (select: HTMLSelectElement, items: { value: string; label: string }[]): void => {
  select.replaceChildren(...items.map(({ value, label }) => new Option(label, value)));
};
addOptions(f.videoResolution, RESOLUTIONS);
addOptions(f.videoFps, FPS_CHOICES.map((n) => ({ value: String(n), label: `${n} fps` })));
addOptions(f.videoQuality, QUALITIES);

/** "≈ 900 MB per hour" for a 1920×1080 screen, updated as options change. */
const syncVideoEstimate = (): void => {
  const s = read();
  const q = QUALITIES.find((x) => x.value === s.videoQuality);
  $("video-estimate").textContent =
    `About ${formatSize(mbPerHour(s, 1920, 1080))} per hour for a 1920×1080 screen. ${q?.hint ?? ""} ` +
    "Busy screens can come out a little larger, still screens a little smaller.";
};

/** Number input → clamped integer, falling back to the default. */
const num = (input: HTMLInputElement, min: number, max: number, fallback: number): number => {
  const v = Math.round(Number(input.value));
  return Number.isFinite(v) && input.value !== "" ? Math.min(max, Math.max(min, v)) : fallback;
};

const status = $<HTMLSpanElement>("status");
const errorsBox = $<HTMLDivElement>("hotkey-errors");
const saveBtn = $<HTMLButtonElement>("save");

const setStatus = (text: string, kind: "ok" | "error" | "" = ""): void => {
  status.textContent = text;
  status.dataset.kind = kind;
};

const markDirty = (): void => setStatus("Unsaved changes");

const fill = (s: Settings): void => {
  f.hotkeyCapture.value = s.hotkeyCapture;
  f.hotkeyInstantSave.value = s.hotkeyInstantSave;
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
  f.videoQuality.value = s.videoQuality;
  f.videoCodec.value = s.videoCodec;
  f.videoSystemAudio.checked = s.videoSystemAudio;
  f.videoMic.checked = s.videoMic;
  f.videoShowCursor.checked = s.videoShowCursor;
  f.videoDir.value = s.videoDir;
  syncQuality();
  syncVideoEstimate();
};

const read = (): Settings => ({
  hotkeyCapture: f.hotkeyCapture.value.trim(),
  hotkeyInstantSave: f.hotkeyInstantSave.value.trim(),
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
  videoQuality: (f.videoQuality.value || DEFAULT_SETTINGS.videoQuality) as Settings["videoQuality"],
  videoCodec: f.videoCodec.value === "hevc" ? "hevc" : "h264",
  videoSystemAudio: f.videoSystemAudio.checked,
  videoMic: f.videoMic.checked,
  videoShowCursor: f.videoShowCursor.checked,
  videoDir: f.videoDir.value.trim(),
});

/** Grey out modules that this build does not contain. */
const showFeatures = (features: SettingsPayload["features"]): void => {
  const cards: Array<[string, boolean]> = [
    ["card-gif", features.gif],
    ["card-scroll", features.scrolling],
    ["card-video", features.video],
    ["card-update", features.autoUpdate],
  ];
  for (const [id, available] of cards) {
    const card = $(id);
    card.classList.toggle("is-unavailable", !available);
    card.querySelectorAll<HTMLInputElement | HTMLButtonElement>("input, button").forEach((i) => (i.disabled = !available));
    card.querySelector<HTMLElement>(".feature-missing")!.hidden = available;
  }
};

const syncQuality = (): void => {
  $("quality-row").hidden = f.format.value !== "jpg";
  $("quality-out").textContent = f.jpegQuality.value;
};

const showPayload = (p: SettingsPayload): void => {
  fill(p.settings);
  showFeatures(p.features);
  f.saveDir.placeholder = p.resolvedSaveDir;
  f.videoDir.placeholder = p.resolvedVideoDir;
  $("settings-file").textContent = p.settingsFile;
  $("version").textContent = `v${p.version}`;
  errorsBox.hidden = p.hotkeyErrors.length === 0;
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
    const payload = await invoke<SettingsPayload>("save_settings", { settings: read() });
    showPayload(payload);
    if (payload.hotkeyErrors.length) setStatus("Saved, but a hotkey could not be registered", "error");
    else setStatus("Saved ✓", "ok");
  } catch (e) {
    setStatus(String(e), "error");
  } finally {
    saveBtn.disabled = false;
  }
};

// ------------------------------------------------------------------ wiring --
document.title = `${APP_NAME} Settings`;
document.querySelector("[data-app-name]")!.textContent = APP_NAME;

attachRecorder(f.hotkeyCapture, markDirty);
attachRecorder(f.hotkeyInstantSave, markDirty);
document.querySelectorAll<HTMLButtonElement>("[data-clear]").forEach((btn) =>
  btn.addEventListener("click", (e) => {
    e.preventDefault();
    $<HTMLInputElement>(btn.dataset.clear!).value = "";
    markDirty();
  }),
);

for (const input of Object.values(f)) {
  input.addEventListener("input", markDirty);
  input.addEventListener("change", markDirty);
}
f.format.addEventListener("change", syncQuality);
for (const input of [f.videoResolution, f.videoFps, f.videoQuality, f.videoCodec, f.videoSystemAudio, f.videoMic]) {
  input.addEventListener("change", syncVideoEstimate);
}
$("browse-video").addEventListener("click", async () => {
  const dir = await invoke<string | null>("pick_folder");
  if (dir) {
    f.videoDir.value = dir;
    markDirty();
  }
});
f.jpegQuality.addEventListener("input", syncQuality);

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
  fill({ ...DEFAULT_SETTINGS });
  markDirty();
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
    downloading: `Downloading ${u.version}… ${Math.round(u.progress ?? 0)}% — the app restarts when done.`,
    error: `⚠ ${u.message ?? "Update failed"}`,
    unavailable: "Auto-update is not included in this build.",
  };
  updateText.textContent = text[u.state];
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
  $("card-update").scrollIntoView({ behavior: "smooth", block: "center" });
  invoke<UpdateStatus>("update_status")
    .then((u) => (u.state === "idle" || u.state === "none" ? invoke<UpdateStatus>("check_update") : u))
    .then(renderUpdate)
    .catch(() => undefined);
});
invoke<UpdateStatus>("update_status").then(renderUpdate).catch(() => undefined);

invoke<SettingsPayload>("get_settings")
  .then(showPayload)
  .catch((e) => setStatus(String(e), "error"));
