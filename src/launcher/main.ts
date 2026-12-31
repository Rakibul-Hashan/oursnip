import { currentTheme, onTheme, setTheme } from "../shared/theme";
import { DEFAULT_SETTINGS, invoke, isTauri, listen, type OverlayConfig, type Settings, type RecStatus, type SettingsPayload, type UpdateStatus } from "../shared/api";
import { APP_NAME } from "../shared/brand";
import { shortKey, withKey, type HotkeyField } from "../shared/hotkeys";
import { ICONS, type IconName, type Tone } from "../shared/icons";
import { renderSupport } from "../shared/ui";
import "./launcher.css";

const $ = (id: string): HTMLElement => document.getElementById(id)!;

type Tile = {
  action: string;
  label: string;
  icon: IconName;
  tone: Tone;
  key?: HotkeyField;
  /** Only while this module is compiled in. */
  needs?: keyof OverlayConfig["features"];
  /** Not possible while a recording runs. */
  capture?: boolean;
};

const TILES: Tile[] = [
  { action: "capture", label: "Capture area", icon: "area", tone: "cyan", key: "hotkeyCapture", capture: true },
  { action: "instant", label: "Full screen", icon: "screen", tone: "blue", key: "hotkeyInstantSave" },
  { action: "scroll", label: "Scrolling", icon: "scroll", tone: "violet", key: "hotkeyScroll", needs: "scrolling", capture: true },
  { action: "text", label: "Copy text", icon: "scanText", tone: "green", key: "hotkeyText", capture: true },
  { action: "videoArea", label: "Video of area", icon: "video", tone: "red", key: "hotkeyVideo", needs: "video", capture: true },
  { action: "video", label: "Window", icon: "windows", tone: "pink", key: "hotkeyVideoWindow", needs: "video", capture: true },
  { action: "gif", label: "GIF", icon: "gif", tone: "orange", key: "hotkeyGif", needs: "gif", capture: true },
  { action: "recent", label: "Recent", icon: "history", tone: "cyan" },
  { action: "screenshots", label: "Folder", icon: "folder", tone: "amber", key: "hotkeyFolder" },
];
const DELAYS = [0, 3, 5, 10];

let delay = 0;
const buttons = new Map<string, HTMLButtonElement>();
const updateBadge = document.createElement("span");
updateBadge.className = "badge-count";
updateBadge.textContent = "1";
updateBadge.title = "An update is available";
updateBadge.hidden = true;

const run = (action: string): void => {
  void invoke("launcher_run", { action, delay }).catch((e) => console.error(e));
};

for (const t of TILES) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "app";
  const icon = document.createElement("span");
  icon.className = "app__icon";
  icon.dataset.tone = t.tone;
  icon.innerHTML = ICONS[t.icon];
  b.append(icon, t.label, document.createElement("small"));
  // With an update waiting, the app tile leads straight to it.
  b.addEventListener("click", () => run(t.action === "home" && !updateBadge.hidden ? "updates" : t.action));
  if (t.action === "home") icon.append(updateBadge);
  buttons.set(t.action, b);
  $("tiles").append(b);
}

$("delay").append(
  ...DELAYS.map((d) => {
    const label = document.createElement("label");
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "delay";
    input.checked = d === 0;
    input.addEventListener("change", () => (delay = d));
    const text = document.createElement("span");
    text.textContent = d ? `${d} s` : "Off";
    label.append(input, text);
    return label;
  }),
);

$("name").textContent = APP_NAME;
$("theme").addEventListener("click", () => setTheme(currentTheme() === "dark" ? "light" : "dark"));
onTheme((theme) => {
  const b = $("theme");
  b.innerHTML = ICONS[theme === "dark" ? "sun" : "moon"];
  b.title = theme === "dark" ? "Switch to light mode" : "Switch to dark mode";
  b.setAttribute("aria-label", b.title);
});
$("home").innerHTML = ICONS.home;
$("home").addEventListener("click", () => run("home"));
$("quit").innerHTML = ICONS.power;
$("quit").addEventListener("click", () => run("quit"));
$("live-stop").addEventListener("click", () => {
  void invoke("stop_recording");
  void invoke("close_launcher");
});
$("live-stop").innerHTML = ICONS.stop;
$("live-show").innerHTML = ICONS.toolbar;
$("live-pause").addEventListener("click", () => void invoke("toggle_pause"));
$("live-show").addEventListener("click", () => {
  void invoke("set_bar_mode", { mode: "full" });
  void invoke("close_launcher");
});
renderSupport($("support"), true);

const showUpdate = (u: UpdateStatus): void => {
  updateBadge.hidden = u.state !== "available";
};

const showRecording = (rec: RecStatus | null): void => {
  const live = !!rec && ["countdown", "recording", "paused", "processing"].includes(rec.state);
  const paused = rec?.state === "paused";
  $("live").hidden = !live;
  $("delay-row").hidden = live;
  $("live").classList.toggle("is-paused", paused);
  $("live-text").textContent = paused ? "Paused" : rec?.state === "processing" ? "Saving…" : "Recording";
  const pause = $("live-pause");
  pause.innerHTML = ICONS[paused ? "play" : "pause"];
  pause.title = withKey(paused ? "Resume" : "Pause", keys.hotkeyPause);
  pause.setAttribute("aria-label", pause.title);
  // Scrolling capture cannot be paused.
  pause.hidden = rec?.kind === "scroll" || rec?.kind === "shot";
  $("live-stop").title = withKey("Stop and save", keys.hotkeyStop);
  $("live-stop").setAttribute("aria-label", $("live-stop").title);
  for (const t of TILES) buttons.get(t.action)!.disabled = live && !!t.capture;
};

let keys: Settings = DEFAULT_SETTINGS;
const refresh = async (): Promise<void> => {
  const [p, rec, update] = await Promise.all([
    invoke<SettingsPayload>("get_settings"),
    invoke<RecStatus | null>("rec_status"),
    invoke<UpdateStatus>("update_status"),
  ]);
  keys = p.settings;
  for (const t of TILES) {
    const b = buttons.get(t.action)!;
    b.hidden = !!t.needs && !p.features[t.needs];
    b.querySelector("small")!.textContent = t.key ? shortKey(keys[t.key]) : "";
  }
  showRecording(rec);
  showUpdate(update);
  buttons.get("capture")!.focus();
};

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") void invoke("close_launcher");
});
window.addEventListener("contextmenu", (e) => e.preventDefault());
void listen<RecStatus>("rec:status", showRecording);
void listen("launcher:open", () => void refresh());
void listen<UpdateStatus>("update:status", showUpdate);
void refresh();

// Browser preview: launcher.html?rec=recording|paused
const demo = new URLSearchParams(location.search).get("rec");
if (!isTauri() && demo) {
  window.setTimeout(
    () => showRecording({ state: demo as RecStatus["state"], kind: "video", label: "", path: null, maxSeconds: 0 }),
    200,
  );
}
