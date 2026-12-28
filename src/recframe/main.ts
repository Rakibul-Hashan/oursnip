/** One side of the recording outline. The window label says which one. */
import "./recframe.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke, isTauri, listen, type RecStatus, type SettingsPayload } from "../shared/api";
import { attachAreaDrag } from "../shared/drag-area";

// Same order as edge_rects() in src-tauri/src/record.rs.
const SIDES = ["top", "bottom", "left", "right"] as const;

const root = document.documentElement;
const label = isTauri() ? getCurrentWindow().label : `recedge-${new URLSearchParams(location.search).get("side") ?? 0}`;
root.dataset.side = SIDES[Number(label.split("-")[1])] ?? "top";

const loadStyle = (): void => {
  void invoke<SettingsPayload>("get_settings").then(({ settings }) => {
    root.classList.toggle("is-dashed", settings.recDashed);
    root.classList.toggle("is-pulsing", settings.recPulse);
  });
};

let state: RecStatus["state"] | "" = "";
const follow = (s: RecStatus | null): void => {
  if (!s) return;
  // Settings may have changed since the last recording.
  if (s.state === "countdown" && state !== "countdown") loadStyle();
  state = s.state;
  root.dataset.state = s.state;
};

loadStyle();
attachAreaDrag(document.body);
window.addEventListener("contextmenu", (e) => e.preventDefault());
void listen<RecStatus>("rec:status", follow);
invoke<RecStatus | null>("rec_status").then(follow).catch(() => undefined);
