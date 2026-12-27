import "../shared/theme.css";
import "./recbar.css";
import { invoke, isTauri, listen, mockEmit, type RecStatus } from "../shared/api";

const bar = document.getElementById("bar")!;
const label = document.getElementById("label")!;
const timer = document.getElementById("timer")!;
const actions = document.getElementById("actions")!;

// Elapsed time only counts while actually recording (not while paused).
let activeMs = 0;
let resumedAt = 0;
let tick = 0;
let autoHide = 0;

const fmt = (s: number): string => `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;

const button = (text: string, onClick: () => void, cls = ""): HTMLButtonElement => {
  const b = document.createElement("button");
  b.type = "button";
  b.className = `btn ${cls}`.trim();
  b.textContent = text;
  b.addEventListener("click", onClick);
  return b;
};

const run = (cmd: string): void => {
  invoke(cmd).catch((e) => {
    label.textContent = String(e);
  });
};

/** Instant feedback on ✕: fade the bar at once, even before the window hides. */
const closeNow = (cmd: "cancel_recording" | "close_recbar"): void => {
  if (bar.classList.contains("is-closing")) return;
  bar.classList.add("is-closing");
  window.clearTimeout(autoHide);
  run(cmd);
};

const stopTimer = (): void => {
  window.clearInterval(tick);
  tick = 0;
};

/** Called when a new recording starts (state goes back to "recording" from done/error/idle). */
const resetTimer = (): void => {
  stopTimer();
  activeMs = 0;
  resumedAt = 0;
};

const elapsedSec = (): number => Math.floor((activeMs + (resumedAt ? Date.now() - resumedAt : 0)) / 1000);

const showTime = (s: RecStatus): void => {
  const sec = elapsedSec();
  timer.textContent = s.maxSeconds ? `${fmt(sec)} / ${fmt(s.maxSeconds)}` : fmt(sec);
};

const gifButtons = (paused: boolean, close: HTMLButtonElement): void => {
  const pause = button(paused ? "▶ Resume" : "❚❚ Pause", () => {
    invoke<boolean>("toggle_pause").catch((e) => (label.textContent = String(e)));
  });
  pause.title = paused ? "Continue recording" : "Pause — nothing is recorded until you resume";
  actions.replaceChildren(pause, button("■ Stop", () => run("stop_recording"), "btn--primary"), close);
};

const render = (s: RecStatus): void => {
  const prev = bar.dataset.state;
  bar.classList.remove("is-closing");
  if (s.state === "recording" && prev !== "recording" && prev !== "paused") resetTimer();
  bar.dataset.state = s.state;
  window.clearTimeout(autoHide);
  const live = s.state === "recording" || s.state === "paused";
  const close = button("✕", () => closeNow(live ? "cancel_recording" : "close_recbar"), "btn--icon");
  close.title = live ? "Cancel (discard the recording)" : "Close";

  switch (s.state) {
    case "recording": {
      if (s.kind === "gif" || s.kind === "video") {
        // Video of a window: the label carries the window title.
        label.textContent = s.kind === "video" && s.label ? `REC · ${s.label}` : "REC";
        label.title = s.label;
        if (!tick) {
          if (!resumedAt) resumedAt = Date.now();
          showTime(s);
          tick = window.setInterval(() => showTime(s), 250);
        }
        gifButtons(false, close);
      } else {
        stopTimer();
        timer.textContent = "";
        label.textContent = s.label ? `Scrolling… ${s.label}` : "Scrolling… keep the mouse still";
        actions.replaceChildren(button("Done", () => run("stop_recording"), "btn--primary"), close);
      }
      break;
    }
    case "paused":
      if (resumedAt) activeMs += Date.now() - resumedAt;
      resumedAt = 0;
      stopTimer();
      showTime(s);
      label.textContent = "Paused";
      gifButtons(true, close);
      break;
    case "processing":
      stopTimer();
      timer.textContent = "";
      label.textContent = s.label || "Saving…";
      actions.replaceChildren();
      break;
    case "done":
      stopTimer();
      timer.textContent = "";
      {
        // Rust sends "<file name> · <details>"; the name is on hover, details stay visible.
        const cut = s.label.indexOf(" · ");
        const details = cut >= 0 ? s.label.slice(cut) : "";
        const what = s.kind === "gif" ? "GIF" : s.kind === "video" ? "Video" : "Image";
        label.textContent = `${what} saved${details}`;
        label.title = s.path ?? s.label;
      }
      actions.replaceChildren(
        button("Open", () => run("open_result")),
        button("Folder", () => run("reveal_result")),
        close,
      );
      // Do not leave an always-on-top bar around forever.
      autoHide = window.setTimeout(() => closeNow("close_recbar"), 20_000);
      break;
    case "error":
      stopTimer();
      timer.textContent = "";
      label.textContent = `⚠ ${s.label}`;
      label.title = s.label;
      actions.replaceChildren(close);
      break;
  }
};

bar.addEventListener("pointerenter", () => window.clearTimeout(autoHide));
document.addEventListener("keydown", (e) => {
  const live = bar.dataset.state === "recording" || bar.dataset.state === "paused";
  if (e.key === "Escape") closeNow(live ? "cancel_recording" : "close_recbar");
});

void listen<RecStatus>("rec:status", render);
invoke<RecStatus | null>("rec_status")
  .then((s) => s && render(s))
  .catch(() => undefined);

// Browser preview: recbar.html?demo=gif|paused|scroll|processing|done|error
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
    paused: { ...base, state: "paused" },
    scroll: { ...base, kind: "scroll", label: "7 shots · 4210 px" },
    processing: { ...base, state: "processing", label: "Saving GIF…" },
    done: { ...base, state: "done", label: "Recording_2026-12-09_10-30-00.gif · 1.4 MB", path: "C:\\demo.gif" },
    error: { ...base, state: "error", label: "Screen capture failed: access denied" },
  };
  mockEmit("rec:status", demos[demo] ?? base);
}
