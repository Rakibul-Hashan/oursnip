/**
 * Thin wrapper over Tauri IPC. When the page runs in a normal browser
 * (`npm run dev` without Tauri) every call is served by a mock, so the
 * editor UI can be developed and tested without the desktop shell.
 */
import { invoke as tauriInvoke, type InvokeArgs } from "@tauri-apps/api/core";
import { listen as tauriListen } from "@tauri-apps/api/event";

export type Settings = {
  hotkeyCapture: string;
  hotkeyInstantSave: string;
  format: "png" | "jpg";
  jpegQuality: number;
  saveDir: string;
  askSaveLocation: boolean;
  copyAfterSave: boolean;
  imgbbApiKey: string;
  autostart: boolean;
  defaultColor: string;
  defaultLineWidth: number;
};

export type SettingsPayload = {
  settings: Settings;
  resolvedSaveDir: string;
  hotkeyErrors: string[];
  version: string;
};

export const isTauri = (): boolean => "__TAURI_INTERNALS__" in window;

export const DEFAULT_SETTINGS: Settings = {
  hotkeyCapture: "PrintScreen",
  hotkeyInstantSave: "Shift+PrintScreen",
  format: "png",
  jpegQuality: 92,
  saveDir: "",
  askSaveLocation: true,
  copyAfterSave: false,
  imgbbApiKey: "",
  autostart: false,
  defaultColor: "#ff1e1e",
  defaultLineWidth: 3,
};

// ---------------------------------------------------------------- mock ----
const mockState = { settings: { ...DEFAULT_SETTINGS } };

/** A fake "desktop" so the editor has something to draw on in a browser. */
const mockScreenshot = (): ArrayBuffer => {
  const w = Math.round(window.innerWidth * devicePixelRatio);
  const h = Math.round(window.innerHeight * devicePixelRatio);
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const g = c.getContext("2d")!;
  const grad = g.createLinearGradient(0, 0, w, h);
  grad.addColorStop(0, "#3b82f6");
  grad.addColorStop(1, "#9333ea");
  g.fillStyle = grad;
  g.fillRect(0, 0, w, h);
  g.fillStyle = "#ffffff";
  g.fillRect(w * 0.1, h * 0.12, w * 0.5, h * 0.55);
  g.fillStyle = "#111";
  g.font = `${28 * devicePixelRatio}px sans-serif`;
  g.fillText("Mock desktop — browser preview", w * 0.13, h * 0.2);
  for (let i = 0; i < 8; i++) {
    g.fillStyle = i % 2 ? "#e5e7eb" : "#d1d5db";
    g.fillRect(w * 0.13, h * (0.26 + i * 0.045), w * (0.3 + (i % 3) * 0.05), h * 0.025);
  }
  const rgba = g.getImageData(0, 0, w, h).data;
  const buf = new ArrayBuffer(8 + rgba.length);
  const view = new DataView(buf);
  view.setUint32(0, w, true);
  view.setUint32(4, h, true);
  new Uint8Array(buf, 8).set(rgba);
  return buf;
};

const mockInvoke = async (cmd: string, args?: unknown): Promise<unknown> => {
  console.info(`[mock invoke] ${cmd}`, args instanceof Uint8Array ? `${args.byteLength} bytes` : args);
  switch (cmd) {
    case "get_capture":
      return mockScreenshot();
    case "overlay_config":
      return mockState.settings;
    case "get_settings":
      return {
        settings: mockState.settings,
        resolvedSaveDir: "C:\\Users\\you\\Pictures\\Screenshots",
        hotkeyErrors: [],
        version: "0.1.0-dev",
      } satisfies SettingsPayload;
    case "save_settings":
      mockState.settings = (args as { settings: Settings }).settings;
      return mockInvoke("get_settings");
    case "save_image":
      return "C:\\Users\\you\\Pictures\\Screenshots\\Screenshot_mock.png";
    case "pick_folder":
      return "D:\\Screens";
    default:
      return null;
  }
};

// ------------------------------------------------------------- exports ----
export const invoke = <T>(cmd: string, args?: InvokeArgs): Promise<T> =>
  isTauri() ? tauriInvoke<T>(cmd, args) : (mockInvoke(cmd, args) as Promise<T>);

export const listen = async <T>(event: string, handler: (payload: T) => void): Promise<void> => {
  if (isTauri()) {
    await tauriListen<T>(event, (e) => handler(e.payload));
  }
};
