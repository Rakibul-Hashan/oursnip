/** Every global hotkey. Defaults and behaviour: src-tauri/src/{settings,hotkeys}.rs. */
import type { Settings } from "./api";
import type { IconName, Tone } from "./icons";

export type HotkeyField = Extract<keyof Settings, `hotkey${string}`>;

/** `advanced`: only listed when all options are shown. */
type Hotkey = { field: HotkeyField; label: string; icon: IconName; tone: Tone; advanced?: boolean };

export const HOTKEY_GROUPS: { title: string; note?: string; keys: Hotkey[] }[] = [
  {
    title: "Capture",
    keys: [
      { field: "hotkeyCapture", label: "Capture area", icon: "area", tone: "cyan" },
      { field: "hotkeyInstantSave", label: "Save full screen", icon: "screen", tone: "blue" },
      { field: "hotkeyText", label: "Text from screen", icon: "scanText", tone: "green" },
      { field: "hotkeyScroll", label: "Scrolling capture", icon: "scroll", tone: "violet" },
    ],
  },
  {
    title: "Start recording",
    keys: [
      { field: "hotkeyVideo", label: "Video of an area", icon: "video", tone: "red" },
      { field: "hotkeyVideoWindow", label: "Video of a screen or window", icon: "windows", tone: "pink", advanced: true },
      { field: "hotkeyGif", label: "GIF of an area", icon: "gif", tone: "orange" },
    ],
  },
  {
    title: "While recording",
    note: "These keys are free for other apps when nothing is being recorded.",
    keys: [
      { field: "hotkeyPause", label: "Pause or resume", icon: "pause", tone: "amber", advanced: true },
      { field: "hotkeyStop", label: "Stop and save", icon: "stop", tone: "red" },
      { field: "hotkeyToolbar", label: "Show or hide the toolbar", icon: "hide", tone: "slate", advanced: true },
      { field: "hotkeyDiscard", label: "Discard (asks first)", icon: "trash", tone: "slate", advanced: true },
    ],
  },
  {
    title: "App",
    keys: [
      { field: "hotkeyPanel", label: "Quick-access panel", icon: "home", tone: "cyan", advanced: true },
      { field: "hotkeyFolder", label: "Open screenshots folder", icon: "folder", tone: "amber", advanced: true },
    ],
  },
];

/** "Shift+PrintScreen" → "Shift+PrtSc". */
export const shortKey = (accel: string): string => accel.replace("PrintScreen", "PrtSc");

/** Tooltip text with the key, when there is one. */
export const withKey = (text: string, accel: string | undefined): string => (accel ? `${text} (${shortKey(accel)})` : text);
