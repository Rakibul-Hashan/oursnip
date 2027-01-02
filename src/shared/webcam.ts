/** Webcam picture in recordings: state shared by all pages. Rust keeps it (webcam.rs). */
import { invoke, listen, type WebcamInfo, type WebcamShape } from "./api";

const shape = (body: string): string => `<svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor" aria-hidden="true">${body}</svg>`;

export const SHAPES: ReadonlyArray<{ id: WebcamShape; label: string; icon: string }> = [
  { id: "circle", label: "Circle", icon: shape('<circle cx="12" cy="12" r="9.5"/>') },
  { id: "square", label: "Square", icon: shape('<rect x="3" y="3" width="18" height="18" rx="4.5"/>') },
  { id: "rect", label: "Rectangle", icon: shape('<rect x="1.5" y="5.5" width="21" height="13" rx="3"/>') },
  { id: "portrait", label: "Portrait", icon: shape('<rect x="5" y="2" width="14" height="20" rx="3.5"/>') },
  { id: "hexagon", label: "Hexagon", icon: shape('<path d="M12 1.8l8.8 5.1v10.2L12 22.2l-8.8-5.1V6.9z"/>') },
  {
    id: "blob",
    label: "Soft shape",
    icon: shape('<path d="M8.500 3.200C13.500.6 20.500 4 21.800 9.500c1.100 5-2.600 7.500-5.300 10.200-3 3-8.600 2.800-11.800-.6C1.900 16 1.600 12.700 3 9.200 4.200 6.200 5.800 4.600 8.500 3.200z"/>'),
  },
];

export type WebcamChange = Partial<{
  on: boolean;
  device: string;
  shape: WebcamShape;
  /** Factor for the size. */
  grow: number;
  mirror: boolean;
  border: boolean;
}>;

export const changeWebcam = (change: WebcamChange): void => {
  void invoke("webcam_set", { change });
};

/** Calls back now and after every change, whoever made it. */
export const watchWebcam = (onState: (info: WebcamInfo) => void): void => {
  let newer = false;
  void listen<WebcamInfo>("webcam:state", (info) => {
    newer = true;
    onState(info);
  });
  void invoke<WebcamInfo | null>("webcam_state").then((info) => {
    if (info && !newer) onState(info);
  });
};
