// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The edit tiles (issue #99, #106): the groups of quiet buttons the Edit panel's Note and Bar
// tabs and the focus layout's edit bar are made of. Every group is a toolbar: the arrow keys
// move between its buttons, Tab moves to the next group. A tile shows its sign (signs.tsx, #205), a
// short word (beats, bars) or an icon (clipboard), and what the
// selected notes have: pressed (in the primary colour) when all of them have it, "mixed" (a
// dashed outline) when only some do. The editor core supplies the tiles (edit-tiles.tsx).
// Until issue #99 this was the edit palette, a panel of its own on the left.

import "./palette.css";
import type { JSX } from "solid-js";
import { Icon, type IconName } from "../icon";
import { Sign, type SignName } from "./signs";

export interface PaletteButtonProps {
  /** The name for people and screen readers. */
  label: () => string;
  /** The sign on it (signs.tsx) … */
  sign?: SignName;
  /** … or a short word ("+ Beat"); the label stays the name … */
  text?: () => string;
  /** … or an icon. */
  icon?: IconName;
  /** Columns the tile takes in its group's grid (default 1). */
  span?: number;
  pressed?: () => boolean;
  /** Only some of the selected notes have it: a dashed outline, and `aria-pressed="mixed"`. */
  mixed?: () => boolean;
  disabled?: () => boolean;
  /** A tile that opens a box with more: `aria-expanded`. */
  expanded?: () => boolean;
  /** Something behind this tile is on: it is in the primary colour. */
  hint?: () => boolean;
  ref?: (button: HTMLButtonElement) => void;
  /** Shown in the tooltip, e.g. "5". */
  shortcut?: string;
  onPress: () => void;
}

export function PaletteButton(props: PaletteButtonProps): JSX.Element {
  return (
    <button
      type="button"
      ref={props.ref}
      class="palette-button"
      tabindex="-1"
      aria-label={props.label()}
      aria-pressed={props.mixed?.() ? "mixed" : props.pressed ? props.pressed() : undefined}
      aria-haspopup={props.expanded ? "dialog" : undefined}
      aria-expanded={props.expanded ? props.expanded() : undefined}
      data-hint={props.hint?.() ? "" : undefined}
      disabled={props.disabled?.() ?? false}
      title={props.shortcut ? `${props.label()} (${props.shortcut})` : props.label()}
      data-span={props.span && props.span > 1 ? String(props.span) : undefined}
      style={props.span && props.span > 1 ? { "grid-column": `span ${props.span}` } : undefined}
      onClick={() => props.onPress()}
    >
      <TileFace sign={props.sign} text={props.text} icon={props.icon} />
    </button>
  );
}

/** What stands on a tile. */
export function TileFace(props: Pick<PaletteButtonProps, "sign" | "text" | "icon">): JSX.Element {
  return props.sign ? (
    <span class="palette-sign" aria-hidden="true" data-sign={props.sign}>
      <Sign name={props.sign} />
    </span>
  ) : props.icon ? (
    <Icon name={props.icon} />
  ) : (
    <span class="palette-text" aria-hidden="true">
      {props.text?.()}
    </span>
  );
}

/** A group: a small uppercase title, then its tiles, and what belongs to them below. */
export function TileGroup(props: { id: string; title: string; columns: number; plain?: boolean; below?: JSX.Element; children: JSX.Element }) {
  return (
    <section class="palette-group" data-group={props.id}>
      {props.plain ? null : <h2>{props.title}</h2>}
      <Toolbar label={props.title} columns={props.columns}>
        {props.children}
      </Toolbar>
      {props.below}
    </section>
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
