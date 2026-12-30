// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Key specs ("Ctrl+Shift+Z", "Alt+ArrowUp", "Ctrl+Digit1", "L"): reading them, matching them
// against key events, recording them from key events, and showing them. The rules are those of
// input.ts (plan §5.5, ADR 0004): shortcuts are matched on the character a key types, AltGr
// (Ctrl+Alt on Windows) is never a shortcut with a character, Alt only goes with named keys and
// `Digit<N>`, and Shift only counts for letters and named keys. `Digit<N>` is the physical digit
// key: whatever character it types with Alt, it is known by its place.

import { getLocale } from "./paraglide/runtime.js";

export interface KeySpec {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  /** The character (lower case) or the key name ("ArrowLeft", "Digit1", "F8", "Space"). */
  token: string;
}

/** Reads a spec; modifiers in any order. */
export function parseKey(spec: string): KeySpec {
  let ctrl = false;
  let alt = false;
  let shift = false;
  let rest = spec;
  for (;;) {
    if (rest.startsWith("Alt+") && rest.length > 4) {
      alt = true;
      rest = rest.slice(4);
    } else if (rest.startsWith("Ctrl+") && rest.length > 5) {
      ctrl = true;
      rest = rest.slice(5);
    } else if (rest.startsWith("Shift+") && rest.length > 6) {
      shift = true;
      rest = rest.slice(6);
    } else {
      break;
    }
  }
  return { ctrl, alt, shift, token: rest.length === 1 ? rest.toLowerCase() : rest };
}

/** Letters and named keys care about Shift; digits and symbols already carry it. */
export function shiftMatters(token: string): boolean {
  return token.length > 1 ? !token.startsWith("Digit") : token >= "a" && token <= "z";
}

/** Why a spec can't be a shortcut, or null. Ctrl+Alt is AltGr on Windows, so it can't go with
 *  a character (it types text); with a named key (Insert, the arrows) it can. Alt with a
 *  character types another one (on a Mac, and on some layouts), so it can't be matched; a digit
 *  key can, by its place. */
export function keyProblem(spec: string): "altGr" | "altCharacter" | null {
  const { ctrl, alt, token } = parseKey(spec);
  const character = token.length === 1 || token.startsWith("Digit");
  if (alt && ctrl && character) return "altGr";
  if (alt && token.length === 1) return "altCharacter";
  return null;
}

/** One string per distinct shortcut: two specs with the same canonical form are the same keys
 *  for the resolver ("Ctrl+Shift+1" is "Ctrl+Digit1", "Shift++" is "+"). */
export function canonicalKey(spec: string): string {
  const { ctrl, alt, shift, token } = parseKey(spec);
  const digit = /^Digit([0-9])$/.exec(token);
  const key = digit ? digit[1] : token;
  return `${ctrl ? "C" : ""}${alt ? "A" : ""}${shiftMatters(token) && shift ? "S" : ""}:${key}`;
}

/** The character (lower case) or key name a shortcut is matched against. */
export function shortcutKey(event: KeyboardEvent): string {
  const key = event.key;
  if (key.length !== 1) return key; // "ArrowLeft", "Delete", "Enter", …
  const lower = key.toLowerCase();
  if (lower >= " " && lower <= "~") return lower === " " ? "Space" : lower;
  const letter = /^Key([A-Z])$/.exec(event.code);
  if (letter) return letter[1].toLowerCase();
  const digit = /^(?:Digit|Numpad)([0-9])$/.exec(event.code);
  if (digit) return digit[1];
  return lower;
}

/** Ctrl+Alt with a character or digit: AltGr on Windows, so the event is text, never a shortcut.
 *  A named key (Insert, the arrows) types nothing under AltGr, so it can be one (#334). */
export function altGrText(event: KeyboardEvent): boolean {
  if (!event.altKey || !(event.ctrlKey || event.metaKey)) return false;
  return shortcutKey(event).length === 1 || /^(?:Digit|Numpad)[0-9]$/.test(event.code);
}

/** The digit key of an event ("Digit1"), by its place; undefined for other keys. The number pad
 *  counts too, but not with Alt: on Windows that types a character by its code. */
export function digitKey(event: KeyboardEvent): string | undefined {
  const [, row, digit] = /^(Digit|Numpad)([0-9])$/.exec(event.code) ?? [];
  return digit && (row === "Digit" || !event.altKey) ? `Digit${digit}` : undefined;
}

/** Whether a key event is the shortcut `spec`, as input.ts's resolver matches it. */
export function matchesKey(event: KeyboardEvent, spec: string): boolean {
  if (event.getModifierState("AltGraph") || altGrText(event)) return false;
  const command = event.ctrlKey || event.metaKey;
  const parsed = parseKey(spec);
  if (parsed.ctrl !== command || parsed.alt !== event.altKey) return false;
  if (shiftMatters(parsed.token) && parsed.shift !== event.shiftKey) return false;
  if (parsed.token.startsWith("Digit")) return digitKey(event) === parsed.token;
  return shortcutKey(event) === parsed.token;
}

export type Recorded =
  | { spec: string }
  /** Only modifiers so far: wait for the key. */
  | { pending: true }
  | { problem: "altGr" | "altCharacter" | "tab" | "unknown" };

const MODIFIERS = new Set(["Control", "Shift", "Alt", "Meta", "AltGraph", "OS", "CapsLock", "NumLock", "ScrollLock", "Fn", "Hyper", "Super"]);

/** The spec of a key event pressed to record a shortcut, layout-aware like the resolver:
 *  letters by the character they type (upper case in the spec), digits with Ctrl or Alt by the
 *  physical key (`Ctrl+Digit1`, so it works on AZERTY), other characters without Shift (it is
 *  part of the character), named keys with every modifier. Cmd counts as Ctrl. */
export function recordKey(event: KeyboardEvent): Recorded {
  if (MODIFIERS.has(event.key)) return { pending: true };
  const ctrl = event.ctrlKey || event.metaKey;
  if (event.getModifierState("AltGraph")) return { problem: "altGr" };
  if (event.key === "Dead" || event.key === "Unidentified" || event.key === "Process" || event.key === "") return { problem: "unknown" };
  let token = shortcutKey(event);
  if (ctrl || event.altKey) token = digitKey(event) ?? token;
  const character = token.length === 1 || token.startsWith("Digit");
  if (event.altKey && ctrl && character) return { problem: "altGr" };
  if (event.altKey && token.length === 1) return { problem: "altCharacter" };
  // Tab moves the focus; with Ctrl it is free (Ctrl+Tab switches songs).
  if (token === "Tab" && !ctrl) return { problem: "tab" };
  const shift = event.shiftKey && shiftMatters(token);
  const name = token.length === 1 ? token.toUpperCase() : token;
  return { spec: `${event.altKey ? "Alt+" : ""}${ctrl ? "Ctrl+" : ""}${shift ? "Shift+" : ""}${name}` };
}

const NAMES_DE: Record<string, string> = {
  Space: "Leertaste",
  Delete: "Entf",
  Backspace: "Rücktaste",
  Insert: "Einfg",
  Home: "Pos1",
  End: "Ende",
  PageUp: "Bild ↑",
  PageDown: "Bild ↓",
  Enter: "Eingabe",
};
const NAMES_EN: Record<string, string> = { PageUp: "Page up", PageDown: "Page down" };
const NAMES: Record<string, string> = { Escape: "Esc", ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓" };

/** A spec as a person reads it, in the interface's language (as tools/docgen writes it):
 *  "Ctrl+Shift+Z", in German "Strg+Umschalt+Z"; "Ctrl+Digit1" is "Ctrl+1". */
export function keyLabel(spec: string): string {
  const german = getLocale() === "de";
  const { ctrl, alt, shift, token } = parseKey(spec);
  const parts: string[] = [];
  if (alt) parts.push("Alt");
  if (ctrl) parts.push(german ? "Strg" : "Ctrl");
  if (shift) parts.push(german ? "Umschalt" : "Shift");
  let name = (german ? NAMES_DE[token] : NAMES_EN[token]) ?? NAMES[token];
  if (!name) name = token.startsWith("Digit") ? token.slice(5) : token.length === 1 ? token.toUpperCase() : token;
  parts.push(name);
  return parts.join("+");
}
