// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// How the four areas around the score nest (#522). Where two areas meet at a corner, one of
// them runs on past the other: the one that comes first in the order takes the room across the
// whole dock (or down it), the next one what is left, and so on. The order is what the user
// sees as "this area uses the whole width / height"; it does not depend on which areas are open
// or on the order they were opened in.
//
// The default (the sketch in #522): the bottom area across the whole width; left and right
// above it, taking the rest of the height; the top area, the least important, between them
// above the score. "Use whole width" (top, bottom) / "Use whole height" (left, right) puts an
// area first.

import type { DockEdge } from "./registry";

/** The four areas, the outermost first. */
export type AreaOrder = readonly DockEdge[];

export const DEFAULT_ORDER: AreaOrder = ["bottom", "left", "right", "top"];

/** An area at the left or right of the score (it runs up and down). */
export const isSide = (edge: DockEdge): boolean => edge === "left" || edge === "right";

/** A saved order if it names each area once; the default otherwise. */
export function normalizeOrder(value: unknown): AreaOrder {
  if (!Array.isArray(value) || value.length !== DEFAULT_ORDER.length) return DEFAULT_ORDER;
  const known = DEFAULT_ORDER.every((edge) => value.includes(edge));
  return known ? (value as DockEdge[]) : DEFAULT_ORDER;
}

/** Whether `edge` uses the whole width (top, bottom) or height (left, right): none of the
 *  areas that cross it comes before it. */
export function isWhole(order: AreaOrder, edge: DockEdge): boolean {
  const at = order.indexOf(edge);
  return order.every((other, i) => isSide(other) === isSide(edge) || i > at);
}

/**
 * The order after `edge` was set to use the whole width / height (it goes first), or back to
 * the default: just inside the areas that cross it (and the ones that follow them), so that
 * those run past it.
 */
export function withWhole(order: AreaOrder, edge: DockEdge, whole: boolean): AreaOrder {
  const rest = order.filter((e) => e !== edge);
  if (whole) return [edge, ...rest];
  const first = rest.findIndex((e) => isSide(e) !== isSide(edge));
  let end = first;
  while (end < rest.length && isSide(rest[end]) !== isSide(edge)) end++;
  return [...rest.slice(0, end), edge, ...rest.slice(end)];
}

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Slack for the dividers and rounding (CSS px). */
const SLACK = 3;

/**
 * The areas whose nesting differs from `order`, given where each open one is on screen. Of an
 * area at a side and one at the top or bottom, the one that comes first runs past the other:
 * a top or bottom area reaches over the whole width of a side area, or a side area over the
 * whole height of the top or bottom one. Areas that are not open don't count.
 */
export function misplaced(order: AreaOrder, boxes: Partial<Record<DockEdge, Box>>): DockEdge[] {
  const wrong = new Set<DockEdge>();
  for (const side of ["left", "right"] as const) {
    for (const flat of ["top", "bottom"] as const) {
      const s = boxes[side];
      const f = boxes[flat];
      if (!s || !f) continue;
      const flatFirst = order.indexOf(flat) < order.indexOf(side);
      // The first one covers the other's extent along its own.
      const covers = flatFirst
        ? f.left <= s.left + SLACK && f.right >= s.right - SLACK
        : s.top <= f.top + SLACK && s.bottom >= f.bottom - SLACK;
      if (!covers) {
        wrong.add(side);
        wrong.add(flat);
      }
    }
  }
  return order.filter((edge) => wrong.has(edge));
}
