/** One list for "which microphone, if any", used wherever a recording can be set up. */
import { invoke, type Settings } from "./api";

type MicChoice = Pick<Settings, "videoMic" | "videoMicDevice">;

const DEVICE = "device:";

const valueOf = (s: MicChoice): string => (!s.videoMic ? "off" : s.videoMicDevice ? DEVICE + s.videoMicDevice : "default");

export const readMic = (select: HTMLSelectElement): MicChoice => ({
  videoMic: select.value !== "off",
  videoMicDevice: select.value.startsWith(DEVICE) ? select.value.slice(DEVICE.length) : "",
});

/** Shows the saved choice at once and adds the connected microphones when known. */
export const fillMic = (select: HTMLSelectElement, s: MicChoice): void => {
  const show = (names: string[]): void => {
    const current = select.options.length ? select.value : valueOf(s);
    // An unplugged microphone stays selectable instead of being forgotten.
    const all = s.videoMicDevice && !names.includes(s.videoMicDevice) ? [...names, s.videoMicDevice] : names;
    select.replaceChildren(
      new Option("Off", "off"),
      new Option("Default microphone", "default"),
      ...all.map((n) => new Option(n, DEVICE + n)),
    );
    select.value = current;
  };
  select.replaceChildren();
  show([]);
  invoke<string[]>("microphones").then(show).catch((e) => console.error(e));
};
