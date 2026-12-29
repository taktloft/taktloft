// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The tracks' bands in a system: where the track headers beside the score (trackheaders.tsx,
// #95) put each track's cell, and what the view checks to give a track room for its
// controls (#571).

import type { Staff, System } from "../bridge/protocol";

/** A track's vertical extent in a system, in staff spaces from the system's top. */
export interface TrackBand {
  track: number;
  /** Top and bottom of the band: halfway into the gaps to the neighbouring tracks. */
  top: number;
  bottom: number;
}

/** The shown tracks of a system with these staves and this height, top to bottom, with their
 * bands. */
export function trackBands(system: System, staves: Staff[], height: number): TrackBand[] {
  const ink = new Map<number, { top: number; bottom: number }>();
  for (const staff of staves) {
    const track = system.modelStaves[staff.model]?.track;
    if (track === undefined) continue;
    const top = staff.top;
    const bottom = staff.top + Math.max(0, staff.lines - 1) * staff.lineSpacing;
    const now = ink.get(track);
    if (now) {
      now.top = Math.min(now.top, top);
      now.bottom = Math.max(now.bottom, bottom);
    } else ink.set(track, { top, bottom });
  }
  const list = [...ink.entries()].map(([track, e]) => ({ track, ...e })).sort((a, b) => a.top - b.top);
  return list.map((t, k) => ({
    track: t.track,
    top: k === 0 ? 0 : (list[k - 1].bottom + t.top) / 2,
    bottom: k === list.length - 1 ? height : (t.bottom + list[k + 1].top) / 2,
  }));
}
