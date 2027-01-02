/** Version history and plans, shown in the app. Edit with every release, together with CHANGELOG.md. */
import type { IconName, Tone } from "./icons";

export type Release = { version: string; date: string; changes: string[] };

/** Newest first; the first one is the running version. */
export const RELEASES: Release[] = [
  {
    version: "0.12.0",
    date: "2 Jan 2027",
    changes: [
      "Hide things in your recordings: drag over an account number or a name and it becomes pixels, a blur or a solid colour. Only the recording hides it; you still see it. It can move with its window.",
      "Tools during a recording: open them with the brush on the toolbar to hide, draw, point with arrows and write on the screen.",
      "Your logo and text in a corner of screenshots, GIFs and videos. Set it up once under “Logo and text”.",
      "Record several screens and windows in one video: side by side, as a grid, or one big with the others small.",
      "The webcam now also works when you record a window.",
      "Edit text again: double-click it in the editor to change it, or drag it somewhere else.",
      "Double-click the tray icon to open the app.",
      "The installer comes to the front after “Run anyway”.",
      "Fixed: OurSnip did not start on Windows N, KN and some Servers, which come without Microsoft’s media files. It now starts there, and tells you what video recording needs.",
      "See what works on your version of Windows under About and support.",
      "Windows contrast themes are supported: switches, sliders and chosen buttons are visible in them.",
    ],
  },
  {
    version: "0.11.0",
    date: "2 Jan 2027",
    changes: [
      "Webcam in your recordings: a circle, square, rectangle, portrait, hexagon or soft shape, with or without a white border.",
      "Drag the webcam to move it, and drag a corner or use the mouse wheel to resize it, before and during the recording.",
      "Turn the webcam on in the bar before a recording, on the recording toolbar, or in Settings under Video.",
      "Fixed: with screens of different scaling, the outline could lie somewhere else than the recorded area.",
      "The outline is now kept out of the recording more reliably.",
    ],
  },
  {
    version: "0.10.2",
    date: "2 Jan 2027",
    changes: [
      "Fixed: video recording did not start on Windows 10 and some versions of Windows 11.",
    ],
  },
  {
    version: "0.10.1",
    date: "31 Dec 2026",
    changes: [
      "Hotkeys work right after you turn the computer on: OurSnip now starts with Windows and waits in the tray. You can switch this off under About.",
      "If the capture screen gets stuck, it now recovers by itself, so the hotkeys keep working.",
      "Copying text is much more accurate on real Windows screens: small letters, video, compressed pictures, many Bangla fonts.",
      "Bangla, Hindi, Urdu and Arabic lines may now contain English words and numbers.",
      "Blurry text is no longer read in the wrong language. The new language files (9 MB) are downloaded once.",
      "Fixed: without internet, the first text download stayed on “Getting ready” and never showed the error.",
    ],
  },
  {
    version: "0.10.0",
    date: "31 Dec 2026",
    changes: [
      "Copy text from anything on the screen: pictures, videos, PDFs, pages that block copying. Press Ctrl+Alt+T and drag.",
      "Reads English, Bangla, Hindi, Urdu, Spanish and Arabic, also mixed on one page. It finds the language by itself.",
      "Reads math and science signs, such as ∑ ∫ √ ≤ ≠ α β π x² H₂O Ω °C.",
      "Select words right on the picture, join lines, search or translate the text.",
      "Works offline and on your computer. The languages are downloaded once (9 MB), so the installer stays small.",
    ],
  },
  {
    version: "0.9.0",
    date: "28 Dec 2026",
    changes: [
      "Highlight the mouse and show every click in videos and GIFs.",
      "Show the keys you press: shortcuts only, or everything you type.",
      "Zoom that follows the mouse, when you click or all the time.",
      "Mouse click sound in videos.",
      "Updates are noticed much sooner, so the badge appears by itself.",
      "Dropdowns in the look of the app, and a better collapse handle on the recording toolbar.",
    ],
  },
  {
    version: "0.8.0",
    date: "28 Dec 2026",
    changes: [
      "Set up a recording before it starts: area, screen, sound, microphone and timer in one bar.",
      "A big 3-2-1 in the middle of the area, and a dashed outline you can drag.",
      "Recent files, Simple and Advanced settings, a new app window.",
      "Double-click the tray icon to open the app.",
    ],
  },
  {
    version: "0.7.0",
    date: "28 Dec 2026",
    changes: ["Light and dark mode.", "Collapse the recording toolbar to a circle you can put anywhere."],
  },
  {
    version: "0.6.0",
    date: "28 Dec 2026",
    changes: ["New video encoder with much sharper text.", "Hotkeys for every action.", "Move the area while recording."],
  },
  {
    version: "0.5.0",
    date: "27 Dec 2026",
    changes: ["Original quality.", "Countdown, delayed screenshots and automatic stop.", "Hide the recording toolbar."],
  },
  {
    version: "0.4.0",
    date: "27 Dec 2026",
    changes: ["Video recording of an area, a screen or one window, with sound."],
  },
];

export type Plan = { icon: IconName; tone: Tone; title: string; text: string };

export const ROADMAP: Plan[] = [
  { icon: "screen", tone: "slate", title: "OurSnip for Mac", text: "The same app on macOS." },
];
