// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the systems of the page view are below each other. Each has its own height (#167): the
// engine sends it with where the system's staves are inside it; the view only stacks them.

import type { Staff, System, SystemInfo } from "../bridge/protocol";
import { PAGE_MARGIN, SYSTEM_BAND } from "./constants";

/** Gives each system its place below the one before, with `gap` and the band between them. */
export function stackSystems(systems: SystemInfo[], gap: number): void {
  let top = PAGE_MARGIN;
  for (const system of systems) {
    system.top = top;
    system.left = PAGE_MARGIN;
    top += system.height + gap + SYSTEM_BAND;
  }
}

/** Top and bottom of the band above system `k`, in the middle between it and the one before. */
export function bandAbove(systems: SystemInfo[], k: number): [number, number] | null {
  const [above, below] = [systems[k - 1], systems[k]];
  if (!above || !below) return null;
  const middle = (above.top + above.height + below.top) / 2;
  return [middle - SYSTEM_BAND / 2, middle + SYSTEM_BAND / 2];
}

/** The system at world y, the gap below it included: the last one below the end, -1 above the
 * first. */
export function systemAt(systems: SystemInfo[], y: number): number {
  let low = 0;
  let high = systems.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((systems[middle]?.top ?? 0) <= y) low = middle + 1;
    else high = middle;
  }
  return low - 1;
}

/** `staves` with other tops. */
export function movedStaves(staves: Staff[], tops: number[]): Staff[] {
  return staves.map((staff, k) => ({ ...staff, top: tops[k] ?? staff.top }));
}

/** The staves of a system where it has them. */
export function stavesIn(system: System, info: SystemInfo | undefined): Staff[] {
  if (!info) return system.staves;
  info.staves ??= movedStaves(system.staves, info.staffTops);
  return info.staves;
}

/** The drawn staff at `y` in a system: the nearest one no more than `reach` away, else -1. */
export function staffAt(staves: Staff[], y: number, reach: number): number {
  let best = -1;
  let nearest = reach;
  for (const [k, staff] of staves.entries()) {
    const bottom = staff.top + (staff.lines - 1) * staff.lineSpacing;
    const distance = Math.max(staff.top - y, y - bottom, 0);
    if (distance <= nearest && (best < 0 || distance < nearest)) {
      best = k;
      nearest = distance;
    }
  }
  return best;
}
