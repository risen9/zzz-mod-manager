import type { KeyBind } from "./api";

/** "no_ctrl no_shift alt VK_9" -> "Alt + 9" (3DMigoto key names). */
export function prettyKey(raw: string): string {
  return raw
    .split(/\s+or\s+/)
    .map((combo) =>
      combo
        .split(/\s+/)
        .filter((t) => t && !/^no_/i.test(t))
        .map((t) => {
          const k = t.replace(/^VK_/i, "");
          const lower = k.toLowerCase();
          const names: Record<string, string> = { ctrl: "Ctrl", shift: "Shift", alt: "Alt", up: "↑", down: "↓", left: "←", right: "→", oem_2: "/", divide: "Num /", multiply: "Num *", subtract: "Num -", add: "Num +" };
          if (names[lower]) return names[lower];
          if (/^numpad\d$/i.test(k)) return `Num ${k.slice(-1)}`;
          return k.length === 1 ? k.toUpperCase() : k.replace(/_/g, " ");
        })
        .join(" + "),
    )
    .filter(Boolean)
    .join("  or  ");
}

export const kindLabel: Record<string, string> = { cycle: "cycles", toggle: "toggles", hold: "hold", activate: "press" };

/** What a key does, best guess: the author's comment, else the variable names. */
export function describe(k: KeyBind): string {
  if (k.comment) return k.comment;
  const vars = k.vars.map((v) => {
    const [name, values] = v.split("=").map((x) => x.trim());
    const n = values?.split(",").length ?? 0;
    return `${name.replace(/^\$/, "")}${n > 1 ? ` (${n} states)` : ""}`;
  });
  return vars.join(", ") || k.section.replace(/^Key/i, "");
}

/** The overlay hotkey as stored ("Ctrl+Shift+KeyH") -> "Ctrl + Shift + H". */
export function prettyHotkey(hk: string): string {
  return hk
    .split("+")
    .map((t) => t.replace(/^Key([A-Z])$/, "$1").replace(/^Digit(\d)$/, "$1").replace(/^Numpad/, "Num ").replace(/^Arrow/, ""))
    .join(" + ");
}

const MODIFIER_CODES = /^(Control|Shift|Alt|Meta|OS)(Left|Right)?$/;
/** Keys fine to use without a modifier: nothing else (games included) needs them. */
const LONE_OK = /^(F\d{1,2}|Pause|ScrollLock|Insert)$/;

/** Turn a keydown into an overlay hotkey, or null while only modifiers are held. */
export function hotkeyFromEvent(e: KeyboardEvent): { hotkey: string | null; error?: string } {
  if (MODIFIER_CODES.test(e.code)) return { hotkey: null };
  const mods = [e.ctrlKey && "Ctrl", e.shiftKey && "Shift", e.altKey && "Alt"].filter(Boolean) as string[];
  if (!mods.length && !LONE_OK.test(e.code)) return { hotkey: null, error: "Hold Ctrl, Shift or Alt with it (or use an F key), so the key still works everywhere else." };
  return { hotkey: [...mods, e.code].join("+") };
}
