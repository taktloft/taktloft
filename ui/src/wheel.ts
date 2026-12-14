// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Wheel events differ between the webviews: for Shift+wheel, Chromium and WebView2 keep the
// step in `deltaY`, but WebKitGTK (the Linux app) swaps the axes itself and reports it in
// `deltaX` with `deltaY` 0 (#320).

/** The wheel's vertical step: `deltaY`, or for Shift+wheel whichever axis carries it. */
export function wheelDeltaY(event: WheelEvent): number {
  return event.shiftKey && event.deltaY === 0 ? event.deltaX : event.deltaY;
}

/** Wheel events that the track names column passes on to the score (#604), so the score knows
 * they came from the names. */
export const wheelFromNames = new WeakSet<Event>();

/** The step in CSS pixels of one wheel event; `page` is the size of a "page" step. */
export function wheelPixels(event: WheelEvent, page: number): number {
  return event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? page : 1;
}

/** How a wheel event scrolls a view with a names column and bars (#604): over the names up and
 * down, over the bars sideways; Shift inverts it. */
export function wheelScroll(event: WheelEvent, overNames: boolean, page: number): { dx: number; dy: number } {
  const pixels = wheelPixels(event, page);
  if (overNames !== event.shiftKey) return { dx: 0, dy: wheelDeltaY(event) * pixels };
  return { dx: (event.deltaX + event.deltaY) * pixels, dy: 0 };
}

/** Scrolls `scroller` with the wheel by that rule; `names` is a selector for its names column.
 * The caller handles Ctrl (zoom) and anything else it does with the wheel first. */
export function wheelScrollPanel(event: WheelEvent, scroller: HTMLElement, names: string): void {
  event.preventDefault();
  const overNames = !!(event.target as Element | null)?.closest?.(names);
  const { dx, dy } = wheelScroll(event, overNames, scroller.clientWidth);
  scroller.scrollLeft += dx;
  scroller.scrollTop += dy;
}
