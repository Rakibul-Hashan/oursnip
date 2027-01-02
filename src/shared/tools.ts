/** Tools for use during a recording: state shared by their windows. Rust keeps it (tools.rs). */
import { invoke, listen, type HideStyle, type ToolInfo, type ToolName } from "./api";

export const INK_COLORS = ["#ff1e1e", "#ffd400", "#22c55e", "#2f8bff", "#ffffff", "#000000"] as const;
export const COLOR_NAMES: Record<string, string> = {
  "#ff1e1e": "Red",
  "#ffd400": "Yellow",
  "#22c55e": "Green",
  "#2f8bff": "Blue",
  "#ffffff": "White",
  "#000000": "Black",
};

export type ToolChange = Partial<{ open: boolean; tool: ToolName; color: string; width: number; style: HideStyle; stick: boolean }>;

export const changeTools = (change: ToolChange): void => {
  void invoke("tools_set", { change });
};

/** Calls back now and after every change, whoever made it. */
export const watchTools = (onState: (info: ToolInfo) => void): void => {
  let newer = false;
  void listen<ToolInfo>("tools:state", (info) => {
    newer = true;
    onState(info);
  });
  void invoke<ToolInfo | null>("tools_state").then((info) => {
    if (info && !newer) onState(info);
  });
};
