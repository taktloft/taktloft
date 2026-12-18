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

/** A step this small or smaller (CSS pixels) on its main axis comes from a touchpad: mouse
 * wheel notches are ~46 (WebKitGTK) to 100 and more (#623). */
const TOUCHPAD_STEP = 30;
/** Events this soon after a touchpad one belong to the same gesture (and its inertia). */
const TOUCHPAD_GESTURE_MS = 250;
let lastTouchpad = -Infinity;
const classified = new WeakMap<Event, boolean>();

/** Whether a wheel event comes from a touchpad (two fingers) rather than a mouse wheel. The
 * browser doesn't say, so this guesses: fractional steps, both axes at once, a sideways step
 * without Shift, a small step, or a follow-up of a touchpad event just before (#623). Mice in
 * line mode (Firefox) never count. The answer sticks to the event, so a copy of it forwarded
 * by the track names (`classifyAs`) agrees. */
export function isTouchpadWheel(event: WheelEvent): boolean {
  const known = classified.get(event);
  if (known !== undefined) return known;
  const { deltaX: x, deltaY: y } = event;
  let touchpad = false;
  if (event.deltaMode === 0) {
    const main = Math.max(Math.abs(x), Math.abs(y));
    touchpad =
      !Number.isInteger(x) ||
      !Number.isInteger(y) ||
      (x !== 0 && y !== 0 && !event.shiftKey) ||
      (x !== 0 && y === 0 && !event.shiftKey) ||
      (main > 0 && main <= TOUCHPAD_STEP) ||
      event.timeStamp - lastTouchpad < TOUCHPAD_GESTURE_MS;
    if (touchpad) lastTouchpad = event.timeStamp;
  }
  classified.set(event, touchpad);
  return touchpad;
}

/** Gives `copy` the classification of `original` (the names column forwards a copy). */
export function copyWheelClass(original: WheelEvent, copy: WheelEvent): void {
  classified.set(copy, isTouchpadWheel(original));
}

/** The step in CSS pixels of one wheel event; `page` is the size of a "page" step. */
export function wheelPixels(event: WheelEvent, page: number): number {
  return event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? page : 1;
}

/** How a wheel event scrolls a view with a names column and bars (#604): over the names up and
 * down, over the bars sideways; Shift inverts it. A touchpad always follows the fingers
 * instead (#623): sideways is sideways, up and down is up and down, anywhere. */
export function wheelScroll(event: WheelEvent, overNames: boolean, page: number): { dx: number; dy: number } {
  const pixels = wheelPixels(event, page);
  if (isTouchpadWheel(event)) return { dx: event.deltaX * pixels, dy: event.deltaY * pixels };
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
