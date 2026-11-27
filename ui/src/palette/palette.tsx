// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The edit tiles (issue #99, #106): the groups of quiet buttons the Edit panel's Note and Bar
// tabs and the focus layout's edit bar are made of. Every group is a toolbar: the arrow keys
// move between its buttons, Tab moves to the next group. A tile shows a music character (note
// values, dynamics), a short word (techniques, bars) or an icon (actions), and what the
// selected notes have: pressed (in the primary colour) when all of them have it, "mixed" (a
// dashed outline) when only some do. The editor core supplies the tiles (edit-sections.tsx).
// Until issue #99 this was the edit palette, a panel of its own on the left.

import "./palette.css";
import type { JSX } from "solid-js";
import { Icon, type IconName } from "../icon";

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
  /** Only some of the selected notes have it: a dashed outline, and `aria-pressed="mixed"`. */
  mixed?: () => boolean;
  disabled?: () => boolean;
  /** A tile that opens more tiles (More…): `aria-expanded`. */
  expanded?: () => boolean;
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
      aria-pressed={props.mixed?.() ? "mixed" : props.pressed ? props.pressed() : undefined}
      aria-expanded={props.expanded ? props.expanded() : undefined}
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

export function Toolbar(props: { label: string; children: JSX.Element; columns?: number }) {
  let toolbar!: HTMLDivElement;
  return (
    <div
      ref={toolbar}
      class="palette-toolbar"
      role="toolbar"
      aria-label={props.label}
      style={props.columns ? { "--columns": String(props.columns) } : undefined}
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
