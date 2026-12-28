/** "What's new" for the running version, and what is planned. Edit with every release. */
import type { IconName, Tone } from "./icons";

export const WHATS_NEW: string[] = [
  "Set up a recording before it starts: area, screen, sound, microphone and timer in one bar.",
  "A big 3-2-1 in the middle of the area you record.",
  "The dashed outline stays while recording. Drag any side of it to move the area.",
  "Recent: your screenshots, GIFs and videos in one place.",
  "Simple by default. Switch to Advanced at the bottom left for every option.",
  "Double-click the tray icon to open the app.",
];

export type Plan = { icon: IconName; tone: Tone; title: string; text: string };

export const ROADMAP: Plan[] = [
  { icon: "camera", tone: "pink", title: "Webcam in your video", text: "Your face in a corner while you record the screen." },
  { icon: "windows", tone: "blue", title: "Several sources at once", text: "Two windows, a screen and a webcam in one recording." },
  { icon: "cursor", tone: "violet", title: "Zoom that follows the mouse", text: "Moves in on what you are doing, for tutorials." },
  { icon: "screen", tone: "slate", title: "OurSnip for Mac", text: "The same app on macOS." },
];
