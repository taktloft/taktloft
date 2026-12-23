// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings' state (issue #96, #93): every setting is one entry of `SETTINGS`: id, section,
// label and description (message functions), type, default, how it is stored and how it is
// applied. The list is exported so a search over every setting and command can enumerate it;
// `focusSetting(id)` opens the settings at a setting's control. All settings are remembered in
// localStorage (in the desktop app too: it is the webview's storage), under the keys the app
// used before. The panel that shows them is settings/settings.tsx; the state is here, below
// the shell and the panels, because the View menu, the layouts, the search and the track
// headers read it too (#377).

import { createSignal } from "solid-js";
import { languageSetting, m, systemLanguage } from "../i18n";
import { shortcutLabel } from "../shortcuts";
import { type Accent, DEFAULT_ACCENT, loadAccent, saveAccent } from "../theme";
import { CURSOR_FIELDS, SELECTION_FIELDS } from "./statusbar";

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
/** The playback speeds of the transport bar, in percent. */
export const SPEEDS = [25, 50, 75, 90, 100, 110, 125, 150];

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

export type SettingSection = "general" | "appearance" | "statusbar" | "playback" | "instruments" | "updates" | "shortcuts";

export const SETTING_SECTIONS: ReadonlyArray<{ id: SettingSection; title: () => string }> = [
  { id: "general", title: () => m.settingsGeneral() },
  { id: "appearance", title: () => m.settingsAppearance() },
  { id: "statusbar", title: () => m.settingsStatusBar() },
  { id: "playback", title: () => m.settingsPlayback() },
  { id: "instruments", title: () => m.settingsInstruments() },
  { id: "updates", title: () => m.settingsUpdates() },
  { id: "shortcuts", title: () => m.settingsShortcuts() },
];

export type ThemeSetting = "system" | "light" | "dark" | "paper";
export type LanguageSetting = "system" | "en" | "de";

interface Option<T> {
  value: T;
  label: () => string;
}

interface Base<T> {
  id: string;
  section: SettingSection;
  label: () => string;
  description?: () => string;
  default: T;
  /** The stored value (the default if none or not usable). */
  load: () => T;
  save: (value: T) => void;
}

export type SettingDefinition =
  | (Base<string> & { type: "choice"; options: () => Option<string>[] })
  | (Base<number> & { type: "number"; options: () => Option<number>[] })
  | (Base<number> & { type: "range"; min: number; max: number; step: number; text: (value: number) => string })
  | (Base<boolean> & { type: "toggle" })
  | (Base<Accent> & { type: "accent" });

const percent = (n: number) => `${n} %`;
const languageName = (code: "en" | "de") => (code === "de" ? m.languageGerman() : m.languageEnglish());

/** Every setting, in the order the panel shows them. */
export const SETTINGS: readonly SettingDefinition[] = [
  {
    id: "language",
    section: "general",
    type: "choice",
    label: () => m.settingsLanguage(),
    description: () => m.settingsLanguageHint(),
    default: "system",
    options: () => [
      { value: "system", label: () => m.languageSystem({ language: languageName(systemLanguage()) }) },
      { value: "en", label: () => m.languageEnglish() },
      { value: "de", label: () => m.languageGerman() },
    ],
    load: () => languageSetting(),
    save: (value) => store("language", value === "system" ? null : value),
  },
  {
    id: "theme",
    section: "appearance",
    type: "choice",
    label: () => m.settingsTheme(),
    default: "system",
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
  {
    id: "accent",
    section: "appearance",
    type: "accent",
    label: () => m.settingsAccent(),
    description: () => m.settingsAccentHint(),
    default: DEFAULT_ACCENT,
    load: loadAccent,
    save: saveAccent,
  },
  {
    id: "uiSize",
    section: "appearance",
    type: "number",
    label: () => m.settingsUiSize(),
    description: () => m.settingsUiSizeHint(),
    default: 100,
    options: () => withCurrent(UI_SIZES, loadUiSize()),
    load: loadUiSize,
    save: (value) => store("uiSize", String(value)),
  },
  {
    id: "scoreSize",
    section: "appearance",
    type: "number",
    label: () => m.settingsScoreSize(),
    description: () => m.settingsHint({ key: shortcutLabel("zoomReset") || m.shortcutNone() }),
    default: 100,
    options: () => withCurrent(SCORE_SIZES, loadScoreSize()),
    load: loadScoreSize,
    save: saveScoreSize,
  },
  {
    id: "trackHeaders",
    section: "appearance",
    type: "toggle",
    label: () => m.settingsTrackHeaders(),
    description: () => m.settingsTrackHeadersHint(),
    default: true,
    load: () => stored("trackHeaders") !== "false",
    save: (value) => store("trackHeaders", value ? null : "false"),
  },
  {
    id: "statusTips",
    section: "statusbar",
    type: "toggle",
    label: () => m.settingsStatusTips(),
    description: () => m.settingsStatusTipsHint(),
    default: true,
    load: () => stored("statusTips") !== "false",
    save: (value) => store("statusTips", value ? null : "false"),
  },
  // One checkbox per field of the status bar's overview (#723).
  ...[...CURSOR_FIELDS, ...SELECTION_FIELDS].map(
    (field): SettingDefinition => ({
      id: field.setting,
      section: "statusbar",
      type: "toggle",
      label: field.label,
      default: field.default,
      load: () => (stored(field.setting) === null ? field.default : stored(field.setting) === "true"),
      save: (value) => store(field.setting, value === field.default ? null : String(value)),
    }),
  ),
  {
    id: "metronomeVolume",
    section: "playback",
    type: "range",
    label: () => m.metronomeVolume(),
    default: 0,
    min: -60,
    max: 6,
    step: 1,
    text: (db) => `${db > 0 ? "+" : ""}${db} dB`,
    load: () => storedNumber("metronomeVolume", (n) => n >= -60 && n <= 6, 0),
    save: (value) => store("metronomeVolume", String(value)),
  },
  {
    id: "countIn",
    section: "playback",
    type: "toggle",
    label: () => m.settingsCountIn(),
    description: () => m.settingsPlaybackHint(),
    default: false,
    load: () => stored("countIn") === "true",
    save: (value) => store("countIn", value ? "true" : null),
  },
  {
    id: "speed",
    section: "playback",
    type: "number",
    label: () => m.settingsSpeed(),
    description: () => m.settingsPlaybackHint(),
    default: 100,
    options: () => SPEEDS.map((n) => ({ value: n, label: () => percent(n) })),
    load: () => storedNumber("speed", (n) => SPEEDS.includes(n), 100),
    save: (value) => store("speed", value === 100 ? null : String(value)),
  },
  {
    id: "checkUpdates",
    section: "updates",
    type: "toggle",
    label: () => m.settingsCheckUpdates(),
    description: () => m.settingsCheckUpdatesHint(),
    default: true,
    load: () => stored("checkUpdates") !== "false",
    save: (value) => store("checkUpdates", value ? null : "false"),
  },
  {
    // Official releases only, or the releases with a hyphen in the tag too (#252).
    id: "prereleases",
    section: "updates",
    type: "toggle",
    label: () => m.settingsPrereleases(),
    description: () => m.settingsPrereleasesHint(),
    default: false,
    load: () => stored("prereleases") === "true",
    save: (value) => store("prereleases", value ? "true" : null),
  },
];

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

// ---- Opening the settings ---------------------------------------------------------------------

let opener: (() => void) | null = null;

/** How `focusSetting` shows the settings (main.ts: the dock panel, or the dialog). */
export function setSettingsOpener(fn: () => void): void {
  opener = fn;
}

/** The documents the settings view is shown in now (the main window, a pop-out). */
export const settingsRoots = new Set<HTMLElement>();

/** Opens the settings and moves the focus to a setting's control (a setting id of `SETTINGS`,
 *  or "shortcuts" for the shortcut editor's search). */
export function focusSetting(id: string): void {
  opener?.();
  let tries = 0;
  const attempt = () => {
    for (const root of settingsRoots) {
      const control = root.querySelector<HTMLElement>(`[data-setting-control="${CSS.escape(id)}"]`);
      if (control) {
        control.scrollIntoView({ block: "center" });
        control.focus();
        return;
      }
    }
    if (tries++ < 20) requestAnimationFrame(attempt);
  };
  requestAnimationFrame(attempt);
}
