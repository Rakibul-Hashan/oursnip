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
  hotkeyText: string;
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
  /** Empty = the default microphone. */
  videoMicDevice: string;
  videoShowCursor: boolean;
  videoDir: string;
  videoMaxMinutes: number;
  recCountdown: number;
  recBar: "full" | "dot" | "hidden";
  confirmDiscard: boolean;
  recSetup: boolean;
  recBigCountdown: boolean;
  recDashed: boolean;
  recPulse: boolean;
  recGrip: boolean;
  fxMouse: boolean;
  fxClickSound: boolean;
  fxKeys: "off" | "shortcuts" | "all";
  fxZoom: "off" | "clicks" | "always";
  /** Percent. */
  fxZoomLevel: number;
  /** Languages to look for: "la", "bn", "hi", "ur", "ar". */
  ocrLangs: string[];
  ocrAutoCopy: boolean;
  openAfterUpdate: boolean;
  // `save_settings` ignores the rest: they have their own commands.
  webcam: Webcam;
  tools: ToolPrefs;
  mark: MarkSettings;
  advanced: boolean;
  lastVersion: string;
  theme: "dark" | "light";
};

export type WebcamShape = "circle" | "square" | "rect" | "portrait" | "hexagon" | "blob";

export type Webcam = {
  on: boolean;
  /** Name; empty = the default camera. */
  device: string;
  shape: WebcamShape;
  size: number;
  mirror: boolean;
  border: boolean;
  /** Place in the recorded area, 0-1. */
  x: number;
  y: number;
};

export type WebcamInfo = {
  cam: Webcam;
  /** There is an area to show it on. */
  staged: boolean;
  /** It is shown now. */
  live: boolean;
  /** Its pictures are wanted: the recording cannot see the window. */
  send: boolean;
  devices: string[];
  /** Why there is no picture. */
  problem: string;
};

/** Logo and text on screenshots, GIFs and videos. */
export type MarkSettings = {
  shots: boolean;
  gifs: boolean;
  videos: boolean;
  text: string;
  color: string;
  /** Top / bottom, then left / centre / right. */
  corner: "tl" | "tc" | "tr" | "bl" | "bc" | "br";
  /** Percent of the picture's width. */
  size: number;
  /** Percent. */
  opacity: number;
};

export type HideStyle = "pixelate" | "blur" | "solid";
export type ToolName = "none" | "hide" | "pen" | "marker" | "arrow" | "rect" | "text";

export type ToolPrefs = {
  color: string;
  width: number;
  style: HideStyle;
  /** New hidden parts move with the window under them. */
  stick: boolean;
};

/** Physical pixels from the corner of the recorded area. */
export type HiddenPart = { id: number; x: number; y: number; w: number; h: number; onWindow: boolean };

export type ToolInfo = {
  /** Number of the recording. */
  session: number;
  running: boolean;
  open: boolean;
  tool: ToolName;
  canDraw: boolean;
  prefs: ToolPrefs;
  parts: HiddenPart[];
  /** Drawings on the screen. */
  ink: number;
};

export type SystemReport = {
  name: string;
  details: string;
  checks: Array<{ title: string; state: "ok" | "limited" | "missing"; text: string }>;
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

/** `intent` (chosen in the launcher): what to do with the first selection; "full" selects the whole screen. */
export type OverlayConfig = { settings: Settings; features: Features; intent: "gif" | "video" | "scroll" | "text" | "full" | null };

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
  /** First start after an update. */
  justUpdated: boolean;
};

export type RecentItem = { path: string; name: string; kind: "image" | "gif" | "video"; size: number; modified: number };

export const isTauri = (): boolean => "__TAURI_INTERNALS__" in window;

export const DEFAULT_SETTINGS: Settings = {
  hotkeyCapture: "PrintScreen",
  hotkeyInstantSave: "Shift+PrintScreen",
  hotkeyScroll: "Ctrl+Alt+S",
  hotkeyText: "Ctrl+Alt+T",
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
  autostart: true,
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
  videoMicDevice: "",
  videoShowCursor: true,
  videoDir: "",
  videoMaxMinutes: 0,
  recCountdown: 3,
  recBar: "full",
  confirmDiscard: true,
  recSetup: true,
  recBigCountdown: true,
  recDashed: true,
  recPulse: true,
  recGrip: true,
  fxMouse: false,
  fxClickSound: false,
  fxKeys: "off",
  fxZoom: "off",
  fxZoomLevel: 175,
  ocrLangs: ["la", "bn", "hi", "ur", "ar"],
  ocrAutoCopy: true,
  openAfterUpdate: true,
  webcam: { on: false, device: "", shape: "circle", size: 200, mirror: true, border: true, x: 0.97, y: 0.95 },
  tools: { color: "#ff1e1e", width: 4, style: "pixelate", stick: true },
  mark: { shots: false, gifs: false, videos: false, text: "", color: "#ffffff", corner: "br", size: 16, opacity: 85 },
  advanced: false,
  lastVersion: "",
  theme: "dark",
};

const MOCK_FEATURES: Features = { gif: true, scrolling: true, video: true, autoUpdate: true };

// ---------------------------------------------------------------- mock ----
const mockState = { settings: { ...DEFAULT_SETTINGS } };

/** Browser preview: index.html?intent=video&advanced */
const mockIntent = (): OverlayConfig["intent"] =>
  new URLSearchParams(location.search).get("intent") as OverlayConfig["intent"];
if (new URLSearchParams(globalThis.location?.search).has("advanced")) mockState.settings.advanced = true;

const mockRecent = (): RecentItem[] => {
  const kinds = ["video", "image", "gif", "image", "image", "video", "gif", "image"] as const;
  const names = { video: "Video", image: "Screenshot", gif: "Recording" };
  const ext = { video: "mp4", image: "png", gif: "gif" };
  return kinds.map((kind, i) => {
    const name = `${names[kind]}_2026-12-2${8 - (i >> 2)}_1${i}-24-0${i}.${ext[kind]}`;
    return { path: `C:\\demo\\${name}`, name, kind, size: 400_000 * (i + 1) ** 2, modified: Date.now() - i ** 3 * 1_500_000 };
  });
};

const mockThumb = async (path: string): Promise<ArrayBuffer> => {
  const c = document.createElement("canvas");
  c.width = 320;
  c.height = 180;
  const g = c.getContext("2d")!;
  const hue = (path.length * 37 + path.charCodeAt(path.length - 9) * 53) % 360;
  g.fillStyle = `hsl(${hue} 45% 82%)`;
  g.fillRect(0, 0, 320, 180);
  g.fillStyle = "#fff";
  g.fillRect(34, 26, 200, 128);
  g.fillStyle = `hsl(${hue} 50% 45%)`;
  for (let i = 0; i < 5; i++) g.fillRect(48, 42 + i * 20, 90 + ((i * 47) % 80), 9);
  const blob = await new Promise<Blob | null>((r) => c.toBlob(r, "image/jpeg"));
  return blob!.arrayBuffer();
};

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

/** Browser preview: index.html?shot=/some.png shows that picture as the desktop. */
const mockPicture = async (url: string): Promise<ArrayBuffer> => {
  const img = new Image();
  img.src = url;
  await img.decode();
  const c = document.createElement("canvas");
  c.width = Math.round(window.innerWidth * devicePixelRatio);
  c.height = Math.round(window.innerHeight * devicePixelRatio);
  const g = c.getContext("2d")!;
  g.fillStyle = "#3a4150";
  g.fillRect(0, 0, c.width, c.height);
  g.drawImage(img, 0, 0);
  const { data } = g.getImageData(0, 0, c.width, c.height);
  const buf = new ArrayBuffer(8 + data.length);
  new Uint32Array(buf, 0, 2).set([c.width, c.height]);
  new Uint8Array(buf, 8).set(data);
  return buf;
};

const mockCam = (): WebcamInfo => {
  const cam = mockState.settings.webcam;
  return { cam, staged: true, live: cam.on, send: new URLSearchParams(location.search).has("send"), devices: ["HD Webcam (04f2:b6be)", "OBS Virtual Camera"], problem: "" };
};
if (new URLSearchParams(globalThis.location?.search).has("webcam")) mockState.settings.webcam.on = true;

const mockTools: ToolInfo = {
  session: 1,
  running: true,
  open: true,
  tool: (new URLSearchParams(globalThis.location?.search).get("tool") ?? "none") as ToolName,
  canDraw: !new URLSearchParams(globalThis.location?.search).has("window"),
  prefs: mockState.settings.tools,
  parts: [],
  ink: 0,
};
const mockPictures = new Map<string, ArrayBuffer>();

const mockInvoke = async (cmd: string, args?: unknown, which = ""): Promise<unknown> => {
  console.info(`[mock invoke] ${cmd}`, args instanceof Uint8Array ? `${args.byteLength} bytes` : args);
  switch (cmd) {
    case "get_capture": {
      const shot = new URLSearchParams(location.search).get("shot");
      return shot ? mockPicture(shot) : mockScreenshot();
    }
    case "overlay_config":
      return { settings: mockState.settings, features: MOCK_FEATURES, intent: mockIntent() } satisfies OverlayConfig;
    case "get_settings":
      return {
        settings: mockState.settings,
        features: MOCK_FEATURES,
        resolvedSaveDir: "C:\\Users\\you\\Pictures\\Screenshots",
        resolvedVideoDir: "C:\\Users\\you\\Videos\\OurSnip",
        settingsFile: "C:\\Users\\you\\AppData\\Roaming\\app.oursnip.desktop\\settings.json",
        hotkeyErrors: [],
        version: "0.12.0",
        justUpdated: new URLSearchParams(location.search).has("updated"),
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
    case "recent_files":
      return mockRecent();
    case "recent_thumb":
      return mockThumb((args as { path: string }).path);
    case "tools_state":
      return structuredClone(mockTools);
    case "tools_set": {
      const { tool, open, ...prefs } = (args as { change: Partial<ToolPrefs> & { tool?: ToolName; open?: boolean } }).change;
      Object.assign(mockTools, { tool: tool ?? mockTools.tool, open: open ?? mockTools.open, prefs: { ...mockTools.prefs, ...prefs } });
      mockEmit("tools:state", structuredClone(mockTools));
      return null;
    }
    case "tools_part": {
      const { id, x, y, w, h } = args as HiddenPart;
      const part = { id: id || Date.now(), x, y, w, h, onWindow: mockTools.prefs.stick };
      mockTools.parts = [...mockTools.parts.filter((p) => p.id !== id), ...(w > 0 ? [part] : [])];
      mockEmit("tools:state", structuredClone(mockTools));
      return part.id;
    }
    case "tools_ink":
      mockTools.ink = (args as { count: number }).count;
      mockEmit("tools:state", structuredClone(mockTools));
      return null;
    case "mark_picture":
      return mockPictures.get((args as { which: string }).which) ?? null;
    case "save_mark_picture":
      mockPictures.set(which, (args as Uint8Array).slice().buffer);
      return null;
    case "system_report":
      return {
        name: "Windows 10 Pro N 22H2",
        details: "build 19045, WebView2 143.0.3650.80",
        checks: [
          { title: "Screenshots, GIFs and text from the screen", state: "ok", text: "Work on this computer." },
          { title: "Video recording", state: "missing", text: "Video needs Microsoft’s free Media Feature Pack, which this edition of Windows leaves out. Install it in Settings, Apps, Optional features, then restart. GIF recording works without it." },
          { title: "Yellow border while recording", state: "limited", text: "Windows 10 draws it on the screen, not in the video. It cannot be switched off." },
        ],
      } satisfies SystemReport;
    case "webcam_state":
      return mockCam();
    case "webcam_set": {
      const { grow = 1, ...change } = (args as { change: Partial<Webcam> & { grow?: number } }).change;
      const { webcam } = mockState.settings;
      mockState.settings.webcam = { ...webcam, ...change, size: webcam.size * grow };
      mockEmit("webcam:state", mockCam());
      return mockCam();
    }
    case "microphones":
      return ["Microphone Array (Realtek Audio)", "Headset (Redmi Buds 4)"];
    case "pick_folder":
      return "D:\\Screens";
    case "update_status":
    case "check_update":
      return {
        state: "available",
        current: "0.12.0",
        version: "0.12.0",
        notes: "Faster scrolling capture\nBug fixes",
        progress: null,
        message: null,
      } satisfies UpdateStatus;
    default:
      return null;
  }
};

// ------------------------------------------------------------- exports ----
/** `headers` go along with a binary body, which has no room for names. */
export const invoke = <T>(cmd: string, args?: InvokeArgs, headers?: Record<string, string>): Promise<T> =>
  isTauri() ? tauriInvoke<T>(cmd, args, headers && { headers }) : (mockInvoke(cmd, args, headers?.which) as Promise<T>);

export const listen = async <T>(event: string, handler: (payload: T) => void): Promise<void> => {
  if (isTauri()) {
    await tauriListen<T>(event, (e) => handler(e.payload));
  } else {
    mockListeners.set(event, [...(mockListeners.get(event) ?? []), handler as (p: unknown) => void]);
  }
};

/** Browser preview only: lets the mock push events (e.g. recording status). */
const mockListeners = new Map<string, Array<(payload: unknown) => void>>();
export const mockEmit = (event: string, payload: unknown): void => mockListeners.get(event)?.forEach((handler) => handler(payload));
