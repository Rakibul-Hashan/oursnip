/**
 * Decides the language of each line with the whole page in view. No threads and
 * no DOM in here, so tests can use it too.
 */
import { script, type Line } from "./engine";
import type { Gray } from "./layout";
import type { LangId } from "./packs";

export type ReadLine = (picture: Gray, order: readonly LangId[], home: LangId | null) => Promise<Line | null>;

/** Sure enough to say what the page is written in. */
const CLEAR = 72;
/** Below this, a line in another script than the page is read again. */
const SHAKY = 80;

const homeOf = (lines: readonly (Line | null | undefined)[]): LangId | null => {
  const votes = new Map<LangId, number>();
  for (const l of lines) {
    if (!l) continue;
    votes.set(l.lang, (votes.get(l.lang) ?? 0) + l.text.length * Math.max(0, l.conf - 45));
  }
  return [...votes].sort((a, b) => b[1] - a[1])[0]?.[0] ?? null;
};

/**
 * `readers`: threads that can read at the same time. `order`: languages, the
 * most likely first. Returns the lines and the order for next time.
 */
export const readPage = async (
  pictures: readonly Gray[],
  indexes: readonly number[],
  readers: readonly ReadLine[],
  order: readonly LangId[],
  stopped: () => boolean = () => false,
): Promise<{ lines: (Line | null)[]; order: LangId[] }> => {
  const lines: (Line | null)[] = [];
  let likely = [...order];
  const work = async (todo: number[], count: number, read: (r: ReadLine, i: number) => Promise<void>): Promise<void> => {
    await Promise.all(
      readers.slice(0, Math.max(1, count)).map(async (r) => {
        for (let i = todo.shift(); i !== undefined && !stopped(); i = todo.shift()) await read(r, i);
      }),
    );
  };
  const first = async (r: ReadLine, i: number): Promise<void> => {
    const line = await r(pictures[i]!, likely, homeOf(lines));
    lines[i] = line;
    if (line && line.conf > CLEAR) likely = [line.lang, ...likely.filter((l) => l !== line.lang)];
  };

  // The longest line says most about the language; then all threads join in.
  const byLength = [...indexes].sort((a, b) => pictures[b]!.width / pictures[b]!.height - pictures[a]!.width / pictures[a]!.height);
  await work(byLength.slice(0, 1), 1, first);
  await work(byLength.slice(1), Math.ceil((indexes.length - 1) / 3), first);

  // Now the page is known: doubtful guests get one more chance to be at home.
  const home = homeOf(lines);
  if (home) {
    const guests = indexes.filter((i) => !lines[i] || (script(lines[i].lang) !== script(home) && lines[i].conf < SHAKY));
    const family = likely.filter((l) => script(l) === script(home));
    await work([...guests], Math.ceil(guests.length / 2), async (r, i) => {
      const again = await r(pictures[i]!, family, home);
      const now = lines[i];
      if (again && (!now || again.conf + 18 > now.conf)) lines[i] = again;
    });
    likely = [home, ...likely.filter((l) => l !== home)];
  }
  return { lines, order: likely };
};
