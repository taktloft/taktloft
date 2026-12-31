// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Drawing in the velocity lane (issue #889), without the panel: which hits a stroke passes, and
// the level each gets.

import { DYNAMIC_NAMES, type DynamicName } from "../bridge/api";

/** A point of the lane: px along the timeline, and how far up, from 0 (bottom) to 1 (top). */
export interface Point {
  x: number;
  up: number;
}

/** How far from a hit a press still takes it (px). */
const REACH = 6;
/** How far past the ends of a move a stroke still takes a hit (px). */
const SLACK = 2;

/** The middle of a level's band, from 0 to 1. */
export const heightOf = (level: DynamicName) => (DYNAMIC_NAMES.indexOf(level) + 0.5) / DYNAMIC_NAMES.length;
/** The level whose band a height is in. */
export const levelAt = (up: number): DynamicName =>
  DYNAMIC_NAMES[Math.max(0, Math.min(DYNAMIC_NAMES.length - 1, Math.floor(up * DYNAMIC_NAMES.length)))] ?? "mf";

/** The hits a press takes: the nearest ones, if they are within reach. */
export function pressed<T extends { x: number }>(hits: readonly T[], at: Point): Array<[T, DynamicName]> {
  const nearest = Math.min(...hits.map((h) => Math.abs(h.x - at.x)));
  if (nearest > REACH) return [];
  return hits.filter((h) => Math.abs(h.x - at.x) <= nearest + 1e-6).map((h) => [h, levelAt(at.up)]);
}

/** The hits a stroke passes on its way from one point to the next, each with the level at its
 * place on the line between them: a fast stroke skips none. */
export function passed<T extends { x: number }>(hits: readonly T[], from: Point, to: Point): Array<[T, DynamicName]> {
  const [left, right] = [Math.min(from.x, to.x) - SLACK, Math.max(from.x, to.x) + SLACK];
  /** How much of the way is done at a hit, from 0 to 1. */
  const part = (x: number) => (from.x === to.x ? 1 : Math.max(0, Math.min(1, (x - from.x) / (to.x - from.x))));
  return hits.filter((h) => h.x >= left && h.x <= right).map((h) => [h, levelAt(from.up + (to.up - from.up) * part(h.x))]);
}
