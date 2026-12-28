/** Recent screenshots, GIFs and videos: previews, open, copy, show in folder, delete. */
import { invoke, listen, type RecentItem } from "../shared/api";
import { ICONS, type IconName, type Tone } from "../shared/icons";
import { showAlert } from "../shared/ui";

type Kind = RecentItem["kind"];
type FileAction = "open" | "reveal" | "copy" | "delete";
type Report = (text: string, kind?: "ok" | "error") => void;

const KINDS: Record<Kind, { label: string; icon: IconName; tone: Tone }> = {
  image: { label: "Screenshot", icon: "images", tone: "blue" },
  gif: { label: "GIF", icon: "gif", tone: "orange" },
  video: { label: "Video", icon: "video", tone: "red" },
};
const FILTERS: Array<{ value: Kind | "all"; label: string }> = [
  { value: "all", label: "All" },
  { value: "image", label: "Screenshots" },
  { value: "video", label: "Videos" },
  { value: "gif", label: "GIFs" },
];
/** On the Home page. */
const STRIP = 8;

const relative = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
const when = (ms: number): string => {
  const minutes = Math.round((ms - Date.now()) / 60_000);
  if (minutes > -1) return "just now";
  if (minutes > -60) return relative.format(minutes, "minute");
  if (minutes > -60 * 24) return relative.format(Math.round(minutes / 60), "hour");
  if (minutes > -60 * 24 * 7) return relative.format(Math.round(minutes / 60 / 24), "day");
  return new Date(ms).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
};
const size = (bytes: number): string =>
  bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : bytes >= 1e6 ? `${(bytes / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1e3))} KB`;

/** Object URLs by path and date; previews are loaded once and only when seen. */
const previews = new Map<string, Promise<string>>();
const previewKey = (f: RecentItem): string => `${f.path}|${f.modified}`;
const preview = (f: RecentItem): Promise<string> => {
  const key = previewKey(f);
  let url = previews.get(key);
  if (!url) {
    url = invoke<ArrayBuffer>("recent_thumb", { path: f.path }).then((b) =>
      URL.createObjectURL(new Blob([b], { type: "image/jpeg" })),
    );
    previews.set(key, url);
  }
  return url;
};
/** Free previews of files that are gone. */
const prune = (files: RecentItem[]): void => {
  const keep = new Set(files.map(previewKey));
  for (const [key, url] of previews) {
    if (keep.has(key)) continue;
    previews.delete(key);
    url.then(URL.revokeObjectURL).catch(() => undefined);
  }
};

export const mountFiles = (grid: HTMLElement, strip: HTMLElement, filterBox: HTMLElement, report: Report): (() => void) => {
  let files: RecentItem[] = [];
  let filter: Kind | "all" = "all";

  const run = async (f: RecentItem, action: FileAction): Promise<void> => {
    if (action === "delete") {
      const { confirmed } = await showAlert({
        title: "Delete this file?",
        text: `${f.name} goes to the Recycle Bin.`,
        confirm: "Delete",
        cancel: "Cancel",
      });
      if (!confirmed) return;
    }
    try {
      await invoke("recent_action", { path: f.path, action });
      if (action === "copy") report("Copied. Paste it into a chat, mail or folder.", "ok");
      if (action === "delete") report("Moved to the Recycle Bin", "ok");
    } catch (e) {
      report(String(e), "error");
      void refresh();
    }
  };

  const seen = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) {
      if (!isIntersecting) continue;
      seen.unobserve(target);
      target.dispatchEvent(new Event("seen"));
    }
  });

  const card = (f: RecentItem): HTMLElement => {
    const kind = KINDS[f.kind];
    const box = document.createElement("article");
    box.className = "file";
    const open = document.createElement("button");
    open.type = "button";
    open.className = "file__open";
    open.title = `Open ${f.name}`;
    const picture = document.createElement("span");
    picture.className = "file__picture";
    picture.innerHTML = ICONS[kind.icon];
    const badge = document.createElement("span");
    badge.className = "file__kind chip";
    badge.dataset.tone = kind.tone;
    badge.innerHTML = ICONS[kind.icon];
    const title = document.createElement("span");
    title.className = "file__title";
    title.textContent = kind.label;
    const meta = document.createElement("small");
    meta.className = "muted";
    meta.textContent = `${when(f.modified)}, ${size(f.size)}`;
    open.append(picture, badge, title, meta);
    open.addEventListener("click", () => void run(f, "open"));

    const actions = document.createElement("span");
    actions.className = "file__actions";
    const button = (icon: IconName, label: string, action: FileAction): HTMLButtonElement => {
      const b = document.createElement("button");
      b.type = "button";
      b.innerHTML = ICONS[icon];
      b.title = label;
      b.setAttribute("aria-label", `${label}: ${f.name}`);
      b.addEventListener("click", () => void run(f, action));
      return b;
    };
    actions.append(button("copy", "Copy", "copy"), button("folder", "Show in folder", "reveal"), button("trash", "Delete", "delete"));
    box.append(open, actions);

    box.addEventListener("seen", () => {
      preview(f)
        .then((url) => {
          const img = new Image();
          img.src = url;
          img.alt = "";
          picture.replaceChildren(img);
        })
        .catch(() => undefined); // keeps the icon
    });
    seen.observe(box);
    return box;
  };

  const empty = (text: string): HTMLElement => {
    const p = document.createElement("p");
    p.className = "files__empty muted";
    p.textContent = text;
    return p;
  };

  const render = (): void => {
    seen.disconnect();
    const shown = files.filter((f) => filter === "all" || f.kind === filter);
    grid.replaceChildren(
      ...(shown.length ? shown.map(card) : [empty("Nothing here yet. What you capture shows up on this page.")]),
    );
    strip.replaceChildren(
      ...(files.length ? files.slice(0, STRIP).map(card) : [empty("What you capture shows up here.")]),
    );
  };

  const refresh = async (): Promise<void> => {
    files = await invoke<RecentItem[]>("recent_files");
    prune(files);
    render();
  };

  filterBox.append(
    ...FILTERS.map(({ value, label }) => {
      const option = document.createElement("label");
      const input = document.createElement("input");
      input.type = "radio";
      input.name = "files-filter";
      input.checked = value === filter;
      input.addEventListener("change", () => {
        filter = value;
        render();
      });
      const text = document.createElement("span");
      text.textContent = label;
      option.append(input, text);
      return option;
    }),
  );
  const update = (): void => void refresh().catch((e) => report(String(e), "error"));
  void listen("recent:changed", update);
  update();
  return update;
};
