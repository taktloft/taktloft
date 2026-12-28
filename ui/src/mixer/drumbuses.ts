// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Which strips a kit's drum bus has, as a change to the song's routing. Pure, for the tests.

import { type Bus, BUS, DRUM_PAIR, type Routes } from "./routes";

/** A lane of the drum grid: its name and the output pair of its drum. */
export interface DrumRow {
  label: string;
  pair: number;
}

/** Whether a strip has settings worth keeping while its lane is away: a lane that comes back
 * then sounds as it did. (The caller keeps the ones with inserts.) */
function adjusted(r: Routes, b: Bus): boolean {
  return b.db !== 0 || b.pan !== 0 || b.mute || r.sends.some((s) => (s.from === b.id && !s.group) || s.to === b.id);
}

/** Gives every lane of `track`'s kit a strip and takes the others away; the ones with settings
 * or `inserts` stay stored, but aren't shown and can't stay soloed. */
export function syncDrumBuses(r: Routes, track: number, rows: DrumRow[], inserts: ReadonlySet<number>): void {
  const lanes = new Map(rows.map((row) => [row.pair, row]));
  const gone = new Set<number>();
  for (const b of r.buses) {
    if (b.port?.track !== track || b.port.pair < DRUM_PAIR) continue;
    const row = lanes.get(b.port.pair);
    if (row) {
      lanes.delete(b.port.pair);
      if (b.port.label === row.label) continue;
      // The lane has another name: so has its strip, unless the user named it.
      if (b.name === b.port.label) b.name = row.label;
      b.port.label = row.label;
    } else if (adjusted(r, b) || inserts.has(b.id)) {
      b.solo = false;
    } else {
      gone.add(b.id);
    }
  }
  if (gone.size) {
    r.buses = r.buses.filter((b) => !gone.has(b.id));
    r.sends = r.sends.filter((s) => !gone.has(s.from) && !gone.has(s.to));
    r.inputs = r.inputs?.filter((i) => !gone.has(i.id));
    r.styles = r.styles?.filter((s) => !gone.has(s.id));
  }
  // In the grid's order; the first free place of the 128 strips outputs can have.
  const taken = new Set(r.buses.map((b) => b.id));
  let id = BUS + 16;
  for (const row of rows) {
    if (!lanes.has(row.pair)) continue;
    while (taken.has(id)) id++;
    if (id >= BUS + 16 + 128) break;
    taken.add(id);
    const old = r.drums?.find((d) => d.track === track && d.key === row.pair - DRUM_PAIR);
    r.buses.push({
      id,
      port: { track, pair: row.pair, label: row.label },
      name: row.label,
      db: old?.db ?? 0,
      pan: 0,
      mute: old?.mute ?? false,
      solo: old?.solo ?? false,
    });
    if (old) {
      if (old.color) (r.styles ??= []).push({ id, color: old.color });
      Object.assign(old, { db: 0, solo: false, mute: false });
    }
    r.sends.push({ from: id, to: track, key: null, db: 0, group: true });
  }
}
