// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What an edit of a curve's points writes, in the automation panel and on the score. An edit is a
// plan: it works the curve's new points out from those it is given, which are the song's, not those
// shown (after an undo the old ones are shown for a moment, #904, #908).

import type { Changes } from "../bridge/api";
import type { AutomationData, Lane, LaneTarget, Rat } from "../bridge/automation";
import type { SongChange } from "../editor-api";
import { type Knot, Timeline, toPlace } from "./curve";

export interface UiPoint extends Knot {
  /** "" for a point that doesn't exist yet. */
  id: string;
  /** Tempo points: the beat's length in whole notes. */
  unit?: Rat;
}

/** Whose points: the tempo's, or the lane's with this target. */
export interface Curve {
  kind: "tempo" | "lane";
  target?: LaneTarget;
  trackId: string | null;
}

/** A curve's new points, from those it has (a point left as it is stays the same object; a new one
 * has no ID); null: nothing to do. */
export type Plan = (points: UiPoint[], tl: Timeline, song: AutomationData) => UiPoint[] | null;

export const tempoPoints = (d: AutomationData, tl: Timeline): UiPoint[] =>
  d.tempo.map((t) => ({
    id: t.id,
    time: tl.time(t.bar, t.offset),
    value: t.quartersPerMinute,
    shape: t.ramp ? "linear" : "step",
    unit: t.beatUnit,
  }));

export const lanePoints = (lane: Lane | undefined, tl: Timeline): UiPoint[] =>
  (lane?.points ?? []).map((p) => ({ id: p.id, time: tl.time(p.bar, p.offset), value: p.value, shape: p.shape }));

/** The change that gives a curve the points of `plan`, worked out from the song `d`; null: none. */
export function changeOf(d: AutomationData, row: Curve, plan: Plan): SongChange | null {
  const tl = new Timeline(d.bars, d.signatures);
  const { revision } = d;
  const lane = row.kind === "tempo" ? undefined : d.lanes.find((l) => l.target === row.target && l.track === row.trackId);
  if (row.trackId !== null && !d.tracks.includes(row.trackId)) return null;
  const was = row.kind === "tempo" ? tempoPoints(d, tl) : lanePoints(lane, tl);
  const next = plan(was, tl, d);
  if (!next) return null;
  const old = new Map(was.map((p) => [p.id, p]));
  const changed = next.filter((p) => {
    const o = old.get(p.id);
    return !o || o.time !== p.time || o.value !== p.value || o.shape !== p.shape;
  });
  const kept = new Set(next.map((p) => p.id));
  const gone = was.filter((p) => !kept.has(p.id));
  if (changed.length === 0 && gone.length === 0) return null;
  if (row.kind === "tempo") return tempoChange(d, tl, changed, gone);
  if (next.length === 0) return lane ? { automation: { op: "remove", lane: lane.id }, revision } : null;
  const points = [...next]
    .sort((a, b) => a.time - b.time)
    .map((p) => ({ id: p.id || undefined, ...toPlace(tl, p.time), value: Math.round(p.value * 1000) / 1000, shape: p.shape }));
  return { automation: { op: "put", target: row.target!, track: row.trackId ?? undefined, points }, revision };
}

/** Tempo points changed and removed, as one command and so one undo step. */
function tempoChange(d: AutomationData, tl: Timeline, changed: UiPoint[], gone: UiPoint[]): SongChange | null {
  const { revision } = d;
  const first = d.barIds[0];
  if (first === undefined) return null;
  const written = changed.map((p) => {
    const { bar, offset } = toPlace(tl, p.time);
    const unit = p.unit ?? [1, 4];
    const beats = Math.round((p.value / ((unit[0] / unit[1]) * 4)) * 100) / 100;
    return { id: p.id, bar: d.barIds[bar] ?? first, offset, tempo: { beatsPerMinute: beats, beatUnit: unit, ramp: p.shape === "linear" } };
  });
  // A new point (no ID yet) is an addition at its place, which the single form does.
  const added = written.find((p) => !p.id);
  if (added) return { set: { tempo: added.tempo, tempoOffset: added.offset }, bar: added.bar, revision };
  const tempoEdits: NonNullable<Changes["tempoEdits"]> = [
    ...gone.map((p) => ({ change: p.id, bar: first, tempo: null })),
    ...written.map(({ id, bar, offset, tempo }) => ({ change: id, bar, offset, tempo })),
  ];
  return { set: { tempoEdits }, bar: first, revision };
}
