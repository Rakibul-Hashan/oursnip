/** "Logo and text": what to add, where, and a picture of the result. */
import { invoke, type MarkSettings } from "../shared/api";
import { composeStamp, CORNERS, drawMark, loadMark, toPng } from "../shared/mark";

type Logo = ImageBitmap | null;
const MAX_LOGO = 1000;

const $ = <T extends HTMLElement>(id: string): T => document.getElementById(id) as T;

export class MarkForm {
  private readonly f = {
    shots: $<HTMLInputElement>("markShots"),
    gifs: $<HTMLInputElement>("markGifs"),
    videos: $<HTMLInputElement>("markVideos"),
    text: $<HTMLTextAreaElement>("markText"),
    color: $<HTMLInputElement>("markColor"),
    size: $<HTMLInputElement>("markSize"),
    opacity: $<HTMLInputElement>("markOpacity"),
  };
  private readonly file = $<HTMLInputElement>("markFile");
  private readonly remove = $<HTMLButtonElement>("markRemove");
  private readonly problem = $("markProblem");
  private readonly preview = $<HTMLCanvasElement>("markPreview");
  private corner: MarkSettings["corner"] = "br";
  private logo: Logo = null;
  /** Logo changed since it was last saved. */
  private logoChanged = false;

  constructor(private readonly onChange: () => void) {
    const corners = $("markCorner");
    for (const { id, label } of CORNERS) {
      const option = document.createElement("label");
      option.title = label;
      const input = document.createElement("input");
      input.type = "radio";
      input.name = "markCorner";
      input.value = id;
      input.setAttribute("aria-label", label);
      input.addEventListener("change", () => {
        this.corner = id;
        this.changed();
      });
      option.append(input, document.createElement("i"));
      corners.append(option);
    }
    for (const input of Object.values(this.f)) input.addEventListener("input", () => this.changed());
    $("markChoose").addEventListener("click", () => this.file.click());
    this.file.addEventListener("change", () => void this.choose());
    this.remove.addEventListener("click", () => {
      this.logo = null;
      this.logoChanged = true;
      this.changed();
    });
    void loadMark("logo")
      .catch(() => null)
      .then((logo) => {
        if (this.logoChanged) return;
        this.logo = logo;
        this.draw();
      });
  }

  fill({ mark: m }: { mark: MarkSettings }): void {
    this.f.shots.checked = m.shots;
    this.f.gifs.checked = m.gifs;
    this.f.videos.checked = m.videos;
    this.f.text.value = m.text;
    this.f.color.value = m.color;
    this.f.size.value = String(m.size);
    this.f.opacity.value = String(m.opacity);
    this.corner = m.corner;
    document.querySelectorAll<HTMLInputElement>('input[name="markCorner"]').forEach((i) => (i.checked = i.value === m.corner));
    this.draw();
  }

  read(): MarkSettings {
    return {
      shots: this.f.shots.checked,
      gifs: this.f.gifs.checked,
      videos: this.f.videos.checked,
      text: this.f.text.value.trim(),
      color: this.f.color.value,
      corner: this.corner,
      size: Number(this.f.size.value),
      opacity: Number(this.f.opacity.value),
    };
  }

  /** Stores the pictures; the settings themselves are saved with the others. */
  async save(): Promise<void> {
    const m = this.read();
    if (this.logoChanged) {
      await this.store("logo", this.logo && this.onCanvas(this.logo));
      this.logoChanged = false;
    }
    await this.store("stamp", composeStamp(this.logo, m.text, m.color));
  }

  private async store(which: "logo" | "stamp", picture: HTMLCanvasElement | null): Promise<void> {
    await invoke("save_mark_picture", picture ? await toPng(picture) : new Uint8Array(), { which });
  }

  private onCanvas(logo: ImageBitmap): HTMLCanvasElement {
    const c = document.createElement("canvas");
    [c.width, c.height] = [logo.width, logo.height];
    c.getContext("2d")!.drawImage(logo, 0, 0);
    return c;
  }

  private async choose(): Promise<void> {
    const file = this.file.files?.[0];
    this.file.value = "";
    if (!file) return;
    const url = URL.createObjectURL(file);
    try {
      // Through an <img>, so that SVG files work too.
      const img = new Image();
      img.src = url;
      await img.decode();
      const [w, h] = [img.naturalWidth || 512, img.naturalHeight || 512];
      const k = Math.min(1, MAX_LOGO / Math.max(w, h));
      const c = document.createElement("canvas");
      [c.width, c.height] = [Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k))];
      const g = c.getContext("2d")!;
      g.imageSmoothingQuality = "high";
      g.drawImage(img, 0, 0, c.width, c.height);
      this.logo = await createImageBitmap(c);
      this.logoChanged = true;
      this.changed();
    } catch {
      this.say("This picture could not be opened. Choose a PNG, JPG, WebP or SVG file.");
    } finally {
      URL.revokeObjectURL(url);
    }
  }

  private changed(): void {
    this.draw();
    this.onChange();
  }

  private say(text: string): void {
    this.problem.textContent = text;
    this.problem.hidden = !text;
  }

  private draw(): void {
    const m = this.read();
    const empty = !this.logo && !m.text;
    this.say(empty && (m.shots || m.gifs || m.videos) ? "Choose a logo or write some text first." : "");
    this.remove.hidden = !this.logo;
    const c = this.preview;
    const g = c.getContext("2d")!;
    const { width: w, height: h } = c;
    // Light and dark side by side: the stamp has to be readable on both.
    g.fillStyle = "#e9eef5";
    g.fillRect(0, 0, w, h);
    g.fillStyle = "#1c2430";
    g.fillRect(w / 2, 0, w / 2, h);
    for (let i = 0; i < 6; i++) {
      g.fillStyle = "rgba(120,140,165,.35)";
      const bar = (x: number, part: number): void => {
        g.beginPath();
        g.roundRect(x, h * 0.2 + i * h * 0.105, w * part, h * 0.045, 8);
        g.fill();
      };
      bar(w * 0.06, 0.36 - (i % 3) * 0.07);
      bar(w * 0.56, 0.38 - ((i + 1) % 3) * 0.08);
    }
    const stamp = composeStamp(this.logo, m.text, m.color);
    if (stamp) drawMark(g, { stamp, settings: m }, { x: 0, y: 0, w, h });
    c.setAttribute("aria-label", empty ? "Preview: nothing added yet" : `Preview: ${CORNERS.find((k) => k.id === m.corner)?.label}`);
  }
}
