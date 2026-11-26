// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Where a toolbar menu (`.popup-menu`: the View menu, the recent files) opens: under its
// button, fixed, because the toolbar clips what overflows it.

/** The window's edge stays this far from the menu's bottom, in pixels. */
const MARGIN = 8;

/**
 * The position of a menu under the button at `rect`, in the toolbar's units: it is zoomed (the
 * interface size setting), so the coordinates of a fixed child are divided by `zoom`. The
 * height is capped at the room down to the window's bottom edge, so a long menu at a large
 * interface size scrolls (`overflow-y: auto`) instead of running off the window.
 */
export function menuPosition(rect: DOMRect, zoom: number): { left: number; top: number; maxHeight: number } {
  const top = rect.bottom + 2;
  return { left: rect.left / zoom, top: top / zoom, maxHeight: Math.max(0, window.innerHeight - top - MARGIN) / zoom };
}
