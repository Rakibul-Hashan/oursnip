/** The webcam picture itself. It lies on the recorded area and is recorded with it. */
import "./webcam.css";
import { invoke, type WebcamInfo } from "../shared/api";
import { changeWebcam, watchWebcam } from "../shared/webcam";

const cam = document.getElementById("cam")!;
const video = document.getElementById("video") as HTMLVideoElement;
const message = document.getElementById("message")!;

// ------------------------------------------------------------------ camera --

let stream: MediaStream | null = null;
/** What should run: a camera name ("" = default), or null for off. */
let wanted: string | null = null;
/** Only the newest start counts. */
let turn = 0;

const report = (devices: string[], problem: string): void => {
  message.textContent = problem;
  void invoke("webcam_report", { devices, problem });
};

const explain = (e: unknown): string => {
  switch (e instanceof DOMException ? e.name : "") {
    case "NotAllowedError":
      return "Windows blocks the camera. Allow it in Settings, Privacy, Camera (also for desktop apps).";
    case "NotFoundError":
    case "OverconstrainedError":
      return "No camera found";
    case "NotReadableError":
    case "AbortError":
      return "Another app is using the camera";
    default:
      return "The camera did not start";
  }
};

const cameras = async (): Promise<MediaDeviceInfo[]> =>
  (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === "videoinput");

const open = (deviceId?: string): Promise<MediaStream> =>
  navigator.mediaDevices.getUserMedia({
    audio: false,
    video: {
      width: { ideal: 1280 },
      height: { ideal: 720 },
      frameRate: { ideal: 30 },
      ...(deviceId ? { deviceId: { exact: deviceId } } : {}),
    },
  });

const release = (s: MediaStream | null): void => s?.getTracks().forEach((t) => t.stop());

const stop = (): void => {
  turn++;
  release(stream);
  stream = null;
  video.srcObject = null;
  message.textContent = "";
};

const start = async (name: string): Promise<void> => {
  stop();
  const mine = turn;
  message.textContent = "Starting the camera…";
  let next: MediaStream | null = null;
  try {
    // Names are only known after the camera was allowed once.
    const find = async (): Promise<string | undefined> => (await cameras()).find((d) => d.label === name)?.deviceId;
    const id = name ? await find() : undefined;
    next = await open(id);
    if (name && !id) {
      const late = await find();
      if (late && next.getVideoTracks()[0]?.getSettings().deviceId !== late) {
        release(next);
        next = await open(late);
      }
    }
    const list = (await cameras()).map((d) => d.label).filter(Boolean);
    if (mine !== turn) return release(next);
    stream = next;
    video.srcObject = next;
    // Unplugged, or taken away by Windows.
    next.getVideoTracks()[0]?.addEventListener("ended", () => {
      if (mine !== turn) return;
      video.srcObject = null;
      report([], "The camera was disconnected");
    });
    report(list, "");
  } catch (e) {
    release(next);
    if (mine !== turn) return;
    console.warn("camera", e);
    report([], explain(e));
  }
};

navigator.mediaDevices?.addEventListener("devicechange", () => {
  if (wanted !== null && !stream?.active) void start(wanted);
});

// --------------------------------------------- pictures for the recording --
// A recording of windows does not contain this window, so it gets the pictures.

const sheet = document.createElement("canvas");
const pen = sheet.getContext("2d", { willReadFrequently: true })!;
let sender = 0;
let sending = false;

/** Same shapes as in webcam.css. */
const outline = (shape: string, x: number, y: number, w: number, h: number): Path2D => {
  const path = new Path2D();
  const m = Math.min(sheet.width, sheet.height);
  if (shape === "hexagon") {
    for (const [px, py] of [[0.5, 0], [1, 0.25], [1, 0.75], [0.5, 1], [0, 0.75], [0, 0.25]] as const) path.lineTo(x + px * w, y + py * h);
    path.closePath();
  } else if (shape === "blob") {
    const corner = (rx: number, ry: number): DOMPointInit => ({ x: rx * w, y: ry * h });
    path.roundRect(x, y, w, h, [corner(0.44, 0.42), corner(0.56, 0.48), corner(0.58, 0.52), corner(0.42, 0.58)]);
  } else {
    path.roundRect(x, y, w, h, shape === "circle" ? m / 2 : shape === "square" ? m * 0.18 : m * 0.09);
  }
  return path;
};

const sendPicture = async (): Promise<void> => {
  const [vw, vh] = [video.videoWidth, video.videoHeight];
  if (sending || !vw || video.readyState < 2) return;
  const k = window.devicePixelRatio * Math.min(1, 640 / (Math.max(window.innerWidth, window.innerHeight) * window.devicePixelRatio));
  const [w, h] = [Math.max(2, Math.round(window.innerWidth * k)), Math.max(2, Math.round(window.innerHeight * k))];
  if (sheet.width !== w || sheet.height !== h) [sheet.width, sheet.height] = [w, h];
  pen.clearRect(0, 0, w, h);
  const shape = cam.dataset.shape ?? "circle";
  let edge = 0;
  if (cam.classList.contains("has-border")) {
    edge = Math.min(6 * k, Math.max(2 * k, Math.min(w, h) * 0.016));
    pen.fillStyle = "#fff";
    pen.fill(outline(shape, 0, 0, w, h));
  }
  pen.save();
  pen.clip(outline(shape, edge, edge, w - 2 * edge, h - 2 * edge));
  if (cam.classList.contains("is-mirrored")) pen.setTransform(-1, 0, 0, 1, w, 0);
  const fill = Math.max(w / vw, h / vh); // like object-fit: cover
  pen.drawImage(video, (w - vw * fill) / 2, (h - vh * fill) / 2, vw * fill, vh * fill);
  pen.restore();
  const { data } = pen.getImageData(0, 0, w, h);
  const body = new Uint8Array(8 + data.length);
  const view = new DataView(body.buffer);
  view.setUint32(0, w, true);
  view.setUint32(4, h, true);
  body.set(data, 8);
  sending = true;
  try {
    await invoke("webcam_frame", body);
  } catch (e) {
    console.warn("webcam picture", e);
  } finally {
    sending = false;
  }
};

watchWebcam(({ cam: c, live, send: wantPictures }: WebcamInfo) => {
  if (wantPictures && !sender) sender = window.setInterval(() => void sendPicture(), 40);
  else if (!wantPictures && sender) {
    window.clearInterval(sender);
    sender = 0;
  }
  cam.dataset.shape = c.shape;
  cam.classList.toggle("is-mirrored", c.mirror);
  cam.classList.toggle("has-border", c.border);
  const next = live ? c.device : null;
  if (next === wanted) return;
  wanted = next;
  if (next === null) stop();
  else void start(next);
});

// ---------------------------------------------------------- move and resize --
// Rust follows the real cursor, so it works on any screen scaling.

let dragging: "move" | "size" | null = null;
let queued = 0;
const send = (phase: "start" | "move" | "end"): void => {
  void invoke("webcam_drag", { what: dragging, phase });
};

const attach = (handle: HTMLElement, what: "move" | "size"): void => {
  handle.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    handle.setPointerCapture(e.pointerId);
    dragging = what;
    cam.classList.toggle("is-dragging", what === "move");
    send("start");
  });
  handle.addEventListener("pointermove", () => {
    if (!dragging || queued) return;
    queued = requestAnimationFrame(() => {
      queued = 0;
      if (dragging) send("move");
    });
  });
  const end = (): void => {
    if (!dragging) return;
    cancelAnimationFrame(queued);
    queued = 0;
    send("end");
    dragging = null;
    cam.classList.remove("is-dragging");
  };
  handle.addEventListener("pointerup", end);
  handle.addEventListener("pointercancel", end);
};

attach(cam, "move");
for (const corner of document.querySelectorAll<HTMLElement>("[data-corner]")) attach(corner, "size");

// The wheel resizes too. Touchpads send many small steps, so collect them.
let wheel = 0;
window.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    wheel += e.deltaY;
    if (Math.abs(wheel) < 60) return;
    changeWebcam({ grow: wheel < 0 ? 1.08 : 1 / 1.08 });
    wheel = 0;
  },
  { passive: false },
);

const hover = (inside: boolean): void => {
  void invoke("webcam_hover", { inside });
};
document.documentElement.addEventListener("pointerenter", () => hover(true));
document.documentElement.addEventListener("pointerleave", () => hover(false));
window.addEventListener("contextmenu", (e) => e.preventDefault());
