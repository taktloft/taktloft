// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The width of the track overview's head column (eye, name, M, S, volume, pan; #529): the
// user drags its right edge, and the width is remembered in localStorage (the webview's
// storage in the desktop app), for every song. One signal for every overview, so a panel that
// is rebuilt or popped out keeps it.

import { createSignal } from "solid-js";

export const HEAD_DEFAULT = 380;
export const HEAD_MIN = 200;
export const HEAD_MAX = 720;
const KEY = "overviewHeadWidth";

/** The nearest allowed width, in whole CSS px. */
export function clampHead(width: number): number {
  if (!Number.isFinite(width)) return HEAD_DEFAULT;
  return Math.max(HEAD_MIN, Math.min(HEAD_MAX, Math.round(width)));
}

function load(): number {
  try {
    const text = localStorage.getItem(KEY);
    if (text !== null && text !== "") return clampHead(Number(text));
  } catch {
    // Only a preference.
  }
  return HEAD_DEFAULT;
}

const [width, setWidth] = createSignal(load());

/** The head column's width in CSS px. */
export const headWidth = width;

/** Sets and remembers the width (clamped). */
export function setHeadWidth(next: number): void {
  const value = clampHead(next);
  setWidth(value);
  try {
    if (value === HEAD_DEFAULT) localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, String(value));
  } catch {
    // It still applies until the window closes.
  }
}
