// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings (issue #96, #93, #745): a panel of the dock ("settings"), closed by default, that
// opens floating over the window (the gear in the title bar, Ctrl+,) and can be docked like
// any panel. On the start page, where the dock is out of sight, the same view opens as a
// dialog. The topics are at the left (a list at the top in a narrow panel), a search over all
// settings and shortcuts above them (widgets/topics.tsx, like Page and style).
//
// The settings, their groups and topics are app/settings.json and app/settings.ts; a group with
// more than settings (the downloads, the shortcuts, ...) has it in `EXTRA`.

import "./settings.css";
import { createMemo, For, type JSX, Match, onCleanup, Show, Switch } from "solid-js";
import { render } from "solid-js/web";
import { hasDownloadOffers, InstrumentDownloads } from "../downloads";
import {
  groupShown,
  type LanguageSetting,
  searchSettings,
  SETTING_GROUPS,
  SETTING_TOPICS,
  type SettingDefinition,
  type SettingGroup,
  SETTINGS,
  setSetting,
  setSettingsQuery,
  setSettingsTopic,
  settingShown,
  settingsQuery,
  settingsRoots,
  settingsTopic,
  settingValue,
  showGroupWhen,
} from "../app/settings";
import { Icon } from "../icon";
import { hasUpdates, UpdatePanel } from "../updates";
import { m, runningLanguage, systemLanguage } from "../i18n";
import { findCommands, ShortcutEditor } from "../shortcut-editor";
import type { PanelDefinition } from "../shell/registry";
import { shortcutLabel } from "../shortcuts";
import { ACCENT_PRESETS, type Accent, type AccentPreset, DEFAULT_ACCENT, isPreset, oklchHex } from "../theme";
import { InputExtra, OutputExtra } from "./audio";
import { TopicPanel } from "../widgets/topics";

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
          class="style-switch"
          id={controlId}
          aria-describedby={def.description ? `setting-hint-${def.id}` : undefined}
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

// ---- The groups -------------------------------------------------------------------------------

showGroupWhen("updates", hasUpdates); // Only where the host updates itself (not in a browser, #252).
showGroupWhen("instruments", hasDownloadOffers); // Only where there are any (not on macOS, #383).

/** What a group shows below its settings. */
const EXTRA: Partial<Record<SettingGroup, () => JSX.Element>> = {
  updates: () => <UpdatePanel />,
  output: () => <OutputExtra />,
  input: () => <InputExtra />,
  instruments: () => <InstrumentDownloads />,
  shortcuts: () => <ShortcutEditor />,
};

interface ShownGroup {
  id: SettingGroup;
  title: string;
  settings: SettingDefinition[];
  /** Also what `EXTRA` has (not when the search found only some of the settings). */
  whole: boolean;
  /** Only the shortcuts with this in their name or keys. */
  commands?: string;
}

const settingsOf = (group: SettingGroup) => SETTINGS.filter((s) => s.group === group && settingShown(s));

function groupsOfTopic(topic: string): ShownGroup[] {
  return SETTING_GROUPS.filter((g) => g.topic === topic && groupShown(g.id)).map((g) => ({
    id: g.id,
    title: g.title(),
    settings: settingsOf(g.id),
    whole: true,
  }));
}

function groupsFound(query: string): ShownGroup[] {
  const found = searchSettings(query);
  return SETTING_GROUPS.flatMap((g): ShownGroup[] => {
    const settings = found.get(g.id);
    const topic = SETTING_TOPICS.find((t) => t.id === g.topic)?.title() ?? "";
    const title = `${topic} › ${g.title()}`;
    if (settings) return [{ id: g.id, title, settings: settings === "all" ? settingsOf(g.id) : settings, whole: settings === "all" }];
    if (g.id === "shortcuts" && findCommands(query).length > 0) return [{ id: g.id, title, settings: [], whole: false, commands: query }];
    return [];
  });
}

/** The settings, as the panel and the dialog show them. */
export function SettingsView(): JSX.Element {
  // A child's `ref` comes after this component's onMount, so the root is registered there.
  let root: HTMLDivElement | undefined;
  onCleanup(() => root && settingsRoots.delete(root));
  const topics = () => SETTING_TOPICS.filter((t) => SETTING_GROUPS.some((g) => g.topic === t.id && groupShown(g.id)));
  const query = () => settingsQuery().trim();
  const groups = createMemo(() => (query() ? groupsFound(query()) : groupsOfTopic(settingsTopic())));
  return (
    <TopicPanel
      class="settings"
      ref={(element) => {
        root = element;
        settingsRoots.add(element);
      }}
      topics={topics()}
      topic={settingsTopic()}
      onTopic={setSettingsTopic}
      query={settingsQuery()}
      onQuery={setSettingsQuery}
      listLabel={m.settingsTopics()}
      searchLabel={m.settingsSearch()}
    >
      <p class="pending" role="status">
        {query() && groups().length === 0 ? m.settingsNothingFound({ query: query() }) : ""}
      </p>
      <For each={groups()}>
        {(group) => (
          <section class="settings-section" data-section={group.id} aria-labelledby={`settings-${group.id}`}>
            <h3 id={`settings-${group.id}`}>{group.title}</h3>
            <For each={group.settings}>{(def) => <SettingRow def={def} />}</For>
            <Show when={group.whole}>{EXTRA[group.id]?.()}</Show>
            <Show when={group.commands}>{(text) => <ShortcutEditor only={text()} />}</Show>
          </section>
        )}
      </For>
    </TopicPanel>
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
  float: { width: 760, height: 640 },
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
  element.querySelector<HTMLElement>(".style-search input")?.focus();
  onChange();
}
