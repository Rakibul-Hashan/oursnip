/** The big 3-2-1 in the middle of the area. */
import "./countdown.css";
import { invoke, isTauri, listen, type RecStatus } from "../shared/api";

const box = document.getElementById("number")!;

const show = (s: RecStatus | null): void => {
  const text = s?.state === "countdown" ? s.label : "";
  if (box.textContent === text) return;
  box.textContent = text;
  // Restart the "pop" for every number.
  box.style.animation = "none";
  void box.offsetWidth;
  box.style.animation = "";
};

void listen<RecStatus>("rec:status", show);
if (isTauri()) invoke<RecStatus | null>("rec_status").then(show).catch(() => undefined);
else show({ state: "countdown", kind: "video", label: "3", path: null, maxSeconds: 3 });
