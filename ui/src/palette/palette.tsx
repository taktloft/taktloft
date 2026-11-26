// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The edit palette: a panel on the left, like Guitar Pro's. It is made of sections that the
// editor core registers (registry.ts); until then it says what will come. Every group is a
// toolbar: the arrow keys move between its buttons, Tab moves to the next group.
//
// What goes where (the groups, in this order; the Studio mockup, docs/design/ui-redesign):
//  - durations: note values, dots, tuplets, rests, ties;
//  - voice: the four voices;
//  - dynamics: ppp … fff;
//  - effects ("Technique"): palm mute, let ring, bend, slide, hammer-on, vibrato, harmonics, ...;
//  - beat: longer, shorter, insert, delete;
//  - bar: insert, delete, duplicate, sections, time and key signature;
//  - other ("Edit"): the clipboard, undo and redo.
// A group lays its buttons out in a grid of its own number of columns. Buttons show a music
// character (note values, dynamics), a short word (techniques, bars) or an icon (Edit).
// The editor core supplies data (`PaletteButton`s inside a section); it never touches this file.

import "./palette.css";
import { createComponent, For, type JSX, Show } from "solid-js";
import { Icon, type IconName } from "../icon";
import { m } from "../i18n";
import { keyLabel } from "../keys";
import { type PanelDefinition, type PanelProps, sections } from "../shell/registry";
import { isCustomized } from "../shortcuts";

interface Group {
  id: string;
  title: () => string;
  /** Columns of the group's grid. */
  columns: number;
  /** The keys, shown beside the title, e.g. "Ctrl 1–4": only while they are the default ones. */
  hint?: () => string | undefined;
}

/** The hint, if none of the commands has keys of the user's. */
const defaults = (ids: string[], hint: string) => (ids.some(isCustomized) ? undefined : hint);

const GROUPS: Group[] = [
  { id: "durations", title: () => m.paletteDurations(), columns: 7 },
  { id: "voice", title: () => m.paletteVoice(), columns: 4, hint: () => defaults(["voice1", "voice2", "voice3", "voice4"], `${keyLabel("Ctrl+1").replace("+", " ")}–4`) },
  { id: "dynamics", title: () => m.paletteDynamics(), columns: 4 },
  { id: "effects", title: () => m.paletteTechnique(), columns: 4 },
  { id: "beat", title: () => m.paletteBeat(), columns: 4, hint: () => defaults(["durationShorter", "durationLonger", "insertBeat"], "+ − Ins") },
  { id: "pitch", title: () => m.palettePitch(), columns: 2 },
  { id: "bar", title: () => m.paletteBar(), columns: 4 },
  // "note" is where sections of other packages went before the redesign: still shown.
  { id: "note", title: () => m.paletteNote(), columns: 4 },
  { id: "other", title: () => m.paletteEdit(), columns: 7 },
];

export interface PaletteButtonProps {
  /** The name for people and screen readers. */
  label: () => string;
  /** A music-font (SMuFL) character, or a short text. */
  glyph?: string;
  /** A short word shown instead of the glyph ("Let ring"); the label stays the name. */
  text?: () => string;
  /** An icon shown instead of the glyph. */
  icon?: IconName;
  /** Columns the tile takes in its group's grid (default 1). */
  span?: number;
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
      data-span={props.span && props.span > 1 ? String(props.span) : undefined}
      style={props.span && props.span > 1 ? { "grid-column": `span ${props.span}` } : undefined}
      onClick={() => props.onPress()}
    >
      {props.icon ? (
        <Icon name={props.icon} />
      ) : props.text ? (
        <span class="palette-text" aria-hidden="true">
          {props.text()}
        </span>
      ) : (
        <span class="palette-glyph" aria-hidden="true" data-glyph={props.glyph}>
          {props.glyph}
        </span>
      )}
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
              <section class="palette-group" data-group={group.id} style={{ "--columns": String(group.columns) }}>
                <h2>
                  <span>{group.title()}</span>
                  <Show when={group.hint?.()}>
                    <kbd class="palette-hint">{group.hint?.()}</kbd>
                  </Show>
                </h2>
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
  shortcut: "panelPalette",
  component: PalettePanel,
};
