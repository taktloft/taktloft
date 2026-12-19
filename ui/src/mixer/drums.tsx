// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { createSignal, createMemo, createEffect, on, onCleanup, onMount } from "solid-js";
import { editorApi } from "../editor-api";
import type { DrumGrid } from "../bridge/api";
import { whenIdle } from "../widgets/edit-sections";
import { drumRows } from "../widgets/drumrows";
import { routing, BUS } from "./routing";

// Materialise kit outputs only when the mixer first needs them. Keep configured
// returns when folding so that collapsing never changes the sound.
export function DrumStrips(props: { track: number }) {
  const c = routing(),
    app = c.app;
  const [grid, setGrid] = createSignal<DrumGrid | null>(null);
  let generation = 0,
    cancel: (() => void) | undefined;
  async function reload() {
    const current = ++generation;
    try {
      const api = editorApi();
      const id = (await api.inspectTrackBar(props.track, 0))?.track?.id;
      if (!id) return;
      const next = await api.drumGrid({ track: id, step: [1, 16], firstBar: 0, bars: 1_000_000 });
      if (current === generation) setGrid(next);
    } catch (e) {
      if (current === generation) app.actions.showMessage(String(e));
    }
  }
  function later() {
    cancel?.();
    cancel = whenIdle(() => void reload());
  }
  onMount(() => {
    void reload();
    onCleanup(editorApi().onChange(later));
  });
  createEffect(
    on(() => [app.state.song.fileName, app.state.song.title, app.state.song.tracks.length], later, { defer: true }),
  );
  onCleanup(() => {
    cancel?.();
    generation++;
  });
  const count = createMemo(() => {
    const n = new Map<number, number>();
    for (const hit of grid()?.hits ?? []) n.set(hit.piece, (n.get(hit.piece) ?? 0) + 1);
    return n;
  });
  const { laneList } = drumRows(grid, count);
  const rows = createMemo(() =>
    laneList().map((l) => ({ ...l, channel: l.piece === null ? l.midi : grid()!.pieces[l.piece].key })),
  );
  createEffect(
    on(rows, (lanes) => {
      if (!lanes.length) return;
      void c.edit((r) => {
        for (const row of lanes) {
          const pair = 128 + row.channel;
          if (r.buses.some((b) => b.port?.track === props.track && b.port.pair === pair)) continue;
          const id = Array.from({ length: 128 }, (_, i) => BUS + 16 + i).find((i) => !r.buses.some((b) => b.id === i));
          if (id === undefined) {
            app.actions.showMessage("128 outputs");
            break;
          }
          const d = r.drums?.find((d) => d.track === props.track && d.key === row.channel);
          r.buses.push({
            id,
            port: { track: props.track, pair, label: row.label },
            name: row.label,
            db: d?.db ?? 0,
            pan: 0,
            mute: d?.mute ?? false,
            solo: d?.solo ?? false,
          });
          if (d) {
            if (d.color) (r.styles ??= []).push({ id, color: d.color });
            d.db = 0;
            d.solo = false;
            d.mute = false;
          }
          r.sends.push({ from: id, to: props.track, key: null, db: 0, group: true });
        }
      });
    }),
  );
  return null;
}
