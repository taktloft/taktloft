// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Two layouts of the window (owner, 2026-11-20; "Studio" renamed Desk, 2026-12-12, #537): Desk, the
// full workspace with the rail and every panel, for writing and editing, and Focus, for practising and basic editing: the score fills the window, the
// transport keeps what practising needs (play, loop, click, count-in, speed), and two small
// floating bars offer the rest: the tracks to show, and the common note values and techniques
// (More… opens the Edit panel's Note tab over the score).
// Switch with the title bar's switch, the View menu or F7; Taktloft remembers the choice.
// Showing a panel (its key, the View menu) goes back to the Desk, so nothing is ever out of reach.
// The switch also shows Studio, disabled: the name is kept for the recording mode that comes with
// audio recorded per track (#280). It is not a LayoutMode until that mode exists.

import { createSignal, For, type JSX, onCleanup, Show } from "solid-js";
import type { AppStore } from "./app/store";
import { Icon } from "./icon";
import { m } from "./i18n";
import { NoteTab } from "./inspector/note-tab";
import { focusItems, PaletteButtons } from "./widgets/edit-tiles";
import { PaletteButton } from "./widgets/palette";
import { matchesCommand, shortcutLabel } from "./shortcuts";
import type { Dock } from "./shell/dock";
import type { LayoutControl, LayoutMode } from "./shell/layoutmode";

function load(): LayoutMode {
  try {
    return localStorage.getItem("layoutMode") === "focus" ? "focus" : "desk"; // "studio" (before #537) opens the Desk
  } catch {
    return "desk";
  }
}

/** Applies the remembered layout and returns the control the switch and the keys use.
 *  `resize` is called after every change (the score's size changes). */
export function installLayoutMode(dock: Dock, resize: () => void): LayoutControl {
  const [mode, setMode] = createSignal<LayoutMode>(load());
  const apply = () => {
    document.body.dataset.layout = mode();
    dock.setFocusLayout(mode() === "focus");
    // The panels' groups change size a frame later.
    requestAnimationFrame(resize);
  };
  const control: LayoutControl = {
    mode,
    set(next) {
      if (next === mode()) return;
      setMode(next);
      try {
        localStorage.setItem("layoutMode", next);
      } catch {
        // Only a preference.
      }
      apply();
    },
    toggle: () => control.set(mode() === "focus" ? "desk" : "focus"),
  };
  dock.onLeaveFocus(() => control.set("desk"));
  apply();
  window.addEventListener("keydown", (event) => {
    if (document.body.dataset.landing === "true") return;
    if (!matchesCommand(event, "focusLayout")) return;
    event.preventDefault();
    control.toggle();
  });
  return control;
}

/** Focus | Desk | Studio (disabled, for later), in the title bar. */
export function LayoutSwitch(props: { layout: LayoutControl; onChange?: () => void }) {
  const option = (value: LayoutMode, label: string, tooltip: string): JSX.Element => (
    <button
      type="button"
      role="radio"
      data-layout={value}
      aria-checked={props.layout.mode() === value}
      tabindex={props.layout.mode() === value ? 0 : -1}
      title={shortcutLabel("focusLayout") ? `${tooltip} (${shortcutLabel("focusLayout")})` : tooltip}
      onClick={() => {
        props.layout.set(value);
        props.onChange?.();
      }}
    >
      {label}
    </button>
  );
  return (
    <div
      class="segmented"
      role="radiogroup"
      aria-label={m.layoutSwitch()}
      onKeyDown={(event) => {
        if (!["ArrowLeft", "ArrowRight"].includes(event.key)) return;
        event.preventDefault();
        props.layout.toggle();
        queueMicrotask(() =>
          (event.currentTarget as HTMLElement).querySelector<HTMLElement>('[aria-checked="true"]')?.focus(),
        );
      }}
    >
      {option("focus", m.layoutFocus(), m.layoutFocusTooltip())}
      {option("desk", m.layoutDesk(), m.layoutDeskTooltip())}
      {/* Reserved for the recording mode (#280): shown, but nothing to switch to yet. aria-disabled
          instead of disabled, so the tooltip with the hint still shows. */}
      <button
        type="button"
        role="radio"
        data-layout="studio"
        aria-checked="false"
        aria-disabled="true"
        tabindex={-1}
        title={m.layoutStudioTooltip()}
      >
        {m.layoutStudio()}
      </button>
    </div>
  );
}

/** The floating bars of the focus layout, over the score. */
export function FocusTools(props: { app: AppStore; layout: LayoutControl }) {
  const app = props.app;
  const tracks = () => app.state.song.tracks;
  const allShown = () => tracks().every((t) => t.shown);
  const showOnly = (index: number) => void app.actions.showTracks([index]).then(() => app.actions.focusScore());
  const groups = focusItems();
  // Keep the score's keys working: a click on a bar's button must not keep the focus there.
  const backToScore = () => requestAnimationFrame(() => app.actions.focusScore());
  const [collapsed, setCollapsed] = createSignal(false);
  // More… on the edit bar: the Edit panel's Note tab as a popover (issue #99).
  const [popover, setPopover] = createSignal(false);
  const narrow = window.matchMedia("(max-width: 720px)");
  const follow = () => setCollapsed(narrow.matches);
  follow();
  narrow.addEventListener("change", follow);
  onCleanup(() => narrow.removeEventListener("change", follow));

  return (
    <Show when={props.layout.mode() === "focus"}>
      <div class="focus-float focus-tracks" role="group" aria-label={m.focusTracks()}>
        <h2>{m.focusTracks()}</h2>
        <ul>
          <li>
            <button
              type="button"
              class="focus-track"
              aria-pressed={allShown()}
              onClick={() => void app.actions.showTracks(null).then(() => app.actions.focusScore())}
            >
              <Icon name="eye" />
              <span>{m.focusAllTracks()}</span>
            </button>
          </li>
          <For each={tracks()}>
            {(track, index) => (
              <li>
                <button
                  type="button"
                  class="focus-track"
                  aria-pressed={!allShown() && track.shown}
                  title={m.focusShowOnly({ track: track.name })}
                  onClick={() => showOnly(index())}
                >
                  <Icon name={track.instrument === 1 ? "drum" : "guitar"} />
                  <span>{track.name}</span>
                </button>
              </li>
            )}
          </For>
        </ul>
      </div>
      <Show when={!collapsed()}>
        <div
          class="focus-float focus-edit"
          role="group"
          aria-label={m.focusEditBar()}
          // A click keeps the focus (and so the keys) in the score.
          onMouseDown={(event) => event.preventDefault()}
          onClick={backToScore}
        >
          <For each={groups}>
            {(items, at) => (
              <>
                <Show when={at() > 0}>
                  <span class="focus-separator" aria-hidden="true" />
                </Show>
                <PaletteButtons items={items} />
              </>
            )}
          </For>
          <span class="focus-separator" aria-hidden="true" />
          <PaletteButton
            label={() => m.focusMoreTooltip()}
            text={() => m.paletteShortMore()}
            expanded={popover}
            onPress={() => setPopover(!popover())}
          />
        </div>
        <Show when={popover()}>
          <div
            class="focus-float focus-note"
            role="dialog"
            aria-label={m.editTabNote()}
            ref={(element) => queueMicrotask(() => element.querySelector<HTMLElement>("[role=toolbar]")?.focus())}
            onKeyDown={(event) => {
              if (event.key !== "Escape" || (event.target as Element).matches("input, select, textarea")) return;
              event.preventDefault();
              event.stopPropagation();
              setPopover(false);
              app.actions.focusScore();
            }}
          >
            <div class="focus-note-head">
              <h2>{m.editTabNote()}</h2>
              <button type="button" class="focus-note-close" aria-label={m.dismiss()} title={m.dismiss()} onClick={() => {
                setPopover(false);
                app.actions.focusScore();
              }}>
                <Icon name="x" />
              </button>
            </div>
            <NoteTab app={app} />
          </div>
        </Show>
      </Show>
    </Show>
  );
}
