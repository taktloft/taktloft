// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The edit palette: a panel on the left, like Guitar Pro's. It is made of sections that the
// editor core registers (registry.ts); until then it says what will come. Every group is a
// toolbar: the arrow keys move between its buttons, Tab moves to the next group.
//
// What goes where (the groups, in this order):
//  - durations: note values, dots, tuplets, rests, ties;
//  - note: voices, articulations (accent, staccato, ...) and note effects' basics;
//  - effects: bend, slide, hammer-on, vibrato, palm mute, harmonics, ...;
//  - bar: time signature, key signature, repeats, sections;
//  - other: everything else.
// The editor core supplies data (`PaletteButton`s inside a section); it never touches this file.

import "./palette.css";
import { createComponent, For, type JSX, Show } from "solid-js";
import { m } from "../i18n";
import { type PanelDefinition, type PanelProps, sections } from "../shell/registry";

const GROUPS: Array<{ id: string; title: () => string }> = [
  { id: "durations", title: () => m.paletteDurations() },
  { id: "note", title: () => m.paletteNote() },
  { id: "effects", title: () => m.paletteEffects() },
  { id: "bar", title: () => m.paletteBar() },
  { id: "other", title: () => m.paletteOther() },
];

export interface PaletteButtonProps {
  /** The name for people and screen readers. */
  label: () => string;
  /** A music-font (SMuFL) character, or a short text. */
  glyph: string;
  pressed?: () => boolean;
  disabled?: () => boolean;
  /** Shown in the tooltip, e.g. "5". */
  shortcut?: string;
  onPress: () => void;
}

export function PaletteButton(props: PaletteButtonProps): JSX.Element {
  return (
    <button
      type="button"
      class="palette-button"
      tabindex="-1"
      aria-label={props.label()}
      aria-pressed={props.pressed ? props.pressed() : undefined}
      disabled={props.disabled?.() ?? false}
      title={props.shortcut ? `${props.label()} (${props.shortcut})` : props.label()}
      onClick={() => props.onPress()}
    >
      <span class="palette-glyph" aria-hidden="true">
        {props.glyph}
      </span>
    </button>
  );
}

/** A group's buttons, for the arrow keys. */
const buttonsOf = (toolbar: HTMLElement) =>
  [...toolbar.querySelectorAll<HTMLElement>("button:not(:disabled)")];

function Toolbar(props: { label: string; children: JSX.Element }) {
  let toolbar!: HTMLDivElement;
  return (
    <div
      ref={toolbar}
      class="palette-toolbar"
      role="toolbar"
      aria-label={props.label}
      // The toolbar itself is the one tab stop of its group; focus passes to its last button.
      tabindex="0"
      onFocus={(event) => {
        if (event.target !== toolbar) return;
        const from = event.relatedTarget as Node | null;
        if (from && toolbar.contains(from)) return; // Shift+Tab out of the group
        (toolbar.querySelector<HTMLElement>("[data-current]") ?? buttonsOf(toolbar)[0])?.focus();
      }}
      onFocusIn={(event) => {
        if (event.target === toolbar) return;
        toolbar.querySelector("[data-current]")?.removeAttribute("data-current");
        (event.target as HTMLElement).setAttribute("data-current", "");
      }}
      onKeyDown={(event) => {
        const list = buttonsOf(toolbar);
        const at = list.indexOf(event.target as HTMLElement);
        if (at < 0) return;
        let next = -1;
        switch (event.key) {
          case "ArrowRight":
          case "ArrowDown":
            next = (at + 1) % list.length;
            break;
          case "ArrowLeft":
          case "ArrowUp":
            next = (at - 1 + list.length) % list.length;
            break;
          case "Home":
            next = 0;
            break;
          case "End":
            next = list.length - 1;
            break;
          default:
            return;
        }
        event.preventDefault();
        event.stopPropagation();
        list[next]?.focus();
      }}
    >
      {props.children}
    </div>
  );
}

function PalettePanel(props: PanelProps) {
  const app = props.app;
  const all = sections("palette");
  const inGroup = (group: string) => all().filter((s) => s.group === group && (s.when?.(app) ?? true));
  const anything = () => GROUPS.some((g) => inGroup(g.id).length > 0);
  return (
    <div
      class="palette"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          app.actions.focusScore();
        }
      }}
    >
      <Show when={anything()} fallback={<p class="palette-empty">{m.paletteEmpty()}</p>}>
        <For each={GROUPS}>
          {(group) => (
            <Show when={inGroup(group.id).length > 0}>
              <section class="palette-group" data-group={group.id}>
                <h2>{group.title()}</h2>
                <Toolbar label={group.title()}>
                  <For each={inGroup(group.id)}>{(def) => createComponent(def.component, { app })}</For>
                </Toolbar>
              </section>
            </Show>
          )}
        </For>
      </Show>
    </div>
  );
}

export const palettePanel: PanelDefinition = {
  id: "palette",
  title: () => m.panelPalette(),
  defaultEdge: "left",
  order: 10,
  defaultSize: 220,
  minimumSize: 160,
  defaultVisible: true,
  shortcut: "F2",
  component: PalettePanel,
};
