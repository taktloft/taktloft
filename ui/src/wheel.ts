// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Wheel events differ between the webviews: for Shift+wheel, Chromium and WebView2 keep the
// step in `deltaY`, but WebKitGTK (the Linux app) swaps the axes itself and reports it in
// `deltaX` with `deltaY` 0 (#320).

/** The wheel's vertical step: `deltaY`, or for Shift+wheel whichever axis carries it. */
export function wheelDeltaY(event: WheelEvent): number {
  return event.shiftKey && event.deltaY === 0 ? event.deltaX : event.deltaY;
}
