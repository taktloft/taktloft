// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings' state (issue #96, #93, #745): every setting is one entry of `SETTINGS`. Where it
// belongs (topic and group), its texts and its default are in settings.json, which the handbook's
// settings reference is generated from too; its type, how it is stored and what can be chosen are
// `BEHAVIOUR` here. The list is exported so a search over every setting and command can enumerate
// it; `focusSetting(id)` opens the settings at a setting's control. All settings are remembered in
// localStorage (in the desktop app too: it is the webview's storage), under the keys the app
// used before. The panel that shows them is settings/settings.tsx; the state is here, below
// the shell and the panels, because the View menu, the layouts, the search and the track
// headers read it too (#377).

import type { OutputChoice } from "../bridge/transport";
import { audioOutput, BUFFER_SIZES, bufferLabel, canBeExclusive, DEFAULT_DEVICE, deviceOptions, parseDevice } from "./audiooutput";
import { audioInputs, inputOptions, NO_INPUT, parseInput } from "./audioinput";
import { createSignal } from "solid-js";
import { languageSetting, m, systemLanguage } from "../i18n";
import { shortcutLabel } from "../shortcuts";
import { FASTEST, SLOWEST } from "./practice";
import { type Accent, loadAccent, saveAccent } from "../theme";
import { VOLUME_MAX, VOLUME_MIN } from "../levels";
import metadata from "./settings.json";

// ---- Storage --------------------------------------------------------------------------------

function stored(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function store(key: string, value: string | null): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // Only a preference: it still applies until the window closes.
  }
}

function storedNumber(key: string, allowed: (n: number) => boolean, fallback: number): number {
  const text = stored(key);
  const value = Number(text);
  return text !== null && text !== "" && Number.isFinite(value) && allowed(value) ? value : fallback;
}

/**
 * The interface sizes on offer, in percent. 100 % is `UI_BASE` of the unscaled size: what was
 * shown as 90 % before #350 is the new 100 %.
 */
export const UI_SIZES = [80, 90, 100, 110, 125, 150, 175, 200];
export const UI_BASE = 0.9;
/** The score sizes a song can open with, in percent (100 % is 80 % of the old 100 %, #350). */
export const SCORE_SIZES = [50, 75, 100, 125, 150, 200, 250, 300, 400];
export const SCORE_BASE = 0.8;
/** Any whole percent in this range is accepted as the score size a user saved as their own. */
const SCORE_RANGE = [25, 500] as const;
/** How many bars the count-in can have. */
export const COUNT_INS = [0, 1, 2, 3, 4];

function loadCountIn(): number {
  return stored("countIn") === "true" ? 1 : storedNumber("countIn", (n) => COUNT_INS.includes(n), 0);
}

/** The bars the count-in had when it was last switched off: what its button switches on again. */
export function lastCountIn(): number {
  return storedNumber("countInBars", (n) => n > 0 && COUNT_INS.includes(n), 1);
}

/**
 * Sizes saved before #350 count from the unscaled size (100 % = 100 %); today 100 % is smaller.
 * The key says the sizes are in today's unit; without it, what is stored is converted once, so
 * the interface and the scores look as they did.
 */
const SIZE_UNIT_KEY = "sizeUnit";
const SIZE_UNIT = "2";

function nearest(list: readonly number[], value: number): number {
  return list.reduce((best, n) => (Math.abs(n - value) < Math.abs(best - value) ? n : best));
}

/** Converts the interface and score sizes an older version stored (once). */
export function migrateSizes(): void {
  if (stored(SIZE_UNIT_KEY) === SIZE_UNIT) return;
  const ui = Number(stored("uiSize"));
  if (stored("uiSize") !== null && Number.isFinite(ui)) store("uiSize", String(nearest(UI_SIZES, ui / UI_BASE)));
  const score = Number(stored("scoreSize"));
  if (stored("scoreSize") !== null && Number.isFinite(score)) store("scoreSize", String(Math.round(score / SCORE_BASE)));
  store(SIZE_UNIT_KEY, SIZE_UNIT);
}

migrateSizes();

export const loadUiSize = () => storedNumber("uiSize", (n) => UI_SIZES.includes(n), 100);
export const loadScoreSize = () =>
  storedNumber("scoreSize", (n) => Number.isInteger(n) && n >= SCORE_RANGE[0] && n <= SCORE_RANGE[1], 100);

/** Remembers the score size without applying it (the one a personal default saved). */
export const saveScoreSize = (percent: number) => store("scoreSize", String(percent));

/** The sizes on offer plus the one in use, if it is none of them (a saved personal size). */
export const withCurrent = (sizes: readonly number[], current: number) =>
  (sizes.includes(current) ? [...sizes] : [...sizes, current].sort((a, b) => a - b)).map((n) => ({
    value: n,
    label: () => `${n} %`,
  }));

/** Scales the interface around the score: the toolbar, the track panel, the messages and the
 * status bar (CSS `zoom` on those; the canvas keeps its own pixel grid, so hit-testing needs
 * no correction). `--ui-zoom` tells code that positions fixed elements. */
export function applyUiSize(percent: number): void {
  // Rounded to four places: 110 % is 0.99, not 0.9900000000000001.
  document.documentElement.style.setProperty("--ui-zoom", String(Math.round(percent * UI_BASE * 100) / 10000));
}

// ---- The settings -----------------------------------------------------------------------------

/** The topics of the list at the left, and the groups with a heading inside each (settings.json). */
export type SettingTopic = "general" | "appearance" | "audio" | "playback" | "notation" | "statusbar" | "instruments" | "shortcuts";
export type SettingGroup =
  | "language"
  | "updates"
  | "interface"
  | "score"
  | "output"
  | "input"
  | "tuner"
  | "editing"
  | "metronome"
  | "countIn"
  | "speed"
  | "checks"
  | "tips"
  | "cursorFields"
  | "selectionFields"
  | "fretboard"
  | "instruments"
  | "shortcuts";

/** A message by its key in settings.json (a test checks that every one exists). */
function message(key: string, params?: Record<string, string>): string {
  const text = (m as unknown as Record<string, ((params?: Record<string, string>) => string) | undefined>)[key];
  return text ? text(params) : key;
}

export const SETTING_TOPICS: ReadonlyArray<{ id: SettingTopic; title: () => string }> = metadata.topics.map((t) => ({
  id: t.id as SettingTopic,
  title: () => message(t.title),
}));

export const SETTING_GROUPS: ReadonlyArray<{ id: SettingGroup; topic: SettingTopic; title: () => string }> = metadata.groups.map((g) => ({
  id: g.id as SettingGroup,
  topic: g.topic as SettingTopic,
  title: () => message(g.title),
}));

/** Groups only some hosts have (the updates in the installed app): whether this one has it. */
const conditions = new Map<SettingGroup, () => boolean>();

export function showGroupWhen(group: SettingGroup, condition: () => boolean): void {
  conditions.set(group, condition);
}

export function groupShown(group: SettingGroup): boolean {
  return conditions.get(group)?.() ?? true;
}

export type ThemeSetting = "system" | "light" | "dark" | "paper";
export type LanguageSetting = "system" | "en" | "de";

interface Option<T> {
  value: T;
  label: () => string;
}

/** What settings.json says about a setting. */
interface Described<T> {
  id: string;
  group: SettingGroup;
  label: () => string;
  description?: () => string;
  default: T;
}

interface Stored<T> {
  /** Only where it makes sense (a driver only Windows has); missing: always. */
  shown?: () => boolean;
  /** The stored value (the default if none or not usable). */
  load: () => T;
  save: (value: T) => void;
}

type Kind<Extra> =
  | (Stored<string> & Extra & { type: "choice"; options: () => Option<string>[] })
  | (Stored<number> & Extra & { type: "number"; options: () => Option<number>[] })
  | (Stored<number> & Extra & { type: "range"; min: number; max: number; step: number; text: (value: number) => string })
  | (Stored<boolean> & Extra & { type: "toggle" })
  | (Stored<Accent> & Extra & { type: "accent" });

type Behaviour = Kind<unknown>;
export type SettingDefinition = Behaviour & Described<string | number | boolean>;

const percent = (n: number) => `${n} %`;
const languageName = (code: "en" | "de") => (code === "de" ? m.languageGerman() : m.languageEnglish());

/** An on/off setting stored under its own name; only what differs from the default is stored. */
function toggle(id: string): Behaviour {
  const fallback = metadata.settings.find((s) => s.id === id)?.default === true;
  return {
    type: "toggle",
    load: () => (stored(id) === null ? fallback : stored(id) === "true"),
    save: (value) => store(id, value === fallback ? null : String(value)),
  };
}

/** What each setting of settings.json is and does, by its id. A new setting: its line there
 *  (topic, group, texts, default; the handbook's reference is made from it), what it does here,
 *  and `onSetting` where it applies. */
const BEHAVIOUR: Record<string, Behaviour> = {
  language: {
    type: "choice",
    options: () => [
      { value: "system", label: () => m.languageSystem({ language: languageName(systemLanguage()) }) },
      { value: "en", label: () => m.languageEnglish() },
      { value: "de", label: () => m.languageGerman() },
    ],
    load: () => languageSetting(),
    save: (value) => store("language", value === "system" ? null : value),
  },
  theme: {
    type: "choice",
    options: () => [
      { value: "system", label: () => m.themeSystem() },
      { value: "light", label: () => m.themeLight() },
      { value: "dark", label: () => m.themeDark() },
      { value: "paper", label: () => m.themePaper() },
    ],
    load: () => {
      const value = stored("theme");
      return value === "light" || value === "dark" || value === "paper" ? value : "system";
    },
    save: (value) => store("theme", value === "system" ? null : value),
  },
  accent: { type: "accent", load: loadAccent, save: saveAccent },
  uiSize: {
    type: "number",
    options: () => withCurrent(UI_SIZES, loadUiSize()),
    load: loadUiSize,
    save: (value) => store("uiSize", String(value)),
  },
  scoreSize: {
    type: "number",
    options: () => withCurrent(SCORE_SIZES, loadScoreSize()),
    load: loadScoreSize,
    save: saveScoreSize,
  },
  outputDevice: {
    type: "choice",
    options: () => deviceOptions(audioOutput(), settingValue("outputDevice")),
    load: () => {
      const value = stored("outputDevice");
      return value !== null && parseDevice(value) ? value : DEFAULT_DEVICE;
    },
    save: (value) => store("outputDevice", value === DEFAULT_DEVICE ? null : value),
  },
  outputDriver: {
    type: "choice",
    shown: canBeExclusive,
    options: () => [
      { value: "shared", label: () => m.audioDriverShared() },
      { value: "exclusive", label: () => m.audioDriverExclusive() },
    ],
    load: () => (stored("outputDriver") === "exclusive" ? "exclusive" : "shared"),
    save: (value) => store("outputDriver", value === "exclusive" ? value : null),
  },
  outputBuffer: {
    type: "number",
    options: () => BUFFER_SIZES.map((n) => ({ value: n, label: () => bufferLabel(n, audioOutput()?.sampleRate) })),
    load: () => storedNumber("outputBuffer", (n) => BUFFER_SIZES.includes(n), 0),
    save: (value) => store("outputBuffer", value === 0 ? null : String(value)),
  },
  inputDevice: {
    type: "choice",
    options: () => inputOptions(audioInputs(), settingValue("inputDevice")),
    load: () => {
      const value = stored("inputDevice");
      return value !== null && (value === NO_INPUT || parseInput(value)) ? value : DEFAULT_DEVICE;
    },
    save: (value) => store("inputDevice", value === DEFAULT_DEVICE ? null : value),
  },
  tunerReference: {
    type: "range",
    min: 415,
    max: 466,
    step: 1,
    text: (hz) => `${hz} Hz`,
    load: () => storedNumber("tunerReference", (n) => n >= 415 && n <= 466, 440),
    save: (value) => store("tunerReference", value === 440 ? null : String(value)),
  },
  metronomeVolume: {
    type: "range",
    min: VOLUME_MIN,
    max: VOLUME_MAX,
    step: 1,
    text: (db) => (db <= VOLUME_MIN ? "−∞ dB" : `${db > 0 ? "+" : ""}${db} dB`),
    load: () => {
      const db = storedNumber("metronomeVolume", (n) => n >= VOLUME_MIN && n <= VOLUME_MAX, 0);
      // The bottom of the slider was -60 dB before, and silent.
      return db === -60 ? VOLUME_MIN : db;
    },
    save: (value) => store("metronomeVolume", String(value)),
  },
  countIn: {
    type: "number",
    options: () => COUNT_INS.map((n) => ({ value: n, label: () => (n === 0 ? m.settingsCountInOff() : n === 1 ? m.settingsCountInOne() : m.settingsCountInMany({ bars: n })) })),
    // "true": it was on or off before it had a number of bars.
    load: loadCountIn,
    save: (value) => {
      if (value === 0 && loadCountIn() > 0) store("countInBars", String(loadCountIn()));
      store("countIn", value === 0 ? null : String(value));
    },
  },
  speed: {
    type: "range",
    min: SLOWEST,
    max: FASTEST,
    step: 5,
    text: percent,
    load: () => storedNumber("speed", (n) => n >= SLOWEST && n <= FASTEST, 100),
    save: (value) => store("speed", value === 100 ? null : String(value)),
  },
};

/** Every setting, in the order the panel shows them. */
export const SETTINGS: readonly SettingDefinition[] = metadata.settings.map((s): SettingDefinition => {
  const { hint, key } = s as { hint?: string; key?: string };
  return {
    // Everything without a behaviour of its own is an on/off setting.
    ...(BEHAVIOUR[s.id] ?? toggle(s.id)),
    id: s.id,
    group: s.group as SettingGroup,
    label: () => message(s.label),
    description: hint ? () => message(hint, key ? { key: shortcutLabel(key) || m.shortcutNone() } : undefined) : undefined,
    default: s.default,
  };
});

/** Whether this host has the setting. */
export function settingShown(def: SettingDefinition): boolean {
  return groupShown(def.group) && (def.shown?.() ?? true);
}

export function topicOf(group: SettingGroup): SettingTopic {
  return SETTING_GROUPS.find((g) => g.id === group)?.topic ?? "general";
}

/** The settings and groups a search finds: every word in the topic's, the group's or the
 *  setting's own texts. A group found by its name shows all it has. */
export function searchSettings(query: string): Map<SettingGroup, SettingDefinition[] | "all"> {
  const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean);
  const found = new Map<SettingGroup, SettingDefinition[] | "all">();
  if (words.length === 0) return found;
  const has = (text: string) => words.every((word) => text.toLocaleLowerCase().includes(word));
  for (const group of SETTING_GROUPS) {
    if (!groupShown(group.id)) continue;
    const topic = SETTING_TOPICS.find((t) => t.id === group.topic)?.title() ?? "";
    const place = `${topic} ${group.title()}`;
    if (has(place)) {
      found.set(group.id, "all");
      continue;
    }
    const settings = SETTINGS.filter((s) => s.group === group.id && settingShown(s) && has(`${place} ${s.label()} ${s.description?.() ?? ""}`));
    if (settings.length > 0) found.set(group.id, settings);
  }
  return found;
}

const BY_ID = new Map(SETTINGS.map((s) => [s.id, s]));

export function settingDefinition(id: string): SettingDefinition | undefined {
  return BY_ID.get(id);
}

const [values, setValues] = createSignal<Record<string, unknown>>(Object.fromEntries(SETTINGS.map((s) => [s.id, s.load()])));
const listeners = new Map<string, Set<(value: never) => void>>();

/** A setting's value now (reactive in Solid). */
export function settingValue<T = unknown>(id: string): T {
  return values()[id] as T;
}

/** Changes a setting: saves it and applies it (the functions given to `onSetting`). */
export function setSetting(id: string, value: unknown): void {
  const def = BY_ID.get(id);
  if (!def) throw new Error(`no setting ${id}`);
  (def.save as (v: unknown) => void)(value);
  setValues((all) => ({ ...all, [id]: value }));
  for (const fn of listeners.get(id) ?? []) (fn as (v: unknown) => void)(value);
}

/** Applies a setting whenever it changes (main.ts: the theme, the sizes, playback, …).
 *  Returns the function that stops it. */
export function onSetting<T>(id: string, fn: (value: T) => void): () => void {
  const set = listeners.get(id) ?? new Set();
  set.add(fn as (value: never) => void);
  listeners.set(id, set);
  return () => set.delete(fn as (value: never) => void);
}

/** Where to play, as the settings say. */
export function outputChoice(): OutputChoice {
  return {
    device: parseDevice(settingValue<string>("outputDevice")),
    exclusive: settingValue<string>("outputDriver") === "exclusive",
    buffer: settingValue<number>("outputBuffer"),
  };
}

// ---- Opening the settings ---------------------------------------------------------------------

let opener: (() => void) | null = null;

/** How `focusSetting` shows the settings (main.ts: the dock panel, or the dialog). */
export function setSettingsOpener(fn: () => void): void {
  opener = fn;
}

/** The documents the settings view is shown in now (the main window, a pop-out). */
export const settingsRoots = new Set<HTMLElement>();

/** The topic that shows, and what is searched for; they stay while the settings are closed. */
export const [settingsTopic, setSettingsTopic] = createSignal<SettingTopic>("general");
export const [settingsQuery, setSettingsQuery] = createSignal("");

/** Opens the settings at a setting (a setting id of `SETTINGS`, or a group's id: "shortcuts",
 *  "instruments"): its topic shows, its control has the focus and flashes once. */
export function focusSetting(id: string): void {
  const group = SETTING_GROUPS.find((g) => g.id === (BY_ID.get(id)?.group ?? id));
  if (group) {
    setSettingsQuery("");
    setSettingsTopic(group.topic);
  }
  opener?.();
  let tries = 0;
  const attempt = () => {
    for (const root of settingsRoots) {
      const control =
        root.querySelector<HTMLElement>(`[data-setting-control="${CSS.escape(id)}"]`) ??
        root.querySelector<HTMLElement>(`[data-section="${CSS.escape(id)}"] :is(button, input, select)`);
      if (control) {
        control.scrollIntoView({ block: "center" });
        control.focus();
        const row = control.closest(".setting");
        row?.classList.add("search-flash");
        setTimeout(() => row?.classList.remove("search-flash"), 1400);
        return;
      }
    }
    if (tries++ < 20) requestAnimationFrame(attempt);
  };
  requestAnimationFrame(attempt);
}
