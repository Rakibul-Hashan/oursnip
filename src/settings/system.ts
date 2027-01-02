/** "This computer": what works on this edition and version of Windows. */
import { invoke, type SystemReport } from "../shared/api";
import { ICONS, type IconName } from "../shared/icons";

const LOOKS: Record<SystemReport["checks"][number]["state"], { icon: IconName; word: string }> = {
  ok: { icon: "check", word: "Works" },
  limited: { icon: "warning", word: "Limited" },
  missing: { icon: "missing", word: "Not available" },
};

export const mountSystem = (box: HTMLElement, name: HTMLElement, copy: HTMLButtonElement): void => {
  void invoke<SystemReport | null>("system_report").then((r) => {
    if (!r) return;
    name.textContent = `${r.name}, ${r.details}`;
    box.append(
      ...r.checks.map(({ title, state, text }) => {
        const row = document.createElement("div");
        row.className = "check";
        row.dataset.state = state;
        const icon = document.createElement("span");
        icon.className = "check__icon";
        icon.setAttribute("role", "img");
        icon.setAttribute("aria-label", LOOKS[state].word);
        icon.innerHTML = ICONS[LOOKS[state].icon];
        const words = document.createElement("span");
        const about = document.createElement("small");
        about.className = "muted";
        about.textContent = text;
        words.append(title, about);
        row.append(icon, words);
        return row;
      }),
    );
    copy.addEventListener("click", () => {
      const lines = [`${r.name}, ${r.details}`, ...r.checks.map((c) => `${LOOKS[c.state].word}: ${c.title}. ${c.text}`)];
      void navigator.clipboard.writeText(lines.join("\n")).then(() => {
        copy.textContent = "Copied";
        window.setTimeout(() => (copy.textContent = "Copy details"), 2000);
      });
    });
  });
};
