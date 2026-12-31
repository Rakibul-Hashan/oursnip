/** Languages for "Copy text": on or off, and whether they are downloaded. */
import type { Settings } from "../shared/api";
import { ensurePacks, installedPacks, LANGS, packSize, partsOf, removePack, type LangId } from "../ocr/packs";

const mb = (n: number): string => `${(n / 1_048_576).toFixed(1)} MB`;

export class LangForm {
  private readonly rows = new Map<LangId, { input: HTMLInputElement; info: HTMLElement; action: HTMLButtonElement }>();
  private installed = new Set<string>();
  private readonly loading = new Set<LangId>();

  constructor(box: HTMLElement, private readonly onChange: () => void) {
    for (const { id, name, own } of LANGS) {
      const row = document.createElement("div");
      row.className = "row lang";
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "checkbox";
      const text = document.createElement("span");
      const title = document.createElement("span");
      title.textContent = `${name} `;
      const sample = document.createElement("span");
      sample.className = "muted";
      sample.textContent = own;
      const info = document.createElement("small");
      text.append(title, sample, info);
      label.append(input, text);
      const action = document.createElement("button");
      action.type = "button";
      action.className = "btn btn--ghost";
      action.addEventListener("click", () => void this.toggle(id));
      input.addEventListener("change", () => {
        // At least one has to stay on.
        if (!this.read().length) input.checked = true;
        this.onChange();
      });
      row.append(label, action);
      box.append(row);
      this.rows.set(id, { input, info, action });
    }
    // Downloading may have happened in the capture window meanwhile.
    window.addEventListener("focus", () => void this.refresh());
    void this.refresh();
  }

  fill(s: Settings): void {
    for (const [id, { input }] of this.rows) input.checked = s.ocrLangs.includes(id);
  }

  read(): LangId[] {
    return [...this.rows].filter(([, r]) => r.input.checked).map(([id]) => id);
  }

  private async refresh(): Promise<void> {
    this.installed = await installedPacks().catch(() => new Set<never>());
    for (const [id, { info, action }] of this.rows) {
      if (this.loading.has(id)) continue;
      const here = partsOf(id).every((p) => this.installed.has(p)) && this.installed.has("engine");
      info.textContent = here ? `Ready, works offline (${mb(packSize(id))})` : `${mb(packSize(id))}, downloaded when first used`;
      action.textContent = here ? "Remove" : "Download now";
      action.disabled = false;
    }
  }

  private async toggle(id: LangId): Promise<void> {
    const { info, action } = this.rows.get(id)!;
    action.disabled = true;
    let problem = "";
    if (action.textContent === "Remove") {
      await Promise.all(partsOf(id).map(removePack)).catch((e) => (problem = String(e)));
    } else {
      this.loading.add(id);
      await ensurePacks(partsOf(id), (done, total) => (info.textContent = `Downloading… ${Math.round((done / total) * 100)}%`)).catch(
        (e: unknown) => (problem = e instanceof Error ? e.message : String(e)),
      );
      this.loading.delete(id);
    }
    await this.refresh();
    if (problem) info.textContent = problem;
  }
}
