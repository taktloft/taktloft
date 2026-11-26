// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Keyboard shortcuts that work on every keyboard layout (plan §5.5, complaint 7; ADR 0004).
//
// Rules:
// - A shortcut is defined on the **character** the key produces (`KeyboardEvent.key`), so
//   Ctrl+Z is the key labelled Z on QWERTY, QWERTZ and AZERTY alike. On German QWERTZ that
//   key sits where Y is on US QWERTY; binding the physical key (`code`) would put undo on
//   the key labelled Y.
// - Layouts that don't produce Latin letters (Cyrillic, Greek, …) fall back to the physical
//   key, as US QWERTY would label it, so Ctrl+Z still works there.
// - **AltGr is never part of a shortcut.** On Windows, AltGr arrives as Ctrl+Alt; on German
//   QWERTZ it types @ € { [ ] } \ ~ |. Any key pressed with Ctrl+Alt is text.
// - Alt (without Ctrl) only goes with named keys (Alt+↑, Alt+Shift+Page Up; #115), never with
//   a character: Alt+letter types characters on a Mac and on some layouts.
// - Symbols are matched as characters too: "+" is its own key on QWERTZ and Shift+"=" on
//   QWERTY; both give "+". Shift is therefore ignored for digits and symbols, and checked for
//   letters and named keys (Shift+T is not T; Shift+Arrow is not Arrow).
// - `Digit<N>` matches the physical digit key (`event.code`), so Ctrl+1 works on AZERTY, where
//   the unshifted key types "&".
//
// The shortcuts themselves are in keymap.json, the one source the handbook's shortcut
// reference is generated from (tools/docgen).

import keymap from "./keymap.json";

export type Action =
  | { kind: "digit" }
  | { kind: "move"; dx: number; dy: number; bar: boolean; extend: boolean }
  | { kind: "delete" }
  | { kind: "undo" }
  | { kind: "redo" }
  | { kind: "zoom"; factor: number }
  | { kind: "zoomReset" }
  | { kind: "play" }
  | { kind: "playOrStop" }
  | { kind: "loop" }
  | { kind: "toggleView" }
  | { kind: "clearSelection" }
  | { kind: "open" }
  | { kind: "save" }
  | { kind: "saveAs" }
  | { kind: "newSong" }
  | { kind: "closeSong" }
  | { kind: "switchSong"; step: number }
  | { kind: "edit"; code: string; a?: number; b?: number; c?: number; flags?: number }
  | { kind: "voice"; voice: number }
  | { kind: "copy" }
  | { kind: "cut" }
  | { kind: "paste"; mode: number }
  | { kind: "selectAll" }
  | { kind: "home" | "end"; song: boolean }
  | { kind: "duplicate" }
  | { kind: "command"; id: string };

/** An action with the id of the keymap command it belongs to. */
export type Resolved = Action & { id: string };

interface Binding {
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  /** Letters and named keys care about Shift; digits and symbols already carry it. */
  shiftMatters: boolean;
  command: Resolved;
}

interface KeymapEntry {
  id: string;
  context: string;
  keys: string[];
  action?: Action;
}

const bindings = new Map<string, Binding[]>();
const commands = new Map<string, Resolved>();

function parseKey(spec: string): { ctrl: boolean; alt: boolean; shift: boolean; token: string } {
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
  // Ctrl+Alt is AltGr on Windows, and Alt+character types text: neither is a shortcut.
  if (alt && (ctrl || rest.length === 1 || rest.startsWith("Digit"))) {
    throw new Error(`keymap: Alt only goes with named keys, without Ctrl (${spec})`);
  }
  return { ctrl, alt, shift, token: rest.length === 1 ? rest.toLowerCase() : rest };
}

for (const entry of (keymap as { commands: KeymapEntry[] }).commands) {
  if (entry.context !== "score" || !entry.action) continue;
  const command = { ...entry.action, id: entry.id } as Resolved;
  commands.set(entry.id, command);
  for (const spec of entry.keys) {
    const { ctrl, alt, shift, token } = parseKey(spec);
    const shiftMatters = token.length > 1 ? !token.startsWith("Digit") : token >= "a" && token <= "z";
    const list = bindings.get(token) ?? [];
    list.push({ ctrl, alt, shift, shiftMatters, command });
    bindings.set(token, list);
  }
}

/** The score command with this keymap id (what the palette's buttons run), or undefined. */
export function commandById(id: string): Resolved | undefined {
  return commands.get(id);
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

/** The digit a "digit" action typed, from the physical or the produced character. */
export function digitOf(event: KeyboardEvent): number {
  const key = shortcutKey(event);
  return key.length === 1 && key >= "0" && key <= "9" ? key.charCodeAt(0) - 48 : 0;
}

export function resolve(event: KeyboardEvent): Resolved | null {
  if (event.getModifierState("AltGraph")) return null;
  const command = event.ctrlKey || event.metaKey;
  // Ctrl+Alt is AltGr on Windows: always text.
  if (event.altKey && command) return null;
  const key = shortcutKey(event);
  const digit = /^(?:Digit|Numpad)([0-9])$/.exec(event.code);
  const candidates = [...(bindings.get(key) ?? []), ...(digit ? (bindings.get(`Digit${digit[1]}`) ?? []) : [])];
  for (const binding of candidates) {
    if (binding.ctrl !== command || binding.alt !== event.altKey) continue;
    if (binding.shiftMatters && binding.shift !== event.shiftKey) continue;
    return binding.command;
  }
  return null;
}
