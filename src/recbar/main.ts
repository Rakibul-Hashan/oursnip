import "../shared/theme.css";
import "./recbar.css";
import { invoke, isTauri, listen, mockEmit, type RecStatus } from "../shared/api";

const bar = document.getElementById("bar")!;
const label = document.getElementById("label")!;
const timer = document.getElementById("timer")!;
const actions = document.getElementById("actions")!;

let startedAt = 0;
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

const stopTimer = (): void => {
  window.clearInterval(tick);
  tick = 0;
};

const render = (s: RecStatus): void => {
  bar.dataset.state = s.state;
  window.clearTimeout(autoHide);
  const close = button("✕", () => run(s.state === "recording" ? "cancel_recording" : "close_recbar"), "btn--icon");
  close.title = s.state === "recording" ? "Cancel (discard)" : "Close";

  switch (s.state) {
    case "recording": {
      if (s.kind === "gif") {
        label.textContent = "Recording GIF";
        if (!tick) {
          startedAt = Date.now();
          const update = (): void => {
            const sec = Math.floor((Date.now() - startedAt) / 1000);
            timer.textContent = s.maxSeconds ? `${fmt(sec)} / ${fmt(s.maxSeconds)}` : fmt(sec);
          };
          update();
          tick = window.setInterval(update, 250);
        }
        actions.replaceChildren(button("■ Stop", () => run("stop_recording"), "btn--primary"), close);
      } else {
        stopTimer();
        timer.textContent = "";
        label.textContent = s.label ? `Scrolling… ${s.label}` : "Scrolling… keep the mouse still";
        actions.replaceChildren(button("Done", () => run("stop_recording"), "btn--primary"), close);
      }
      break;
    }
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
        label.textContent = `${s.kind === "gif" ? "GIF" : "Image"} saved${details}`;
        label.title = s.path ?? s.label;
      }
      actions.replaceChildren(
        button("Open", () => run("open_result")),
        button("Folder", () => run("reveal_result")),
        close,
      );
      // Do not leave an always-on-top bar around forever.
      autoHide = window.setTimeout(() => run("close_recbar"), 20_000);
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
  if (e.key === "Escape") run(bar.dataset.state === "recording" ? "cancel_recording" : "close_recbar");
});

void listen<RecStatus>("rec:status", render);
invoke<RecStatus | null>("rec_status")
  .then((s) => s && render(s))
  .catch(() => undefined);

// Browser preview: recbar.html?demo=gif|scroll|processing|done|error
if (!isTauri()) {
  const demo = new URLSearchParams(location.search).get("demo") ?? "gif";
  const base: RecStatus = { state: "recording", kind: "gif", label: "", path: null, maxSeconds: 30 };
  const demos: Record<string, RecStatus> = {
    gif: base,
    scroll: { ...base, kind: "scroll", label: "7 shots · 4210 px" },
    processing: { ...base, state: "processing", label: "Saving GIF…" },
    done: { ...base, state: "done", label: "Recording_2026-12-09_10-30-00.gif · 1.4 MB", path: "C:\\demo.gif" },
    error: { ...base, state: "error", label: "Screen capture failed: access denied" },
  };
  mockEmit("rec:status", demos[demo] ?? base);
}
