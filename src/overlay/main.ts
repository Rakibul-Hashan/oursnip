import "../shared/theme";
import "../shared/ui.css"; // before overlay.css, which clears the background
import "./overlay.css";
import { DEFAULT_SETTINGS, invoke, isTauri, listen, type OverlayConfig, type Settings } from "../shared/api";
import { loadMark } from "../shared/mark";
import { Actions } from "./actions";
import { Editor } from "./editor";

let settings: Settings = DEFAULT_SETTINGS;

/** Resolve after the browser has presented a frame (so a cleared canvas is on screen). */
const nextFrame = (): Promise<void> =>
  new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));

const close = (): void => {
  editor.reset();
  // Let the transparent (cleared) frame reach the screen before hiding, so the
  // next capture never briefly shows the previous screenshot.
  void nextFrame().then(() => invoke("close_overlay"));
  // Browser preview has no tray/hotkey, so simply start a fresh capture.
  if (!isTauri()) window.setTimeout(() => void openCapture(), 400);
};

const editor = new Editor(document.getElementById("app")!, (action) => void actions.run(action));
const actions = new Actions(editor, () => settings, close);

/** Logo and text for screenshots, if switched on. */
const showMark = async (): Promise<void> => {
  const wanted = settings.mark;
  const stamp = wanted.shots ? await loadMark("stamp").catch(() => null) : null;
  if (settings.mark === wanted) editor.setMark(stamp && { stamp, settings: wanted });
};

/**
 * Show the (still transparent) window right away — it looks exactly like the
 * desktop behind it — then pull the frame from Rust and paint it, so the screen
 * simply darkens instead of blinking.
 */
const openCapture = async (): Promise<void> => {
  try {
    const ready = invoke("overlay_ready");
    const [frame, cfg] = await Promise.all([
      invoke<ArrayBuffer>("get_capture"),
      invoke<OverlayConfig>("overlay_config"),
    ]);
    settings = cfg.settings;
    await ready;
    editor.open(frame, cfg);
    void showMark();
  } catch (e) {
    console.error("Could not open capture", e);
    close();
  }
};

void listen("capture:new", () => void openCapture());
void listen("capture:cancel", close);
window.addEventListener("contextmenu", (e) => e.preventDefault());

if (isTauri()) {
  // A hotkey pressed before this page finished loading leaves a pending frame.
  invoke<ArrayBuffer>("get_capture")
    .then(async (frame) => {
      const cfg = await invoke<OverlayConfig>("overlay_config");
      settings = cfg.settings;
      editor.open(frame, cfg);
      void showMark();
      await invoke("overlay_ready");
    })
    .catch(() => {
      /* nothing pending — normal startup */
    });
} else {
  // Browser preview (`npm run dev`): open straight away with a mock desktop.
  void openCapture();
}
