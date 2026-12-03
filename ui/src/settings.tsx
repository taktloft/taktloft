// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings (issue #96, #93): a panel of the dock ("settings"), closed by default, that
// opens floating over the window (the gear in the title bar, Ctrl+,) and can be docked like
// any panel. On the start page, where the dock is out of sight, the same view opens as a
// dialog. Sections: General (the language), Appearance (theme, accent colour, sizes),
// Playback (metronome volume, count-in, speed), Free instruments (downloads.tsx: Surge XT
// installed or not, Download and Remove) and Keyboard shortcuts (shortcut-editor.tsx).
//
// Every setting is one entry of `SETTINGS`: id, section, label and description (message
// functions), type, default, how it is stored and how it is applied. The list is exported so
// a search over every setting and command can enumerate it; `focusSetting(id)` opens the
// settings at a setting's control. All settings are remembered in localStorage (in the
// desktop app too: it is the webview's storage), under the keys the app used before.

import "./settings.css";
import { createSignal, For, type JSX, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { render } from "solid-js/web";
import { hasDownloadOffers, InstrumentDownloads } from "./downloads";
import { Icon } from "./icon";
import { languageSetting, m, runningLanguage, systemLanguage } from "./i18n";
import { ShortcutEditor } from "./shortcut-editor";
import type { PanelDefinition } from "./shell/registry";
import { shortcutLabel } from "./shortcuts";
import { ACCENT_PRESETS, type Accent, type AccentPreset, isPreset, loadAccent, oklchHex, saveAccent } from "./theme";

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

export type SettingSection = "general" | "appearance" | "playback" | "instruments" | "shortcuts";

export const SETTING_SECTIONS: ReadonlyArray<{ id: SettingSection; title: () => string }> = [
  { id: "general", title: () => m.settingsGeneral() },
  { id: "appearance", title: () => m.settingsAppearance() },
  { id: "playback", title: () => m.settingsPlayback() },
  { id: "instruments", title: () => m.settingsInstruments() },
  { id: "shortcuts", title: () => m.settingsShortcuts() },
];

export type ThemeSetting = "system" | "light" | "dark";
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

const PRESET_NAMES: Record<AccentPreset, () => string> = {
  red: () => m.accentRed(),
  green: () => m.accentGreen(),
  blue: () => m.accentBlue(),
  purple: () => m.accentPurple(),
};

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
    ],
    load: () => {
      const value = stored("theme");
      return value === "light" || value === "dark" ? value : "system";
    },
    save: (value) => store("theme", value === "system" ? null : value),
  },
  {
    id: "accent",
    section: "appearance",
    type: "accent",
    label: () => m.settingsAccent(),
    description: () => m.settingsAccentHint(),
    default: "blue",
    load: loadAccent,
    save: saveAccent,
  },
  {
    id: "uiSize",
    section: "appearance",
    type: "number",
    label: () => m.settingsUiSize(),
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
const roots = new Set<HTMLElement>();

/** Opens the settings and moves the focus to a setting's control (a setting id of `SETTINGS`,
 *  or "shortcuts" for the shortcut editor's search). */
export function focusSetting(id: string): void {
  opener?.();
  let tries = 0;
  const attempt = () => {
    for (const root of roots) {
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

// ---- The view ---------------------------------------------------------------------------------

/** The swatch colour of a preset: its own colour, as the user sees it in the dark theme. */
function swatch(preset: AccentPreset): string {
  const { l, c, h } = ACCENT_PRESETS[preset];
  return oklchHex(Math.max(l, 0.54), c, h);
}

function AccentControl(props: { def: SettingDefinition & { type: "accent" } }): JSX.Element {
  const accent = () => settingValue<Accent>("accent");
  const choose = (value: Accent) => setSetting("accent", value);
  let group!: HTMLDivElement;
  return (
    <div
      ref={group}
      class="accent-swatches"
      role="radiogroup"
      aria-labelledby="setting-label-accent"
      onKeyDown={(event) => {
        // The arrow keys move between the swatches, as in any radio group.
        if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
        const names = Object.keys(ACCENT_PRESETS) as AccentPreset[];
        const at = names.indexOf(accent() as AccentPreset);
        const step = event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 1;
        const next = names[(Math.max(at, 0) + step + names.length) % names.length];
        choose(next);
        queueMicrotask(() => group.querySelector<HTMLElement>(`[data-accent="${next}"]`)?.focus());
        event.preventDefault();
        event.stopPropagation();
      }}
    >
      <For each={Object.keys(ACCENT_PRESETS) as AccentPreset[]}>
        {(preset) => (
          <button
            type="button"
            role="radio"
            class="accent-swatch"
            data-accent={preset}
            data-setting-control={accent() === preset || (!isPreset(accent()) && preset === "blue") ? props.def.id : undefined}
            aria-checked={accent() === preset}
            tabindex={accent() === preset || (!isPreset(accent()) && preset === "blue") ? 0 : -1}
            aria-label={PRESET_NAMES[preset]()}
            title={PRESET_NAMES[preset]()}
            style={{ background: swatch(preset) }}
            onClick={() => choose(preset)}
          />
        )}
      </For>
      <label
        class="accent-swatch accent-custom"
        title={m.accentCustom()}
        data-checked={String(!isPreset(accent()))}
        style={isPreset(accent()) ? {} : { background: accent() }}
      >
        <input
          type="color"
          id="accent-picker"
          aria-label={m.accentCustom()}
          value={isPreset(accent()) ? swatch(accent() as AccentPreset) : accent()}
          onInput={(e) => choose(e.currentTarget.value as Accent)}
        />
      </label>
    </div>
  );
}

function SettingControl(props: { def: SettingDefinition }): JSX.Element {
  const def = props.def;
  const controlId = `setting-${def.id}`;
  return (
    <Switch>
      <Match when={def.type === "choice" && def}>
        {(d) => (
          <select
            id={controlId}
            data-setting-control={def.id}
            aria-describedby={def.description ? `setting-hint-${def.id}` : undefined}
            onChange={(e) => setSetting(def.id, e.currentTarget.value)}
          >
            <For each={d().options()}>
              {(option) => (
                <option value={option.value} selected={option.value === settingValue(def.id)}>
                  {option.label()}
                </option>
              )}
            </For>
          </select>
        )}
      </Match>
      <Match when={def.type === "number" && def}>
        {(d) => (
          <select
            id={controlId}
            data-setting-control={def.id}
            aria-describedby={def.description ? `setting-hint-${def.id}` : undefined}
            onChange={(e) => setSetting(def.id, Number(e.currentTarget.value))}
          >
            <For each={d().options()}>
              {(option) => (
                <option value={option.value} selected={option.value === settingValue(def.id)}>
                  {option.label()}
                </option>
              )}
            </For>
          </select>
        )}
      </Match>
      <Match when={def.type === "range" && def}>
        {(d) => (
          <span class="setting-range">
            <input
              type="range"
              id={controlId}
              data-setting-control={def.id}
              min={d().min}
              max={d().max}
              step={d().step}
              value={settingValue<number>(def.id)}
              aria-valuetext={d().text(settingValue<number>(def.id))}
              onInput={(e) => setSetting(def.id, Number(e.currentTarget.value))}
              onDblClick={() => setSetting(def.id, def.default)}
            />
            <output for={controlId}>{d().text(settingValue<number>(def.id))}</output>
          </span>
        )}
      </Match>
      <Match when={def.type === "toggle"}>
        <input
          type="checkbox"
          id={controlId}
          data-setting-control={def.id}
          checked={settingValue<boolean>(def.id)}
          onChange={(e) => setSetting(def.id, e.currentTarget.checked)}
        />
      </Match>
      <Match when={def.type === "accent" && def}>{(d) => <AccentControl def={d()} />}</Match>
    </Switch>
  );
}

/** The language the setting asks for. Paraglide's messages don't re-render, so a change
 *  applies when the interface reloads (the songs stay open in the engine). */
function wantedLanguage(): "en" | "de" {
  const setting = settingValue<LanguageSetting>("language");
  return setting === "system" ? systemLanguage() : setting;
}

function SettingRow(props: { def: SettingDefinition }): JSX.Element {
  const def = props.def;
  const wide = def.type === "accent";
  return (
    <div class="setting" classList={{ "setting-wide": wide, "setting-toggle": def.type === "toggle" }} data-setting={def.id}>
      <Show
        when={wide}
        fallback={
          <label for={`setting-${def.id}`} id={`setting-label-${def.id}`}>
            {def.label()}
          </label>
        }
      >
        <span id={`setting-label-${def.id}`}>{def.label()}</span>
      </Show>
      <SettingControl def={def} />
      <Show when={def.description}>
        <p class="setting-hint" id={`setting-hint-${def.id}`}>
          {def.description!()}
        </p>
      </Show>
      <Show when={def.id === "language" && wantedLanguage() !== runningLanguage()}>
        <div class="setting-apply" role="status">
          <p>{m.settingsLanguageReload()}</p>
          <button type="button" id="language-apply" onClick={() => location.reload()}>
            {m.settingsLanguageApply()}
          </button>
        </div>
      </Show>
    </div>
  );
}

/** The settings, as the panel and the dialog show them. */
export function SettingsView(): JSX.Element {
  let root!: HTMLDivElement;
  onMount(() => roots.add(root));
  onCleanup(() => roots.delete(root));
  return (
    <div class="settings" ref={root}>
      <For each={SETTING_SECTIONS}>
        {(section) => (
          // Free instruments to download (#383): only where there are any (not on macOS).
          <Show when={section.id !== "instruments" || hasDownloadOffers()}>
            <section class="settings-section" data-section={section.id} aria-labelledby={`settings-${section.id}`}>
              <h2 id={`settings-${section.id}`}>{section.title()}</h2>
              <Switch fallback={<For each={SETTINGS.filter((s) => s.section === section.id)}>{(def) => <SettingRow def={def} />}</For>}>
                <Match when={section.id === "shortcuts"}>
                  <ShortcutEditor />
                </Match>
                <Match when={section.id === "instruments"}>
                  <InstrumentDownloads />
                </Match>
              </Switch>
            </section>
          </Show>
        )}
      </For>
    </div>
  );
}

/** The gear in the title bar: shows or hides the settings. */
export function SettingsButton(props: { open: () => boolean; onToggle: () => void }): JSX.Element {
  return (
    <button
      type="button"
      id="settings"
      title={m.settingsTooltip({ key: shortcutLabel("panelSettings") || m.shortcutNone() })}
      aria-label={m.settings()}
      aria-expanded={props.open()}
      aria-controls="settings-view"
      onClick={() => props.onToggle()}
    >
      <Icon name="settings" />
    </button>
  );
}

/** The settings as a panel of the dock: floating over the window when first shown. */
export const settingsPanel: PanelDefinition = {
  id: "settings",
  title: () => m.settings(),
  defaultEdge: "right",
  order: 90,
  defaultSize: 380,
  minimumSize: 300,
  defaultVisible: false,
  shortcut: "panelSettings",
  global: true,
  rail: false,
  float: { width: 560, height: 640 },
  component: () => <SettingsView />,
};

// ---- The dialog (the start page) ---------------------------------------------------------------

let dialog: HTMLDialogElement | null = null;

export function settingsDialogOpen(): boolean {
  return dialog?.open ?? false;
}

/** The settings over the start page, where the dock is out of sight. */
export function toggleSettingsDialog(onChange: () => void): void {
  if (dialog) {
    dialog.close();
    return;
  }
  const element = document.createElement("dialog");
  element.id = "settings-dialog";
  element.setAttribute("aria-label", m.settings());
  document.body.append(element);
  const dispose = render(
    () => (
      <>
        <div class="settings-dialog-head">
          <h1>{m.settings()}</h1>
          <button type="button" class="icon-button" aria-label={m.settingsClose()} title={m.settingsClose()} onClick={() => element.close()}>
            <Icon name="x" />
          </button>
        </div>
        <SettingsView />
      </>
    ),
    element,
  );
  element.addEventListener("close", () => {
    dispose();
    element.remove();
    dialog = null;
    onChange();
  });
  dialog = element;
  element.showModal();
  element.querySelector<HTMLElement>("[data-setting-control]")?.focus();
  onChange();
}
