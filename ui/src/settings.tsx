// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings popover (plan §1, complaint 3): the size of the interface and the zoom a song
// opens with. Both are remembered in localStorage.

import { createSignal, For, onCleanup, Show } from "solid-js";
import { m } from "./i18n";

/** The settings popover keeps this far from the window's left edge, in pixels. */
const MARGIN = 4;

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

export interface SettingsProps {
  /** Called with the new interface size (percent) after it was saved. */
  onUiSize: (percent: number) => void;
  /** Called with the new default score size (percent) after it was saved. */
  onScoreSize: (percent: number) => void;
}

export function SettingsButton(props: SettingsProps) {
  const [open, setOpen] = createSignal(false);
  const [uiSize, setUiSize] = createSignal(loadUiSize());
  const [scoreSize, setScoreSize] = createSignal(loadScoreSize());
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
    // Right-aligned to the button it can stick out on the left when the toolbar wraps and
    // the button sits near the left edge: then it moves right until it fits.
    const box = panel?.getBoundingClientRect();
    if (box && box.left < MARGIN) {
      const right = Math.max(0, window.innerWidth - MARGIN - box.width);
      setPosition({ right: right / zoom, top: (rect.bottom + 2) / zoom });
    }
    panel?.querySelector<HTMLElement>("select")?.focus();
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
      const fields = [...(panel?.querySelectorAll<HTMLElement>("select") ?? [])];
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
        ⚙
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
