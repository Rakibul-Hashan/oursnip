import "../shared/theme.css";
import "./overlay.css";
import { DEFAULT_SETTINGS, invoke, isTauri, listen, type OverlayConfig, type Settings } from "../shared/api";
import { Actions } from "./actions";
import { Editor } from "./editor";

let settings: Settings = DEFAULT_SETTINGS;

const close = (): void => {
  editor.reset();
  void invoke("close_overlay");
  // Browser preview has no tray/hotkey, so simply start a fresh capture.
  if (!isTauri()) window.setTimeout(() => void openCapture(), 400);
};

const editor = new Editor(document.getElementById("app")!, (action) => void actions.run(action));
const actions = new Actions(editor, () => settings, close);

/** Pull the pending frame from Rust, paint it, then ask Rust to show the window. */
const openCapture = async (): Promise<void> => {
  try {
    const [frame, cfg] = await Promise.all([
      invoke<ArrayBuffer>("get_capture"),
      invoke<OverlayConfig>("overlay_config"),
    ]);
    settings = cfg.settings;
    editor.open(frame, cfg);
    await invoke("overlay_ready");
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
      await invoke("overlay_ready");
    })
    .catch(() => {
      /* nothing pending — normal startup */
    });
} else {
  // Browser preview (`npm run dev`): open straight away with a mock desktop.
  void openCapture();
}
