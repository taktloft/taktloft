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
 * much a tile covers that is cleared, or that gets a hit only if it has none. */
export interface Change {
  lane: Pick<Lane, "piece" | "add">;
  bar: number;
  step: [number, number];
  index: number;
  hit: Hit | null;
  span?: [number, number];
  /** The voice of the hit that is changed (with `from`: that it is written in): two voices can
   * have the sound at one time. */
  voice?: number | undefined;
  /** Only if the song still has the hit: right after an undo the grid shows hits that are gone (#900). */
  existing?: boolean;
  /** The hit this one is moved or copied from: what else its note has goes along. */
  from?: Pick<GridHit, "bar" | "at" | "piece" | "voice">;
}

/** The piece a lane's hits have in the grid. A sound the kit lacks has none until the engine has
 * written its first hit: meanwhile its MIDI number stands for it, below zero. */
export const pieceOf = (lane: Pick<Lane, "piece" | "add">) => lane.piece ?? (lane.add === null ? null : -lane.add);

/** Sets a hit on a tile's start. */
export const onTile = (lane: Change["lane"], bar: number, cell: BarLayout["cells"][number], hit: Hit): Change => ({
  lane, bar, step: cell.step, index: cell.index, hit,
});
/** Sets a hit on a tile's start if the tile has none in the song, whatever the grid shows (#897). */
export const ifEmpty = (lane: Change["lane"], bar: number, cell: BarLayout["cells"][number], hit: Hit): Change => ({
  ...onTile(lane, bar, cell, hit), span: [cell.length, TICKS],
});
/** Clears every hit under a tile. */
export const clearTile = (lane: Change["lane"], bar: number, cell: BarLayout["cells"][number]): Change => ({
  lane, bar, step: cell.step, index: cell.index, hit: null, span: [cell.length, TICKS],
});
/** Changes a hit where it is, also off the tiles' starts. */
export const onHit = (h: GridHit, change: Partial<Hit>): Change => ({
  lane: h.piece < 0 ? { piece: null, add: -h.piece } : { piece: h.piece, add: null },
  bar: h.bar,
  step: [1, h.at[1]],
  index: h.at[0],
  voice: h.voice,
  existing: true,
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

/** The changes `op` makes to one tile. Adding never touches a hit that is there. A click on a tile
 * asks for an accent or ghost note also when an undo has just taken it out; with `existing` it stays out. */
export function tileChanges(
  op: Op, lane: Change["lane"], bar: number, cell: BarLayout["cells"][number], hits: readonly GridHit[], level: DynamicName, existing = false,
): Change[] {
  const change = (h: GridHit, hit: Hit): Change => ({ ...onHit(h, hit), existing });
  const set = (hit: Hit) => (hits.length > 0 ? hits.map((h) => change(h, hit)) : [onTile(lane, bar, cell, hit)]);
  const normal: Hit = { dynamic: level, accent: false, ghost: false };
  switch (op) {
    case "add":
      // Also where the grid shows a hit: right after an undo it may be gone (#897).
      return [ifEmpty(lane, bar, cell, normal)];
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

/** The grid as it will be once `changes` are written, to show them at once. */
export function applied(grid: Grid, changes: readonly Change[]): Grid {
  if (changes.length === 0) return grid;
  const hits: Array<GridHit | null> = [...grid.hits];
  // The hits of a sound in a bar, by their place in `hits`.
  const places = new Map<string, number[]>();
  hits.forEach((h, k) => {
    const key = `${h!.bar}:${h!.piece}`;
    const list = places.get(key);
    if (list) list.push(k);
    else places.set(key, [k]);
  });
  for (const { lane, bar, step, index, hit, span, voice, from } of changes) {
    const piece = pieceOf(lane);
    if (piece === null) continue;
    const at: [number, number] = [index * step[0], step[1]];
    const start = tickOf({ at });
    const end = start + (span ? (span[0] * TICKS) / span[1] : 0);
    const key = `${bar}:${piece}`;
    const list = places.get(key) ?? [];
    const there = list.filter((k) => {
      const h = hits[k];
      if (!h || (voice !== undefined && h.voice !== voice)) return false;
      const t = tickOf(h);
      return Math.abs(t - start) < 1e-9 || (t > start && t < end - 1e-9);
    });
    if (!hit) for (const k of there) hits[k] = null;
    else if (there.length > 0 && span) continue;
    else if (there.length > 0) hits[there[0]!] = { ...hits[there[0]!]!, ...hit };
    else {
      places.set(key, [...list, hits.length]);
      hits.push({ bar, at, piece, voice: voice ?? from?.voice ?? 0, note: "", ...hit });
    }
  }
  return { ...grid, hits: hits.filter((h) => h !== null) };
}
