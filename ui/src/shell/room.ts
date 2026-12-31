// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// How much room the interface has (#647): the window in layout px, that is the window's CSS px
// divided by the interface size (1 at 100 %, 2 at 200 %). A rule about the window's width must
// look at this, not at the window (a CSS media query): 800 px at 200 % hold what 400 px hold at
// 100 %.

/** Below this width or height (layout px) the Desk can't give three areas and two toolbar rows a
 *  useful size: Taktloft switches to the compact layout (compact.ts). */
export const COMPACT_BELOW = { width: 720, height: 540 } as const;

/** Narrow: the rail and the transport's less used parts step aside. Medium: the transport
 *  row's labels shrink to icons, so it stays one row. */
export const NARROW_BELOW = 900;
export const MEDIUM_BELOW = 1500;
/** Tight: the count-in's button is only its icon, so the transport row stays one row for longer. */
export const TIGHT_BELOW = 1340;

/** An area beside the score asks for at most this share of the dock across (a side area) or
 *  down (a top or bottom area), whatever its panel's minimum: two areas and the score fit. */
export const AREA_SHARE = 0.25;

/** The sheet of the compact layout: its height as a share of the dock, by default and at least. */
export const SHEET_DEFAULT = 0.7;
export const SHEET_LEAST = 0.2;

export type WidthClass = "narrow" | "medium" | "wide";

export interface Room {
  /** The window in layout px. */
  width: number;
  height: number;
  compact: boolean;
  widthClass: WidthClass;
  tight: boolean;
}

/** The room in a window of `width` × `height` CSS px at interface size `size` (1 = 100 %). */
export function roomOf(width: number, height: number, size: number): Room {
  const z = size > 0 ? size : 1;
  const w = width / z;
  const h = height / z;
  return {
    width: w,
    height: h,
    compact: w < COMPACT_BELOW.width || h < COMPACT_BELOW.height,
    widthClass: w < NARROW_BELOW ? "narrow" : w < MEDIUM_BELOW ? "medium" : "wide",
    tight: w < TIGHT_BELOW,
  };
}

/** The minimum length (px) of an area whose panels ask for `wanted` px, in a dock `room` px
 *  across or down: never more than `AREA_SHARE` of it. */
export function areaMinimum(wanted: number, room: number): number {
  return Math.max(0, Math.min(wanted, room * AREA_SHARE));
}

/** The sheet's share of the dock for a pointer at `y` in a dock from `top` to `bottom` (px). */
export function sheetShare(y: number, top: number, bottom: number): number {
  const height = bottom - top;
  if (height <= 0) return SHEET_DEFAULT;
  return clampShare((bottom - y) / height);
}

/** A stored or computed share, within [SHEET_LEAST, 1]; anything else is the default. */
export function clampShare(share: number): number {
  if (!Number.isFinite(share)) return SHEET_DEFAULT;
  return Math.min(1, Math.max(SHEET_LEAST, share));
}
