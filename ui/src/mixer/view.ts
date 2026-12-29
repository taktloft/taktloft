// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the mixer shows (#695): full strips (inserts, sends and output on every strip) or compact
// strips with the picked channel's blocks in a column beside them. The user's choice is kept;
// full strips show only when the panel is tall enough for all of their blocks.

import { createSignal } from "solid-js";

/** Layout px of a full strip (mixer.css): everything but the insert and send rows (its padding,
 * the name, the input and output blocks, pan, a fader long enough to be worth the switch, the level). */
const FULL_BASE = 446;
/** One row of the inserts or the sends, with its gap. */
const ROW = 25;
/** Below this width the column opens over the strips instead of beside them. */
const SHEET_WIDTH = 520;

/** The height a panel needs for full strips with this many rows. */
export const fullHeight = (insertRows: number, sendRows: number): number => FULL_BASE + ROW * (insertRows + sendRows);

/** Whether the column covers the strips in a panel this wide. */
export const columnCovers = (width: number): boolean => width > 0 && width < SHEET_WIDTH;

const KEY = "mixerView.v1";
interface Saved {
  full: boolean;
  column: boolean;
}

function load(): Saved {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Saved>;
    return { full: saved.full !== false, column: saved.column !== false };
  } catch {
    return { full: true, column: true };
  }
}

export function createMixerView(needed: () => number) {
  const [saved, setSaved] = createSignal(load());
  const [size, setSize] = createSignal({ width: 0, height: 0 });
  // Over the strips the column is opened for a moment: it isn't remembered.
  const [sheet, setSheet] = createSignal(false);
  function save(patch: Partial<Saved>): void {
    setSaved({ ...saved(), ...patch });
    try {
      localStorage.setItem(KEY, JSON.stringify(saved()));
    } catch {
      // Only a preference.
    }
  }
  const room = () => size().height >= needed();
  const covers = () => columnCovers(size().width);
  const full = () => saved().full && room();
  return {
    setSize,
    room,
    full,
    /** What the user chose, also while there is no room for it. */
    wanted: () => saved().full,
    setWanted: (on: boolean) => save({ full: on }),
    covers,
    column: () => !full() && (covers() ? sheet() : saved().column),
    setColumn: (open: boolean) => (covers() ? setSheet(open) : save({ column: open })),
  };
}
export type MixerView = ReturnType<typeof createMixerView>;
