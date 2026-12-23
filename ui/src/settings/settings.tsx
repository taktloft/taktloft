// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings (issue #96, #93): a panel of the dock ("settings"), closed by default, that
// opens floating over the window (the gear in the title bar, Ctrl+,) and can be docked like
// any panel. On the start page, where the dock is out of sight, the same view opens as a
// dialog. Sections: General (the language), Appearance (theme, accent colour, sizes),
// Playback (metronome volume, count-in, speed), Free instruments (downloads.tsx: Surge XT
// installed or not, Download and Remove), Updates (updates.tsx; only in the desktop app) and
// Keyboard shortcuts (shortcut-editor.tsx).
//
// Every setting is one entry of `SETTINGS`: id, section, label and description (message
// functions), type, default, how it is stored and how it is applied. The list is exported so
// a search over every setting and command can enumerate it; `focusSetting(id)` opens the
// settings at a setting's control. All settings are remembered in localStorage (in the
// desktop app too: it is the webview's storage), under the keys the app used before.

import "./settings.css";
import { For, type JSX, Match, onCleanup, onMount, Show, Switch } from "solid-js";
import { render } from "solid-js/web";
import { hasDownloadOffers, InstrumentDownloads } from "../downloads";
import {
  SETTING_SECTIONS,
  type LanguageSetting,
  type SettingDefinition,
  SETTINGS,
  settingsRoots,
  setSetting,
  settingValue,
} from "../app/settings";
import { CURSOR_FIELDS, SELECTION_FIELDS, type StatusFieldDefinition } from "../app/statusbar";
import { Icon } from "../icon";
import { hasUpdates, UpdatePanel } from "../updates";
import { m, runningLanguage, systemLanguage } from "../i18n";
import { ShortcutEditor } from "../shortcut-editor";
import type { PanelDefinition } from "../shell/registry";
import { shortcutLabel } from "../shortcuts";
import { ACCENT_PRESETS, type Accent, type AccentPreset, DEFAULT_ACCENT, isPreset, oklchHex } from "../theme";

// ---- The view ---------------------------------------------------------------------------------

const PRESET_NAMES: Record<AccentPreset, () => string> = {
  red: () => m.accentRed(),
  green: () => m.accentGreen(),
  blue: () => m.accentBlue(),
  purple: () => m.accentPurple(),
};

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
            data-setting-control={accent() === preset || (!isPreset(accent()) && preset === DEFAULT_ACCENT) ? props.def.id : undefined}
            aria-checked={accent() === preset}
            tabindex={accent() === preset || (!isPreset(accent()) && preset === DEFAULT_ACCENT) ? 0 : -1}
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

/** The status bar (#723): the tips, then the overview's fields in two columns. */
function StatusBarSettings(): JSX.Element {
  const row = (id: string) => <SettingRow def={SETTINGS.find((s) => s.id === id)!} />;
  const column = (title: string, fields: readonly StatusFieldDefinition[]) => (
    <div class="setting-column" role="group" aria-label={title}>
      <h3>{title}</h3>
      <For each={fields}>{(field) => row(field.setting)}</For>
    </div>
  );
  return (
    <>
      {row("statusTips")}
      <p class="setting-subheading">{m.settingsStatusFields()}</p>
      <div class="setting-columns">
        {column(m.statusGroupCursor(), CURSOR_FIELDS)}
        {column(m.statusGroupSelection(), SELECTION_FIELDS)}
      </div>
    </>
  );
}

/** The settings, as the panel and the dialog show them. */
export function SettingsView(): JSX.Element {
  let root!: HTMLDivElement;
  onMount(() => settingsRoots.add(root));
  onCleanup(() => settingsRoots.delete(root));
  return (
    <div class="settings" ref={root}>
      <For each={SETTING_SECTIONS}>
        {(section) => (
          // Free instruments to download (#383): only where there are any (not on macOS).
          // Updates (#252): only where the host updates itself (not in a browser).
          <Show when={(section.id !== "instruments" || hasDownloadOffers()) && (section.id !== "updates" || hasUpdates())}>
            <section class="settings-section" data-section={section.id} aria-labelledby={`settings-${section.id}`}>
              <h2 id={`settings-${section.id}`}>{section.title()}</h2>
              <Switch fallback={<For each={SETTINGS.filter((s) => s.section === section.id)}>{(def) => <SettingRow def={def} />}</For>}>
                <Match when={section.id === "statusbar"}>
                  <StatusBarSettings />
                </Match>
                <Match when={section.id === "shortcuts"}>
                  <ShortcutEditor />
                </Match>
                <Match when={section.id === "instruments"}>
                  <InstrumentDownloads />
                </Match>
                <Match when={section.id === "updates"}>
                  <For each={SETTINGS.filter((s) => s.section === section.id)}>{(def) => <SettingRow def={def} />}</For>
                  <UpdatePanel />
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
