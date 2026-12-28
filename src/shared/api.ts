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
  hotkeyScroll: string;
  hotkeyVideo: string;
  hotkeyVideoWindow: string;
  hotkeyGif: string;
  hotkeyPanel: string;
  hotkeyFolder: string;
  hotkeyPause: string;
  hotkeyStop: string;
  hotkeyToolbar: string;
  hotkeyDiscard: string;
  format: "png" | "jpg";
  jpegQuality: number;
  saveDir: string;
  askSaveLocation: boolean;
  copyAfterSave: boolean;
  imgbbApiKey: string;
  autostart: boolean;
  autoUpdate: boolean;
  defaultColor: string;
  defaultLineWidth: number;
  enableGif: boolean;
  enableScrolling: boolean;
  gifFps: number;
  gifMaxSeconds: number;
  gifShowCursor: boolean;
  scrollStep: number;
  scrollDelayMs: number;
  scrollMaxShots: number;
  enableVideo: boolean;
  videoResolution: "source" | "2160" | "1440" | "1080" | "720" | "480";
  videoFps: number;
  videoQuality: "tiny" | "small" | "balanced" | "high" | "original";
  videoCodec: "h264" | "hevc";
  videoSystemAudio: boolean;
  videoMic: boolean;
  videoShowCursor: boolean;
  videoDir: string;
  videoMaxMinutes: number;
  recCountdown: number;
  recBar: "full" | "dot" | "hidden";
  confirmDiscard: boolean;
  /** Changed with `set_theme` only; `save_settings` ignores it. */
  theme: "dark" | "light";
};

/** Optional modules compiled into this build (Cargo features). */
export type Features = { gif: boolean; scrolling: boolean; video: boolean; autoUpdate: boolean };

export type MonitorInfo = { index: number; name: string; width: number; height: number; primary: boolean };
export type WindowInfo = { id: number; title: string; app: string };
export type VideoSources = { monitors: MonitorInfo[]; windows: WindowInfo[] };

export type UpdateStatus = {
  state: "idle" | "checking" | "none" | "available" | "downloading" | "error" | "unavailable";
  current: string;
  version: string | null;
  notes: string | null;
  progress: number | null;
  message: string | null;
};

/** `intent`: action to run right after the first selection (chosen in the launcher). */
export type OverlayConfig = { settings: Settings; features: Features; intent: "gif" | "video" | "scroll" | null };

export type Region = { x: number; y: number; w: number; h: number };

export type RecStatus = {
  state: "countdown" | "recording" | "paused" | "processing" | "done" | "error";
  kind: "gif" | "scroll" | "video" | "shot" | "";
  label: string;
  path: string | null;
  maxSeconds: number;
};

export type SettingsPayload = {
  settings: Settings;
  features: Features;
  resolvedSaveDir: string;
  resolvedVideoDir: string;
  settingsFile: string;
  hotkeyErrors: string[];
  version: string;
};

export const isTauri = (): boolean => "__TAURI_INTERNALS__" in window;

export const DEFAULT_SETTINGS: Settings = {
  hotkeyCapture: "PrintScreen",
  hotkeyInstantSave: "Shift+PrintScreen",
  hotkeyScroll: "Ctrl+Alt+S",
  hotkeyVideo: "Ctrl+Alt+V",
  hotkeyVideoWindow: "Ctrl+Alt+W",
  hotkeyGif: "Ctrl+Alt+G",
  hotkeyPanel: "Ctrl+Alt+O",
  hotkeyFolder: "Ctrl+Alt+F",
  hotkeyPause: "Ctrl+Alt+P",
  hotkeyStop: "Ctrl+Alt+X",
  hotkeyToolbar: "Ctrl+Alt+H",
  hotkeyDiscard: "Ctrl+Alt+D",
  format: "png",
  jpegQuality: 92,
  saveDir: "",
  askSaveLocation: true,
  copyAfterSave: false,
  imgbbApiKey: "",
  autostart: false,
  autoUpdate: true,
  defaultColor: "#ff1e1e",
  defaultLineWidth: 3,
  enableGif: true,
  enableScrolling: true,
  gifFps: 12,
  gifMaxSeconds: 30,
  gifShowCursor: true,
  scrollStep: 2,
  scrollDelayMs: 400,
  scrollMaxShots: 60,
  enableVideo: true,
  videoResolution: "1080",
  videoFps: 30,
  videoQuality: "balanced",
  videoCodec: "h264",
  videoSystemAudio: true,
  videoMic: false,
  videoShowCursor: true,
  videoDir: "",
  videoMaxMinutes: 0,
  recCountdown: 3,
  recBar: "full",
  confirmDiscard: true,
  theme: "dark",
};

const MOCK_FEATURES: Features = { gif: true, scrolling: true, video: true, autoUpdate: true };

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
      return { settings: mockState.settings, features: MOCK_FEATURES, intent: null } satisfies OverlayConfig;
    case "get_settings":
      return {
        settings: mockState.settings,
        features: MOCK_FEATURES,
        resolvedSaveDir: "C:\\Users\\you\\Pictures\\Screenshots",
        resolvedVideoDir: "C:\\Users\\you\\Videos\\OurSnip",
        settingsFile: "C:\\Users\\you\\AppData\\Roaming\\app.oursnip.desktop\\settings.json",
        hotkeyErrors: [],
        version: "0.7.0",
      } satisfies SettingsPayload;
    case "save_settings":
      mockState.settings = (args as { settings: Settings }).settings;
      return mockInvoke("get_settings");
    case "save_image":
      return "C:\\Users\\you\\Pictures\\Screenshots\\Screenshot_mock.png";
    case "video_sources":
      return {
        monitors: [
          { index: 0, name: "\\\\.\\DISPLAY1", width: 1920, height: 1080, primary: true },
          { index: 1, name: "\\\\.\\DISPLAY2", width: 2560, height: 1440, primary: false },
        ],
        windows: [
          { id: 1, title: "Q4 sales report – Google Chrome", app: "chrome" },
          { id: 2, title: "oursnip – Visual Studio Code", app: "Code" },
          { id: 3, title: "Downloads", app: "explorer" },
          { id: 4, title: "Spotify Premium", app: "Spotify" },
        ],
      } satisfies VideoSources;
    case "pick_folder":
      return "D:\\Screens";
    case "update_status":
    case "check_update":
      return {
        state: "available",
        current: "0.7.0",
        version: "0.7.1",
        notes: "Faster scrolling capture\nBug fixes",
        progress: null,
        message: null,
      } satisfies UpdateStatus;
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
  } else {
    mockListeners.set(event, handler as (p: unknown) => void);
  }
};

/** Browser preview only: lets the mock push events (e.g. recording status). */
const mockListeners = new Map<string, (payload: unknown) => void>();
export const mockEmit = (event: string, payload: unknown): void => mockListeners.get(event)?.(payload);
