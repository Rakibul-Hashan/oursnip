/** The "Move" pill next to a recorded area. */
import "../shared/theme";
import "./recgrip.css";
import { attachAreaDrag, attachAreaKeys } from "../shared/drag-area";
import { ICONS } from "../shared/icons";

const grip = document.getElementById("grip")!;
grip.innerHTML = ICONS.move;
grip.append("Move");
attachAreaDrag(grip);
attachAreaKeys();
window.addEventListener("contextmenu", (e) => e.preventDefault());
