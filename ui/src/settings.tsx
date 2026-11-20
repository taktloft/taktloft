// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings popover (plan §1, complaint 3): the accent colour, the size of the interface and
// the zoom a song opens with. All are remembered in localStorage.

import { createSignal, For, onCleanup, Show } from "solid-js";
import { Icon } from "./icon";
import { m } from "./i18n";
import { ACCENT_PRESETS, type Accent, type AccentPreset, isPreset, loadAccent, oklchHex } from "./theme";

/** The interface sizes on offer, in percent. */
export const UI_SIZES = [90, 100, 110, 125, 150, 175, 200];
/** The score sizes a song can open with, in percent. */
export const SCORE_SIZES = [50, 75, 100, 125, 150, 200, 250, 300];

function read(key: string, allowed: number[], fallback: number): number {
  try {
    const value = Number(localStorage.getItem(key));
    return allowed.includes(value) ? value : fallback;
  } catch {
    return fallback;
  }
}

function write(key: string, value: number): void {
  try {
    localStorage.setItem(key, String(value));
  } catch {
    // Only a preference.
  }
}

export const loadUiSize = () => read("uiSize", UI_SIZES, 100);
export const loadScoreSize = () => read("scoreSize", SCORE_SIZES, 100);

/** Scales the interface around the score: the toolbar, the track panel, the messages and the
 * status bar (CSS `zoom` on those; the canvas keeps its own pixel grid, so hit-testing needs
 * no correction). `--ui-zoom` tells code that positions fixed elements. */
export function applyUiSize(percent: number): void {
  document.documentElement.style.setProperty("--ui-zoom", String(percent / 100));
}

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

export interface SettingsProps {
  /** Called with the new accent colour; the caller saves and applies it. */
  onAccent: (accent: Accent) => void;
  /** Called with the new interface size (percent) after it was saved. */
  onUiSize: (percent: number) => void;
  /** Called with the new default score size (percent) after it was saved. */
  onScoreSize: (percent: number) => void;
}

export function SettingsButton(props: SettingsProps) {
  const [open, setOpen] = createSignal(false);
  const [uiSize, setUiSize] = createSignal(loadUiSize());
  const [scoreSize, setScoreSize] = createSignal(loadScoreSize());
  const [accent, setAccent] = createSignal<Accent>(loadAccent());
  const chooseAccent = (value: Accent) => {
    setAccent(value);
    props.onAccent(value);
  };
  const [position, setPosition] = createSignal({ right: 0, top: 0 });
  let button!: HTMLButtonElement;
  let panel: HTMLDivElement | undefined;

  function show(): void {
    // Fixed position: the toolbar clips what overflows it. The toolbar is zoomed, and the
    // coordinates of a fixed child are in its units.
    const zoom = uiSize() / 100;
    const rect = button.getBoundingClientRect();
    setPosition({ right: Math.max(0, window.innerWidth - rect.right) / zoom, top: (rect.bottom + 2) / zoom });
    setOpen(true);
    queueMicrotask(() => panel?.querySelector<HTMLElement>('[role="radio"][aria-checked="true"], select')?.focus());
  }

  function close(focusButton: boolean): void {
    setOpen(false);
    if (focusButton) button.focus();
  }

  const outside = (event: MouseEvent) => {
    if (open() && !panel?.contains(event.target as Node) && !button.contains(event.target as Node)) close(false);
  };
  document.addEventListener("mousedown", outside);
  onCleanup(() => document.removeEventListener("mousedown", outside));

  function keydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      close(true);
      event.preventDefault();
    } else if (event.key === "Tab") {
      // Tab cycles inside the popover: it is small and modal in spirit.
      const fields = [...(panel?.querySelectorAll<HTMLElement>('select, input, [role="radio"][aria-checked="true"]') ?? [])];
      const at = fields.indexOf(document.activeElement as HTMLElement);
      fields[(at + (event.shiftKey ? -1 : 1) + fields.length) % fields.length]?.focus();
      event.preventDefault();
    }
    event.stopPropagation();
  }

  return (
    <>
      <button
        type="button"
        id="settings"
        ref={button}
        title={m.settingsTooltip()}
        aria-label={m.settings()}
        aria-haspopup="dialog"
        aria-expanded={open()}
        onClick={() => (open() ? close(false) : show())}
      >
        <Icon name="settings" />
      </button>
      <Show when={open()}>
        <div
          ref={panel}
          id="settings-panel"
          role="dialog"
          aria-label={m.settings()}
          style={{ right: `${position().right}px`, top: `${position().top}px` }}
          onKeyDown={keydown}
        >
          <div class="settings-row accent-row">
            <span id="accent-label">{m.settingsAccent()}</span>
            <div
              class="accent-swatches"
              role="radiogroup"
              aria-labelledby="accent-label"
              onKeyDown={(event) => {
                // The arrow keys move between the swatches, as in any radio group.
                if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
                const names = Object.keys(ACCENT_PRESETS) as AccentPreset[];
                const at = names.indexOf(accent() as AccentPreset);
                const step = event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 1;
                const next = names[(Math.max(at, 0) + step + names.length) % names.length];
                chooseAccent(next);
                queueMicrotask(() => panel?.querySelector<HTMLElement>(`[data-accent="${next}"]`)?.focus());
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
                    aria-checked={accent() === preset}
                    tabindex={accent() === preset ? 0 : -1}
                    aria-label={PRESET_NAMES[preset]()}
                    title={PRESET_NAMES[preset]()}
                    style={{ background: swatch(preset) }}
                    onClick={() => chooseAccent(preset)}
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
                  onInput={(e) => chooseAccent(e.currentTarget.value as Accent)}
                />
              </label>
            </div>
          </div>
          <p>{m.settingsAccentHint()}</p>
          <label>
            <span>{m.settingsUiSize()}</span>
            <select
              id="ui-size"
              onChange={(e) => {
                const value = Number(e.currentTarget.value);
                setUiSize(value);
                write("uiSize", value);
                props.onUiSize(value);
              }}
            >
              <For each={UI_SIZES}>
                {(percent) => (
                  <option value={percent} selected={percent === uiSize()}>
                    {percent} %
                  </option>
                )}
              </For>
            </select>
          </label>
          <label>
            <span>{m.settingsScoreSize()}</span>
            <select
              id="score-size"
              onChange={(e) => {
                const value = Number(e.currentTarget.value);
                setScoreSize(value);
                write("scoreSize", value);
                props.onScoreSize(value);
              }}
            >
              <For each={SCORE_SIZES}>
                {(percent) => (
                  <option value={percent} selected={percent === scoreSize()}>
                    {percent} %
                  </option>
                )}
              </For>
            </select>
          </label>
          <p>{m.settingsHint()}</p>
        </div>
      </Show>
    </>
  );
}
