// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the automation lanes give the mixer's controls now ("read" mode of a DAW). The mixer
// panel evaluates the lanes itself, with the copy of the curve shapes in `curve.ts`, at the
// playhead (once per status update while playing; at the cursor's bar while stopped), instead
// of asking the engine: it works without playback, and the lanes' data is what the automation
// panel already reads. A repeat's pass is not told apart (the value at a bar's place is the
// one of its lane there), which only differs in the stretch between the passes.

import { createEffect, createMemo, createSignal, on, onCleanup, onMount } from "solid-js";
import type { AppStore } from "../app/store";
import { editorApi } from "../editor-api";
import { whenIdle } from "../widgets/edit-sections";
import type { AutomationData, LaneTarget } from "../bridge/automation";
import { type Knot, Timeline, valueAt } from "../widgets/curve";
import { MAX_DB, MIN_DB } from "../widgets/fader";

/** The automated values of the controls, or null where a control has no lane. */
export interface Followed {
  /** The shown level in dB of a track (null: the master): the fader's trim plus the lane's dB. */
  volume(track: number | null, base: number, drum?: number): number | null;
  /** The lane's pan of a track. */
  busPan(track: number): number | null;
  pan(track: number): number | null;
}

/** The fader's level with the lane's decibels on top, as the engine adds them. */
export function withLane(base: number, lane: number): number {
  if (base <= MIN_DB || lane <= MIN_DB) return MIN_DB;
  return Math.min(MAX_DB, Math.max(MIN_DB, base + lane));
}

const key = (target: LaneTarget, track: number | null) => `${target}:${track ?? ""}`;

/** Follows the lanes for the mixer panel; call it in the panel's component. */
export function createFollowed(app: AppStore): Followed {
  const [data, setData] = createSignal<AutomationData | null>(null);
  const [cursor, setCursor] = createSignal<number | null>(null);
  let generation = 0;
  let cancel: (() => void) | undefined;

  async function reload(): Promise<void> {
    const mine = ++generation;
    try {
      const next = await app.transport.automation();
      if (mine === generation) setData(next);
    } catch {
      // Without lane data the controls show their own values.
    }
  }
  const later = () => {
    cancel?.();
    cancel = whenIdle(() => void reload());
  };

  onMount(() => {
    void reload();
    const api = editorApi();
    setCursor(api.cursorAt()?.bar ?? null);
    const offChange = api.onChange(later);
    const offTarget = api.onTargetChange(() => setCursor(api.cursorAt()?.bar ?? null));
    onCleanup(() => {
      cancel?.();
      offChange();
      offTarget();
    });
  });

  createEffect(
    on(() => [app.state.song.title, app.state.song.fileName, app.state.song.tracks.length], later, { defer: true }),
  );

  const timeline = createMemo(() => {
    const d = data();
    return d ? new Timeline(d.bars, d.signatures) : null;
  });

  /** The lanes' knots by target and track, in time order; only lanes with points. */
  const lanes = createMemo(() => {
    const d = data();
    const tl = timeline();
    const out = new Map<string, Knot[]>();
    if (!d || !tl) return out;
    for (const lane of d.lanes) {
      if (lane.points.length === 0) continue;
      const knots = lane.points.map((p) => ({ time: tl.time(p.bar, p.offset), value: p.value, shape: p.shape }));
      knots.sort((a, b) => a.time - b.time);
      out.set(key(lane.target, lane.trackIndex), knots);
    }
    return out;
  });

  /** Musical time of the playhead, or of the cursor's bar while stopped (the count-in too). */
  const time = createMemo<number | null>(() => {
    const tl = timeline();
    if (!tl) return null;
    const status = app.state.playback.status;
    if (status.state === "playing" && status.bar < tl.bars) return (tl.starts[status.bar] ?? 0) + status.offset;
    const bar = cursor();
    return bar !== null && bar < tl.bars ? (tl.starts[bar] ?? 0) : (tl.starts[0] ?? 0);
  });

  function at(target: LaneTarget, track: number | null): number | null {
    const knots = lanes().get(key(target, track));
    const t = time();
    if (!knots || t === null) return null;
    return valueAt(knots, t);
  }

  const busLanes = createMemo(
    () =>
      (JSON.parse(app.inserts.state().routing || "{}").parameters ?? []) as {
        plugin: string;
        track: number;
        points: Knot[];
      }[],
  );
  return {
    busPan(track) {
      const p = busLanes().find((p) => p.track === track && p.plugin === "builtin:pan");
      const v = p ? valueAt(p.points, time() ?? 0) : null;
      return v === null ? null : 2 * v - 1;
    },
    volume(track, base, drum) {
      const lane = at(
        drum !== undefined ? `drumVolume${drum}` : track === null ? "masterVolume" : "trackVolume",
        track,
      );
      return lane === null ? null : Math.round(withLane(base, lane) * 10) / 10;
    },
    pan(track) {
      const lane = at("trackPan", track);
      return lane === null ? null : Math.round(lane * 100) / 100;
    },
  };
}
