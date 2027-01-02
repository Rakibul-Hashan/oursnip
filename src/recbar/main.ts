import "../shared/theme";
import "./recbar.css";
import type { InvokeArgs } from "@tauri-apps/api/core";
import { invoke, isTauri, listen, mockEmit, type RecStatus } from "../shared/api";
import { DEFAULT_SETTINGS, type Settings, type SettingsPayload } from "../shared/api";
import { withKey } from "../shared/hotkeys";
import { ICONS, type IconName } from "../shared/icons";
import { changeTools, watchTools } from "../shared/tools";
import { changeWebcam, watchWebcam } from "../shared/webcam";

const bar = document.getElementById("bar")!;
const label = document.getElementById("label")!;
const timer = document.getElementById("timer")!;
const actions = document.getElementById("actions")!;
const dot = document.getElementById("expand")!;
const dotTime = document.getElementById("dot-time")!;

type Mode = "full" | "dot" | "hidden";

// Elapsed time only counts while actually recording (not while paused).
let activeMs = 0;
let resumedAt = 0;
let tick = 0;
let autoHide = 0;

const pad = (n: number): string => String(n).padStart(2, "0");
const fmt = (s: number): string => {
  const h = Math.floor(s / 3600);
  const m = Math.floor(s / 60) % 60;
  return h ? `${h}:${pad(m)}:${pad(s % 60)}` : `${pad(m)}:${pad(s % 60)}`;
};

/** Fits the small circle: "07:42", from one hour on "1h 07". */
const fmtShort = (s: number): string =>
  s < 3600 ? fmt(s) : `${Math.floor(s / 3600)}h ${pad(Math.floor(s / 60) % 60)}`;

const tile = (icon: IconName, title: string, onClick: () => void, cls = ""): HTMLButtonElement => {
  const b = document.createElement("button");
  b.type = "button";
  b.className = `dock__tile ${cls}`.trim();
  b.innerHTML = ICONS[icon];
  b.title = title;
  b.setAttribute("aria-label", title);
  b.addEventListener("click", onClick);
  return b;
};

/** For the keys in tooltips; refreshed whenever a recording starts. */
let keys: Settings = DEFAULT_SETTINGS;
const loadKeys = (): void => {
  void invoke<SettingsPayload>("get_settings").then((p) => (keys = p.settings));
};
loadKeys();

/** Hidden when there is nothing it could lie on. */
const webcam = tile("webcam", "Webcam", () => changeWebcam({ on: webcam.getAttribute("aria-pressed") !== "true" }));
watchWebcam(({ cam, staged }) => {
  webcam.hidden = !staged;
  webcam.classList.toggle("is-active", cam.on);
  webcam.setAttribute("aria-pressed", String(cam.on));
  webcam.title = cam.on ? "Turn the webcam off" : "Show my webcam";
});

/** Hide, draw and write; opens a second bar. */
const tools = tile("tools", "Tools: hide a part, draw, write", () => changeTools({ open: tools.getAttribute("aria-pressed") !== "true" }));
watchTools(({ open, running }) => {
  tools.hidden = !running;
  tools.classList.toggle("is-active", open);
  tools.setAttribute("aria-pressed", String(open));
});

const separator = (): HTMLElement => {
  const s = document.createElement("span");
  s.className = "dock__sep";
  return s;
};

const fail = (e: unknown): void => {
  label.textContent = String(e);
};

const run = (cmd: string, args?: InvokeArgs): void => {
  invoke(cmd, args).catch(fail);
};

const setMode = (mode: Mode): void => run("set_bar_mode", { mode });

/** Finished bars close at once; the fade is instant feedback on slow machines. */
const closeNow = (): void => {
  if (bar.classList.contains("is-closing")) return;
  bar.classList.add("is-closing");
  window.clearTimeout(autoHide);
  run("close_recbar");
};

const stopTimer = (): void => {
  window.clearInterval(tick);
  tick = 0;
};

/** Called when a new recording starts (from countdown/done/error/idle). */
const resetTimer = (): void => {
  stopTimer();
  activeMs = 0;
  resumedAt = 0;
};

const elapsedSec = (): number => Math.floor((activeMs + (resumedAt ? Date.now() - resumedAt : 0)) / 1000);

const showTime = (s: RecStatus): void => {
  timer.textContent = fmt(elapsedSec());
  dotTime.textContent = fmtShort(elapsedSec());
  if (!s.maxSeconds) return;
  const max = document.createElement("small");
  max.textContent = ` / ${fmt(s.maxSeconds)}`;
  timer.append(max);
};

/** Tiles for a running GIF/video, laid out like a dock with one divider. */
const liveTiles = (paused: boolean): void => {
  actions.replaceChildren(
    paused
      ? tile("play", withKey("Resume", keys.hotkeyPause), () => run("toggle_pause"), "is-active")
      : tile("pause", withKey("Pause", keys.hotkeyPause), () => run("toggle_pause")),
    tile("stop", withKey("Stop and save", keys.hotkeyStop), () => run("stop_recording"), "tile--rec"),
    separator(),
    tools,
    webcam,
    tile(
      "hide",
      withKey("Hide completely. Recording goes on; use the hotkeys or the tray icon", keys.hotkeyToolbar),
      () => setMode("hidden"),
    ),
    tile("trash", withKey("Discard the recording", keys.hotkeyDiscard), () => run("cancel_recording")),
    tile("collapse", "Collapse to a small circle you can put anywhere", () => setMode("dot"), "tile--collapse"),
  );
};

const render = (s: RecStatus): void => {
  const prev = bar.dataset.state;
  bar.classList.remove("is-closing");
  if (s.state === "recording" && prev !== "recording" && prev !== "paused") resetTimer();
  bar.dataset.state = s.state;
  window.clearTimeout(autoHide);
  label.title = "";

  switch (s.state) {
    case "countdown":
      resetTimer();
      loadKeys();
      timer.textContent = s.label;
      label.textContent = s.kind === "shot" ? "Screenshot in…" : "Recording starts in…";
      actions.replaceChildren(tile("close", "Cancel", () => run("cancel_recording")));
      break;
    case "recording":
      if (s.kind === "gif" || s.kind === "video") {
        // Video of a window: the label carries the window title.
        label.textContent = s.kind === "gif" ? "Recording GIF" : s.label || "Recording video";
        label.title = s.label;
        if (!tick) {
          if (!resumedAt) resumedAt = Date.now();
          showTime(s);
          tick = window.setInterval(() => showTime(s), 250);
        }
        liveTiles(false);
      } else {
        stopTimer();
        timer.textContent = "";
        label.textContent = s.label ? `Scrolling: ${s.label}` : "Scrolling. Keep the mouse still.";
        actions.replaceChildren(
          tile("stop", "Finish now and save", () => run("stop_recording"), "tile--rec"),
          tile("trash", "Discard", () => run("cancel_recording")),
        );
      }
      break;
    case "paused":
      if (resumedAt) activeMs += Date.now() - resumedAt;
      resumedAt = 0;
      stopTimer();
      showTime(s);
      label.textContent = "Paused";
      liveTiles(true);
      break;
    case "processing":
      stopTimer();
      dotTime.textContent = "";
      timer.textContent = "";
      label.textContent = s.label || "Saving…";
      actions.replaceChildren();
      break;
    case "done": {
      stopTimer();
      timer.textContent = "";
      // Rust sends "<file name> · <details>"; the name is on hover, details stay visible.
      const details = s.label.split(" · ").slice(1).join(", ");
      const what = s.kind === "gif" ? "GIF" : s.kind === "video" ? "Video" : "Image";
      label.textContent = details ? `${what} saved. ${details}` : `${what} saved`;
      label.title = s.path ?? s.label;
      actions.replaceChildren(
        tile("open", "Open", () => run("open_result"), "is-primary"),
        tile("folder", "Show in folder", () => run("reveal_result")),
        tile("close", "Close", closeNow),
      );
      // Do not leave an always-on-top bar around forever.
      autoHide = window.setTimeout(closeNow, 20_000);
      break;
    }
    case "error":
      stopTimer();
      timer.textContent = "";
      label.textContent = s.label;
      label.title = s.label;
      actions.replaceChildren(tile("close", "Close", closeNow));
      break;
  }
};

// ------------------------------------------------------------ small circle --
// Rust follows the real cursor (physical pixels), so the circle can cross
// screens with different scaling and lie on the taskbar.
const DRAG_START_PX = 4;
const moveBar = (phase: "start" | "move" | "end"): void => {
  void invoke("move_bar", { phase });
};
let press: { x: number; y: number } | null = null;
let dragged = false;
let queued = 0;

dot.addEventListener("pointerdown", (e) => {
  if (e.button !== 0) return;
  dot.setPointerCapture(e.pointerId);
  press = { x: e.screenX, y: e.screenY };
  dragged = false;
  moveBar("start");
});
dot.addEventListener("pointermove", (e) => {
  if (!press) return;
  dragged ||= Math.hypot(e.screenX - press.x, e.screenY - press.y) >= DRAG_START_PX;
  if (!dragged) return;
  dot.classList.add("is-dragging");
  queued ||= requestAnimationFrame(() => {
    queued = 0;
    moveBar("move");
  });
});
const drop = (): void => {
  if (!press) return;
  press = null;
  cancelAnimationFrame(queued);
  queued = 0;
  dot.classList.remove("is-dragging");
  if (dragged) moveBar("end");
};
dot.addEventListener("pointerup", drop);
dot.addEventListener("pointercancel", () => {
  drop();
  dragged = false;
});
// The click that ends a drag must not open the toolbar.
dot.addEventListener("click", () => {
  if (!dragged) setMode("full");
  dragged = false;
});
window.addEventListener("contextmenu", (e) => e.preventDefault());

void listen<Mode>("rec:mode", (mode) => {
  bar.dataset.mode = mode;
});

bar.addEventListener("pointerenter", () => window.clearTimeout(autoHide));
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape") return;
  if (bar.dataset.state === "done" || bar.dataset.state === "error") closeNow();
  else if (bar.dataset.state !== "processing") run("cancel_recording");
});

void listen<RecStatus>("rec:status", render);
invoke<RecStatus | null>("rec_status")
  .then((s) => s && render(s))
  .catch(() => undefined);

// Browser preview: recbar.html?demo=gif|video|countdown|dot|dotpaused|dotsaving|paused|scroll|processing|done|error
if (!isTauri()) {
  const demo = new URLSearchParams(location.search).get("demo") ?? "gif";
  const base: RecStatus = { state: "recording", kind: "gif", label: "", path: null, maxSeconds: 30 };
  const demos: Record<string, RecStatus> = {
    gif: base,
    video: { ...base, kind: "video", label: "oursnip – Visual Studio Code", maxSeconds: 0 },
    videodone: {
      ...base,
      kind: "video",
      state: "done",
      label: "Video_2026-12-27_10-30-00.mp4 · 1920×1080 · 42.6 MB",
      path: "C:\\demo.mp4",
    },
    countdown: { ...base, kind: "video", state: "countdown", label: "3", maxSeconds: 3 },
    dot: { ...base, kind: "video", maxSeconds: 0 },
    dotpaused: { ...base, state: "paused" },
    dotsaving: { ...base, state: "processing" },
    paused: { ...base, state: "paused" },
    scroll: { ...base, kind: "scroll", label: "7 shots · 4210 px" },
    processing: { ...base, state: "processing", label: "Saving GIF…" },
    done: { ...base, state: "done", label: "Recording_2026-12-09_10-30-00.gif · 1.4 MB", path: "C:\\demo.gif" },
    error: { ...base, state: "error", label: "Screen capture failed: access denied" },
  };
  mockEmit("rec:mode", demo.startsWith("dot") ? "dot" : "full");
  mockEmit("rec:status", demos[demo] ?? base);
}
