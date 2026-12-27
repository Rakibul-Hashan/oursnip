/** Alert window shown while recording (the toolbar is too small for a dialog). */
import "../shared/theme.css";
import { invoke, listen } from "../shared/api";
import { renderAlert, type AlertOptions } from "../shared/ui";
import "./alert.css";

const ALERTS: Record<string, AlertOptions> = {
  discard: {
    title: "Discard this recording?",
    text: "Nothing will be saved. You can’t undo this action.",
    confirm: "Discard",
    cancel: "Keep recording",
    suppress: true,
  },
  quit: {
    title: "Quit while recording?",
    text: "The recording in progress will be lost. Stop it first to save it.",
    confirm: "Quit",
    cancel: "Cancel",
  },
};

const box = document.getElementById("alert")!;
const answer = (confirmed: boolean, suppress: boolean): void => {
  void invoke("alert_answer", { confirmed, suppress });
};

const show = (kind: string): void => {
  const options = ALERTS[kind];
  if (options) renderAlert(box, options, answer);
};

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") answer(false, false);
});
window.addEventListener("contextmenu", (e) => e.preventDefault());
void listen<string>("alert:show", show);
void invoke<string | null>("alert_kind").then((kind) => show(kind || "discard"));
