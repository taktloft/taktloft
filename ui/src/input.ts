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
// - **AltGr is never part of a shortcut with a character.** On Windows, AltGr can arrive as
//   Ctrl+Alt; on German QWERTZ it types @ € { [ ] } \ ~ |. A character or digit pressed with
//   Ctrl+Alt is text. Named keys (Insert, the arrows) type nothing under AltGr on any layout,
//   so Ctrl+Alt+Insert can be a shortcut (#334).
// - Alt (without Ctrl) only goes with named keys (Alt+↑, Alt+Shift+Page Up; #115), never with
//   a character: Alt+letter types characters on a Mac and on some layouts.
// - Symbols are matched as characters too: "+" is its own key on QWERTZ and Shift+"=" on
//   QWERTY; both give "+". Shift is therefore ignored for digits and symbols, and checked for
//   letters and named keys (Shift+T is not T; Shift+Arrow is not Arrow).
// - `Digit<N>` matches the physical digit key (`event.code`), so Ctrl+1 works on AZERTY, where
//   the unshifted key types "&".
//
// The default shortcuts are in keymap.json, the one source the handbook's shortcut reference is
// generated from (tools/docgen). The user can change them in the settings (shortcuts.ts, #96);
// the bindings here are rebuilt whenever they change. Reading and matching key specs: keys.ts.

import keymap from "./keymap.json";
import { altGrText, keyProblem, parseKey, shiftMatters, shortcutKey } from "./keys";
import { isRecording, keysOf, onShortcutsChanged } from "./shortcuts";

export { shortcutKey };

export type Action =
  | { kind: "digit" }
  | { kind: "move"; dx: number; dy: number; bar: boolean; extend: boolean }
  | { kind: "delete" }
  /** The cursor to the previous (-1) or next (1) shown track, in the same bar and about the same place (#334). */
  | { kind: "track"; step: number }
  | { kind: "undo" }
  | { kind: "redo" }
  | { kind: "zoom"; factor: number }
  | { kind: "zoomReset" }
  | { kind: "play" }
  | { kind: "playOrStop" }
  | { kind: "loop" }
  | { kind: "toggleView" }
  | { kind: "followPlayback" }
  | { kind: "clearSelection" }
  | { kind: "open" }
  | { kind: "save" }
  | { kind: "saveAs" }
  | { kind: "newSong" }
  | { kind: "closeSong" }
  | { kind: "reopenSong" }
  | { kind: "switchSong"; step: number }
  | { kind: "edit"; code: string; a?: number; b?: number; c?: number; flags?: number }
  | { kind: "voice"; voice: number }
  /** `allTracks`: the bars of the selection (or the cursor's bar) on every track, not only the selected staves. */
  | { kind: "copy"; allTracks?: boolean }
  | { kind: "cut" }
  | { kind: "paste"; mode: number }
  | { kind: "selectAll" }
  | { kind: "home" | "end"; song: boolean }
  | { kind: "duplicate" }
  | { kind: "confirmRest" }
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
const entries = (keymap as { commands: KeymapEntry[] }).commands;

// The defaults obey the rules (the user's keys are checked when they are set).
for (const entry of entries) {
  for (const spec of entry.keys) {
    if (keyProblem(spec)) throw new Error(`keymap: Alt only goes with named keys, without Ctrl (${spec})`);
  }
  if (entry.context === "score" && entry.action) commands.set(entry.id, { ...entry.action, id: entry.id } as Resolved);
}

/** The score's bindings, from the keys each command has now (shortcuts.ts). */
function buildBindings(): void {
  bindings.clear();
  for (const [id, command] of commands) {
    for (const spec of keysOf(id)) {
      const { ctrl, alt, shift, token } = parseKey(spec);
      const list = bindings.get(token) ?? [];
      list.push({ ctrl, alt, shift, shiftMatters: shiftMatters(token), command });
      bindings.set(token, list);
    }
  }
}
buildBindings();
onShortcutsChanged(buildBindings);

/** The score command with this keymap id (what the palette's buttons run), or undefined. */
export function commandById(id: string): Resolved | undefined {
  return commands.get(id);
}

/** The digit a "digit" action typed, from the physical or the produced character. */
export function digitOf(event: KeyboardEvent): number {
  const key = shortcutKey(event);
  return key.length === 1 && key >= "0" && key <= "9" ? key.charCodeAt(0) - 48 : 0;
}

export function resolve(event: KeyboardEvent): Resolved | null {
  // While the settings record a key, it runs nothing.
  if (isRecording() || event.getModifierState("AltGraph")) return null;
  const command = event.ctrlKey || event.metaKey;
  // Ctrl+Alt is AltGr on Windows: with a character or digit always text (keys.ts).
  if (altGrText(event)) return null;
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
