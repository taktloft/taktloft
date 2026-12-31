// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Asking the engine for the grid: when the track or step size changes, and after edits (not
// after every keystroke).

import { batch, createEffect, on, onCleanup } from "solid-js";
import type { DrumGrid as Grid } from "../bridge/api";
import { whenIdle } from "../widgets/edit-sections";
import { api } from "./api";
import type { StatePart } from "./state";
import type { CursorPart } from "./cursor";

export function createLoading(ctx: StatePart & CursorPart) {
  const { dom, setInspection, stepId, grid, setGrid, shown, followCursor, step, placeCursor } = ctx;

  // Asked again when edits pause, not after every keystroke (see INSPECT_DELAY_MS).
  let cancel: (() => void) | undefined;
  const later = () => {
    cancel?.();
    cancel = whenIdle(() => void reload());
  };
  onCleanup(() => cancel?.());
  let generation = 0;
  /** Edits under way, shown before they are written: what the engine has is older than what is
   * shown until the last of them is written, so nothing is read meanwhile. */
  let held = 0;
  const hold = () => {
    held++;
    generation++;
  };
  const release = () => held--;
  const isHeld = () => held > 0;
  async function reload(): Promise<void> {
    if (!api || held > 0) return;
    const mine = ++generation;
    try {
      const index = shown();
      const found = index === null ? null : await api.inspectTrackBar(index, 0);
      const drums = found?.track?.instrument.kind === "drums" ? found.track : null;
      const next = drums
        ? await api.drumGrid({ track: drums.id, firstBar: 0, bars: 1_000_000, step: step() })
        : null;
      if (mine !== generation) return;
      // A lane or beat can get other cells: one that had the focus gives it to its successor.
      const focused = dom.root.ownerDocument.activeElement as HTMLElement | null;
      const cell = focused?.classList.contains("drumgrid-cell") && dom.root.contains(focused) ? { ...focused.dataset } : null;
      batch(() => {
        setInspection(found);
        setGrid(next);
      });
      if (cell && !dom.root.contains(dom.root.ownerDocument.activeElement)) {
        // The first hit of a new sound makes its lane a kit piece's.
        const piece = next?.pieces.find((p) => `m${p.midi}` === cell.lane);
        const lane = piece ? `p${piece.index}` : cell.lane;
        dom.root.querySelector<HTMLElement>(`.drumgrid-cell[data-lane="${lane}"][data-bar="${cell.bar}"][data-step="${cell.step}"]`)?.focus({ preventScroll: true });
      }
    } catch {
      if (mine === generation) setGrid(null);
    }
    placeCursor(false);
  }

  createEffect(
    on([stepId, shown], () => {
      void reload();
    }),
  );
  if (api) {
    const offTarget = api.onTargetChange(() => {
      followCursor();
      placeCursor(true);
      later();
    });
    const offChange = api.onChange(later);
    onCleanup(() => {
      offTarget();
      offChange();
    });
  }

  /** What `work` answers with `on` as the grid, whatever is shown. */
  function workedOut<T>(on: Grid, work: () => T): T {
    return batch(() => {
      const was = grid();
      setGrid(on);
      try {
        return work();
      } finally {
        setGrid(was);
      }
    });
  }
  /** The whole grid of a track, as the song is now. */
  const read = (id: string) => api!.drumGrid({ track: id, firstBar: 0, bars: 1_000_000, step: step() });

  /** Cancels a reload that is waiting for the edits to pause (a reload follows at once). */
  const cancelLater = () => cancel?.();

  return { reload, read, workedOut, cancelLater, hold, release, isHeld };
}

export type LoadingPart = ReturnType<typeof createLoading>;
