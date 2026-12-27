import "../shared/theme.css";
import { invoke, listen, type OverlayConfig, type RecStatus, type SettingsPayload, type UpdateStatus } from "../shared/api";
import { APP_NAME } from "../shared/brand";
import { ICONS, type IconName } from "../shared/icons";
import { renderSupport } from "../shared/ui";
import "./launcher.css";

const $ = (id: string): HTMLElement => document.getElementById(id)!;

type Tile = {
  action: string;
  label: string;
  icon: IconName;
  cls?: string;
  /** Only while this module is compiled in. */
  needs?: keyof OverlayConfig["features"];
  /** Not possible while a recording runs. */
  capture?: boolean;
};

const TILES: Tile[] = [
  { action: "capture", label: "Capture area", icon: "area", cls: "app--primary", capture: true },
  { action: "instant", label: "Full screen", icon: "screen", capture: true },
  { action: "scroll", label: "Scrolling", icon: "scroll", needs: "scrolling", capture: true },
  { action: "videoArea", label: "Video of area", icon: "video", cls: "app--rec", needs: "video", capture: true },
  { action: "video", label: "Window", icon: "windows", cls: "app--rec", needs: "video", capture: true },
  { action: "gif", label: "GIF", icon: "gif", cls: "app--rec", needs: "gif", capture: true },
  { action: "screenshots", label: "Screenshots", icon: "folder" },
  { action: "videos", label: "Videos", icon: "folder", needs: "video" },
  { action: "settings", label: "Settings", icon: "gear" },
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
  b.className = `app ${t.cls ?? ""}`.trim();
  const icon = document.createElement("span");
  icon.className = "app__icon";
  icon.innerHTML = ICONS[t.icon];
  b.append(icon, t.label);
  // With an update waiting, the Settings tile leads straight to it.
  b.addEventListener("click", () => run(t.action === "settings" && !updateBadge.hidden ? "updates" : t.action));
  if (t.action === "settings") icon.append(updateBadge);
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
$("quit").innerHTML = ICONS.power;
$("quit").addEventListener("click", () => run("quit"));
$("live-stop").addEventListener("click", () => {
  void invoke("stop_recording");
  void invoke("close_launcher");
});
$("live-show").addEventListener("click", () => {
  void invoke("set_bar_mode", { mode: "full" });
  void invoke("close_launcher");
});
renderSupport($("support"), true);

const showUpdate = (u: UpdateStatus): void => {
  updateBadge.hidden = u.state !== "available";
};

const refresh = async (): Promise<void> => {
  const [p, rec, update] = await Promise.all([
    invoke<SettingsPayload>("get_settings"),
    invoke<RecStatus | null>("rec_status"),
    invoke<UpdateStatus>("update_status"),
  ]);
  const live = !!rec && ["countdown", "recording", "paused", "processing"].includes(rec.state);
  $("live").hidden = !live;
  $("delay-row").hidden = live;
  for (const t of TILES) {
    const b = buttons.get(t.action)!;
    b.hidden = !!t.needs && !p.features[t.needs];
    b.disabled = live && !!t.capture;
  }
  showUpdate(update);
  buttons.get("capture")!.focus();
};

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") void invoke("close_launcher");
});
window.addEventListener("contextmenu", (e) => e.preventDefault());
void listen("launcher:open", () => void refresh());
void listen<UpdateStatus>("update:status", showUpdate);
void refresh();
