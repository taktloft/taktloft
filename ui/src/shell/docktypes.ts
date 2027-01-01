// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the dock offers the rest of the shell and the app (dock.ts builds it). Its own file so
// pop-out.ts and the others can name the type without importing the dock, which imports them.

import type { DockviewApi } from "dockview-core";
import type { DockLayout } from "./layout";
import type { DockEdge } from "./registry";

export type Place = DockEdge | "float";

export interface Dock {
  api: DockviewApi;
  isVisible(id: string): boolean;
  toggle(id: string, from?: Element | null): void;
  show(id: string, focus?: boolean): void;
  hide(id: string): void;
  moveTo(id: string, edge: Place): void;
  /** Opens the panel in a window of its own; `at` is a point on the screen for the window. */
  popout(id: string, at?: { x: number; y: number }): Promise<void>;
  /** The separate windows that are open, each named by the panels in it. */
  windows(): Array<{ id: string; title: string }>;
  /** Moves a panel into a separate window that is open (`id` from `windows()`), as a tab. */
  moveToWindow(id: string, window: string): void;
  /** Whether the area at `edge` uses the whole width (top, bottom) or height (left, right) of
   *  the dock, and so runs past the areas that cross it (areas.ts). */
  areaWhole(edge: DockEdge): boolean;
  /** Sets it; off, the area goes back to the default nesting. */
  setAreaWhole(edge: DockEdge, whole: boolean): void;
  reset(): void;
  /** The arrangement of the panels as dockview writes it, for the layouts Taktloft remembers
   *  (layouts.ts), with how the areas nest. In the focus layout the hidden panels count as
   *  shown. */
  layout(): DockLayout;
  /** Puts a layout from `layout()` in place of the present one: the panels are rebuilt. A
   *  layout that can't be used builds the default one. Windows of their own that are open
   *  close, their panels float. The focus layout stays on, unless `endFocus`. */
  applyLayout(layout: DockLayout, endFocus?: boolean): void;
  /** Called when panels were shown, hidden or moved. Returns the function that stops it. */
  onChange(fn: () => void): () => void;
  /** The panel that had the focus last (never the score); null if none. */
  lastPanel(): string | null;
  /** Where a panel is now, or where it was when it was hidden; null: its default place. */
  placeOf(id: string): Place | "window" | null;
  /** The element of a panel (also when it is in a pop-out window). */
  elementOf(id: string): HTMLElement | undefined;
  /** Focuses the first control of a panel that is shown. */
  focusPanel(id: string): void;
  /** The score canvas. */
  canvas: HTMLCanvasElement;
  /** The focus layout (shell/focus.tsx): every docked panel steps aside for the score (its
   *  place is kept); off, they come back. */
  setFocusLayout(on: boolean): void;
  isFocusLayout(): boolean;
  /** Called before a panel is shown or the layout reset while the focus layout is on: the
   *  focus layout ends first. Returns the function that stops it. */
  onLeaveFocus(fn: () => void): () => void;
  /** The compact layout (compact.ts, #647): the docked panels step aside as in the focus
   *  layout, and a panel that is shown opens as the sheet over the score, one at a time. Off,
   *  the sheet closes and the Desk is back as it was. */
  setCompact(on: boolean): void;
}
