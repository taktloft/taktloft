// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The user's keyboard shortcuts (issue #96): keymap.json holds the defaults (and is what the
// handbook's reference documents); the user's changes are kept here, as a map from command id
// to its keys, in localStorage like the other preferences. input.ts and the panel keys read the
// keys from here, and so does everything that shows a shortcut (tooltips, the palette, the
// status bar hint, the start page), so a changed key shows up everywhere at once.
//
// Which commands can be changed: every command of the score and of the panels. The keys that
// move inside a list, grid or panel (arrows, Enter, Escape, Tab in the track list, the mixer,
// the palette and the drum grid) and the fret digits are fixed: they follow the platform's
// conventions for those controls and screen readers expect them.

import { createSignal } from "solid-js";
import keymap from "./keymap.json";
import { m } from "./i18n";
import { canonicalKey, keyLabel, keyProblem, matchesKey } from "./keys";

export interface ShortcutCommand {
  id: string;
  context: string;
  /** The keys in keymap.json. */
  defaults: readonly string[];
  /** How keymap.json shows the default keys, if not key by key ("0 … 9"). */
  show?: readonly string[];
  /** Whether the user can change the keys. */
  customizable: boolean;
  /** Handbook path. */
  docs: string;
}

interface KeymapEntry {
  id: string;
  context: string;
  keys: string[];
  show?: string[];
  docs: string;
}

/** The contexts in the order the settings list them. Score and panel keys share one scope:
 *  the panel keys work while the score has the focus. */
export const SHORTCUT_CONTEXTS = ["score", "panels", "trackList", "mixer", "palette", "drumGrid"] as const;
export type ShortcutContext = (typeof SHORTCUT_CONTEXTS)[number];

const FIXED = new Set(["digits", "panelLeave"]);

const COMMANDS: readonly ShortcutCommand[] = (keymap as { commands: KeymapEntry[] }).commands.map((entry) => ({
  id: entry.id,
  context: entry.context,
  defaults: entry.keys,
  show: entry.show,
  customizable: (entry.context === "score" || entry.context === "panels") && !FIXED.has(entry.id),
  docs: entry.docs,
}));
const BY_ID = new Map(COMMANDS.map((c) => [c.id, c]));

/** Every command of keymap.json, in its order. */
export function shortcutCommands(): readonly ShortcutCommand[] {
  return COMMANDS;
}

export function shortcutCommand(id: string): ShortcutCommand | undefined {
  return BY_ID.get(id);
}

/** The name of a command, from its `cmd<Id>` message (the handbook's reference uses the same). */
export function commandName(id: string): string {
  const key = `cmd${id[0].toUpperCase()}${id.slice(1)}`;
  const message = (m as unknown as Record<string, (() => string) | undefined>)[key];
  return message ? message() : id;
}

// ---- The user's keys ----------------------------------------------------------------------

export const SHORTCUTS_KEY = "shortcuts";

type Overrides = Record<string, string[]>;

/** Keeps what is usable: known, customizable commands and keys that obey the rules. */
function clean(value: unknown): Overrides {
  const result: Overrides = {};
  if (!value || typeof value !== "object" || Array.isArray(value)) return result;
  for (const [id, keys] of Object.entries(value as Record<string, unknown>)) {
    if (!BY_ID.get(id)?.customizable || !Array.isArray(keys)) continue;
    const valid = keys.filter((k): k is string => typeof k === "string" && k.length > 0 && keyProblem(k) === null);
    result[id] = [...new Set(valid)];
  }
  return result;
}

function load(): Overrides {
  try {
    return clean(JSON.parse(localStorage.getItem(SHORTCUTS_KEY) ?? "{}"));
  } catch {
    return {};
  }
}

const [overrides, setOverrides] = createSignal<Overrides>(load());
const listeners = new Set<() => void>();

function store(next: Overrides): void {
  setOverrides(next);
  try {
    if (Object.keys(next).length === 0) localStorage.removeItem(SHORTCUTS_KEY);
    else localStorage.setItem(SHORTCUTS_KEY, JSON.stringify(next));
  } catch {
    // Only a preference: it still applies until the window closes.
  }
  for (const fn of [...listeners]) fn();
}

/** Called after any change of the user's keys. Returns the function that stops it. */
export function onShortcutsChanged(fn: () => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

/** The keys a command has now (reactive in Solid). */
export function keysOf(id: string): readonly string[] {
  return overrides()[id] ?? BY_ID.get(id)?.defaults ?? [];
}

/** Whether the user changed a command's keys. */
export function isCustomized(id: string): boolean {
  const own = overrides()[id];
  const command = BY_ID.get(id);
  if (!own || !command) return false;
  return own.length !== command.defaults.length || own.some((k, i) => k !== command.defaults[i]);
}

/** Sets a command's keys (an empty list: no key). Keys that break the rules are refused. */
export function setKeys(id: string, keys: readonly string[]): void {
  if (!BY_ID.get(id)?.customizable) throw new Error(`shortcut ${id} can't be changed`);
  const bad = keys.find((k) => keyProblem(k) !== null);
  if (bad) throw new Error(`shortcut ${bad} breaks the key rules`);
  const next = { ...overrides(), [id]: [...new Set(keys)] };
  if (!isDifferent(id, next[id])) delete next[id];
  store(next);
}

function isDifferent(id: string, keys: readonly string[]): boolean {
  const defaults = BY_ID.get(id)?.defaults ?? [];
  return keys.length !== defaults.length || keys.some((k, i) => k !== defaults[i]);
}

export function resetKeys(id: string): void {
  const next = { ...overrides() };
  delete next[id];
  store(next);
}

export function resetAllKeys(): void {
  store({});
}

/** The scope a command's keys must be unique in. Escape in a panel (back to the score) is
 *  the panel's own, beside Escape in the score. */
function scopeOf(command: ShortcutCommand): string {
  if (command.id === "panelLeave") return command.id;
  return command.context === "score" || command.context === "panels" ? "global" : command.context;
}

/** The commands (other than `id`) that `spec` already runs in `id`'s scope. */
export function conflictsOf(id: string, spec: string): ShortcutCommand[] {
  const command = BY_ID.get(id);
  if (!command) return [];
  const scope = scopeOf(command);
  const wanted = canonicalKey(spec);
  return COMMANDS.filter(
    (c) => c.id !== id && scopeOf(c) === scope && keysOf(c.id).some((k) => canonicalKey(k) === wanted),
  );
}

/** Gives `spec` to `id`, taking it from the commands that had it. Fails (false) if one of them
 *  can't be changed. `replace`: the key `replace` of `id` is changed, else `spec` is added. */
export function assignKey(id: string, spec: string, replace?: string): boolean {
  const others = conflictsOf(id, spec);
  if (others.some((c) => !c.customizable)) return false;
  const wanted = canonicalKey(spec);
  const next = { ...overrides() };
  for (const other of others) {
    next[other.id] = keysOf(other.id).filter((k) => canonicalKey(k) !== wanted);
  }
  const own = keysOf(id).filter((k) => canonicalKey(k) !== wanted);
  const at = replace === undefined ? -1 : own.indexOf(replace);
  if (at >= 0) own.splice(at, 1, spec);
  else own.push(spec);
  next[id] = own;
  for (const changed of [id, ...others.map((c) => c.id)]) {
    if (!isDifferent(changed, next[changed])) delete next[changed];
  }
  store(next);
  return true;
}

// ---- Showing keys -------------------------------------------------------------------------

/** The first key of a command as a person reads it ("Ctrl+S", German "Strg+S"); "" if it has
 *  none. Reactive. */
export function shortcutLabel(id: string): string {
  const command = BY_ID.get(id);
  if (!command) return "";
  if (command.show && !isCustomized(id)) return command.show[0].split(" … ").map(keyLabel).join(" … ");
  const first = keysOf(id)[0];
  return first ? keyLabel(first) : "";
}

/** All keys of a command, as a person reads them. Reactive. */
export function shortcutLabels(id: string): string[] {
  const command = BY_ID.get(id);
  if (!command) return [];
  if (command.show && !isCustomized(id)) return command.show.map((s) => s.split(" … ").map(keyLabel).join(" … "));
  return keysOf(id).map(keyLabel);
}

// ---- Export and import ----------------------------------------------------------------------

/** The user's keys as JSON (only the changed commands). */
export function exportShortcuts(): string {
  return JSON.stringify({ taktloftShortcuts: 1, keys: overrides() }, null, 2);
}

/** Replaces the user's keys with those of an exported file; returns how many commands it
 *  changes. Throws if the text is not such a file. */
export function importShortcuts(text: string): number {
  const data = JSON.parse(text) as { taktloftShortcuts?: number; keys?: unknown };
  if (data.taktloftShortcuts !== 1 || typeof data.keys !== "object") throw new Error("not a shortcut file");
  const next = clean(data.keys);
  store(next);
  return Object.keys(next).length;
}

// ---- Recording and matching -------------------------------------------------------------------

let recording = false;

/** Whether a key event is typed into a text field: a key without Ctrl that is not a function
 *  key types there, whatever it is bound to. */
function typing(event: KeyboardEvent): boolean {
  const target = event.target as HTMLElement | null;
  const tag = target?.tagName;
  const field = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target?.isContentEditable === true;
  return field && !event.ctrlKey && !event.metaKey && !/^F\d+$/.test(event.key);
}

/** Whether a key event is one of a command's keys now (for the keys outside input.ts: the
 *  panels, the layout). Never while a key is being recorded, nor for text typed into a field. */
export function matchesCommand(event: KeyboardEvent, id: string): boolean {
  return !recording && !typing(event) && keysOf(id).some((spec) => matchesKey(event, spec));
}

/** While a key is being recorded in the settings, no shortcut runs. */
export function setRecording(on: boolean): void {
  recording = on;
}

export function isRecording(): boolean {
  return recording;
}
