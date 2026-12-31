// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the grid's gestures change (issue #866), without the panel: the modes, what a click or a
// stroke does to a tile, and the hits as they are once a change is written.

import { DYNAMIC_NAMES, type DrumGrid as Grid, type DrumGridSet, type DynamicName } from "../bridge/api";
import { type BarLayout, type Lane, TICKS, tickOf } from "./model";

/** Select: clicks never write. Single: a click enters a hit, a drag selects. Paint: a drag
 * enters hits on every tile it passes. */
export type Mode = "select" | "single" | "paint";

export type GridHit = Grid["hits"][number];
export type Hit = NonNullable<DrumGridSet["hit"]>;

/** One hit set or cleared: `step` and `index` say where in the bar (the engine's), `span` how
 * much a cleared tile covers. */
export interface Change {
  lane: Pick<Lane, "piece" | "add">;
  bar: number;
  step: [number, number];
  index: number;
  hit: Hit | null;
  span?: [number, number];
  /** The voice of the hit that is changed: two voices can have the sound at one time. */
  voice?: number;
}

/** Sets a hit on a tile's start. */
export const onTile = (lane: Change["lane"], bar: number, cell: BarLayout["cells"][number], hit: Hit): Change => ({
  lane, bar, step: cell.step, index: cell.index, hit,
});
/** Clears every hit under a tile. */
export const clearTile = (lane: Change["lane"], bar: number, cell: BarLayout["cells"][number]): Change => ({
  lane, bar, step: cell.step, index: cell.index, hit: null, span: [cell.length, TICKS],
});
/** Changes a hit where it is, also off the tiles' starts. */
export const onHit = (h: GridHit, change: Partial<Hit>): Change => ({
  lane: { piece: h.piece, add: null },
  bar: h.bar,
  step: [1, h.at[1]],
  index: h.at[0],
  voice: h.voice,
  hit: { dynamic: h.dynamic, accent: h.accent, ghost: h.ghost, ...change },
});

/** Shift enters accents, Alt ghost notes. */
export type Kind = "plain" | "accent" | "ghost";
export const kindOf = (event: { shiftKey: boolean; altKey: boolean }): Kind =>
  event.shiftKey ? "accent" : event.altKey ? "ghost" : "plain";

/** What a click, or a stroke that starts there, does to the tiles. */
export type Op = "add" | "clear" | "accent" | "ghost" | "noAccent" | "noGhost";

/** What a gesture on tiles that hold `hits` does: an accent or ghost note that is one already
 * turns back into a normal hit. */
export function opFor(kind: Kind, hits: readonly GridHit[]): Op {
  if (kind === "plain") return hits.length > 0 ? "clear" : "add";
  const already = hits.length > 0 && hits.every((h) => h[kind]);
  if (kind === "accent") return already ? "noAccent" : "accent";
  return already ? "noGhost" : "ghost";
}

/** The changes `op` makes to one tile. Adding never touches a hit that is there. */
export function tileChanges(
  op: Op, lane: Change["lane"], bar: number, cell: BarLayout["cells"][number], hits: readonly GridHit[], level: DynamicName,
): Change[] {
  const set = (hit: Hit) => (hits.length > 0 ? hits.map((h) => onHit(h, hit)) : [onTile(lane, bar, cell, hit)]);
  const normal: Hit = { dynamic: level, accent: false, ghost: false };
  switch (op) {
    case "add":
      return hits.length > 0 ? [] : [onTile(lane, bar, cell, normal)];
    case "clear":
      return hits.length > 0 ? [clearTile(lane, bar, cell)] : [];
    case "accent":
      return set({ dynamic: "f", accent: true, ghost: false });
    case "ghost":
      return set({ dynamic: "p", accent: false, ghost: true });
    case "noAccent":
      return hits.filter((h) => h.accent).map((h) => onHit(h, normal));
    case "noGhost":
      return hits.filter((h) => h.ghost).map((h) => onHit(h, normal));
  }
}

/** A dynamic `by` levels louder or softer, within ppp to fff. */
export const louder = (d: DynamicName, by: number): DynamicName =>
  DYNAMIC_NAMES[Math.max(0, Math.min(DYNAMIC_NAMES.length - 1, DYNAMIC_NAMES.indexOf(d) + by))] ?? d;

/** The grid as it will be once `changes` are written, to show them at once. A sound the kit
 * lacks has no piece yet: its hit shows when the engine has answered. */
export function applied(grid: Grid, changes: readonly Change[]): Grid {
  let hits = grid.hits;
  for (const { lane, bar, step, index, hit, span, voice } of changes) {
    const piece = lane.piece;
    if (piece === null) continue;
    const at: [number, number] = [index * step[0], step[1]];
    const start = tickOf({ at });
    const end = start + (span ? (span[0] * TICKS) / span[1] : 0);
    const isThere = (h: GridHit) => {
      const t = tickOf(h);
      return h.bar === bar && h.piece === piece && (voice === undefined || h.voice === voice) && (Math.abs(t - start) < 1e-9 || (t > start && t < end - 1e-9));
    };
    const old = hits.find(isThere);
    if (!hit) hits = old ? hits.filter((h) => !isThere(h)) : hits;
    else if (old) hits = hits.map((h) => (h === old ? { ...h, ...hit } : h));
    else hits = [...hits, { bar, at, piece, voice: 0, note: "", ...hit }];
  }
  return hits === grid.hits ? grid : { ...grid, hits };
}
