// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum bus: one strip per lane of the drum grid, always the same drums in the same order
// (#695). The strips are kept with the song (they have inserts, sends, a fader), so this keeps
// the kept ones in step with the lanes: a new lane gets a strip, a lane that is gone loses it.

import { createSignal, createMemo, createEffect, on, onCleanup, onMount } from "solid-js";
import { editorApi } from "../editor-api";
import type { DrumGrid } from "../bridge/api";
import { whenIdle } from "../widgets/edit-sections";
import { drumRows } from "../widgets/drumrows";
import { type DrumRow, syncDrumBuses } from "./drumbuses";
import { DRUM_PAIR } from "./routes";
import { routing } from "./routing";

/** Keeps the strips of the kit on `track` in step with its lanes. (Without a change `edit` does nothing.) */
export function DrumStrips(props: { track: number }) {
  const c = routing();
  const app = c.app;
  const [grid, setGrid] = createSignal<DrumGrid | null>(null);
  let generation = 0;
  let cancel: (() => void) | undefined;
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
  const { laneGroups } = drumRows(grid, count);
  const rows = createMemo((): DrumRow[] =>
    laneGroups().flatMap(([, lanes]) =>
      lanes.map((l) => ({
        label: l.label,
        pair: DRUM_PAIR + ((l.piece === null ? undefined : grid()?.pieces[l.piece]?.key) ?? l.midi),
      })),
    ),
  );
  createEffect(
    on(rows, (lanes) => {
      if (!lanes.length) return;
      c.setDrumLanes((all) => ({ ...all, [props.track]: lanes.map((l) => l.pair) }));
      const inserts = new Set(c.data().buses.filter((b) => c.list(b.id).length > 0).map((b) => b.id));
      c.edit((r) => {
        syncDrumBuses(r, props.track, lanes, inserts);
      });
    }),
  );
  return null;
}
