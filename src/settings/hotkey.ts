/** Converts a keyboard event into a global-hotkey accelerator such as "Ctrl+Shift+A". */
const KEY_NAMES: Record<string, string> = {
  PrintScreen: "PrintScreen",
  Space: "Space",
  Enter: "Enter",
  Tab: "Tab",
  Insert: "Insert",
  Delete: "Delete",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
};

const keyFromCode = (code: string): string | null => {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  return KEY_NAMES[code] ?? null;
};

export const accelerator = (e: KeyboardEvent): string | null => {
  const key = keyFromCode(e.code);
  if (!key) return null;
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  // A bare letter/digit would hijack normal typing everywhere.
  const needsModifier = /^[A-Z0-9]$/.test(key) || key.length === 1;
  if (needsModifier && mods.length === 0) return null;
  return [...mods, key].join("+");
};

/** Turn an <input> into a "press a shortcut" recorder. */
export const attachRecorder = (input: HTMLInputElement, onChange: (value: string) => void): void => {
  let previous = "";
  const finish = (value: string): void => {
    input.value = value;
    input.classList.remove("is-recording");
    onChange(value);
    input.blur();
  };
  input.addEventListener("focus", () => {
    previous = input.value;
    input.value = "Press keys…";
    input.classList.add("is-recording");
  });
  input.addEventListener("blur", () => {
    if (input.classList.contains("is-recording")) {
      input.value = previous;
      input.classList.remove("is-recording");
    }
  });
  const handle = (e: KeyboardEvent): void => {
    e.preventDefault();
    if (e.key === "Escape") return finish(previous);
    const acc = accelerator(e);
    if (acc) finish(acc);
  };
  input.addEventListener("keydown", handle);
  // Windows often delivers PrintScreen only as keyup.
  input.addEventListener("keyup", (e) => {
    if (e.code === "PrintScreen" && input.classList.contains("is-recording")) handle(e);
  });
};
