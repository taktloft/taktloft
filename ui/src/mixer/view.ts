// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the mixer shows (#695): full strips (inserts, sends and output on every strip) or compact
// strips with the picked channel's blocks in a column beside them. The user's choice is kept;
// full strips show only when the panel is tall enough for all of their blocks. Each kind of block
// can be folded on all full strips, which then need less height.

import { createSignal } from "solid-js";

/** The blocks of a full strip that fold, from top to bottom. */
export const BLOCKS = ["input", "inserts", "sends", "output"] as const;
export type Block = (typeof BLOCKS)[number];

/** Layout px of a full strip (mixer.css) without these blocks: the name, pan, a fader long enough
 * to be worth the switch, the level. */
const FULL_BASE = 356;
/** One row of the inserts or the sends, with its gap, and the padding around the rows. */
const ROW = 25;
const PADDING = 10;
/** A block of one row (input, output), and what a folded block leaves. */
const SINGLE = 35;
const FOLDED = 22;
/** Below this width the column opens over the strips instead of beside them. */
const SHEET_WIDTH = 520;

/** The height a panel needs for full strips with this many rows and these blocks folded. */
export function fullHeight(insertRows: number, sendRows: number, folded: readonly Block[] = []): number {
  const heights: Record<Block, number> = {
    input: SINGLE,
    inserts: PADDING + ROW * insertRows,
    sends: PADDING + ROW * sendRows,
    output: SINGLE,
  };
  return BLOCKS.reduce((sum, block) => sum + (folded.includes(block) ? FOLDED : heights[block]), FULL_BASE);
}

/** Whether the column covers the strips in a panel this wide. */
export const columnCovers = (width: number): boolean => width > 0 && width < SHEET_WIDTH;

const KEY = "mixerView.v1";
interface Saved {
  full: boolean;
  column: boolean;
  folded: Block[];
}

function load(): Saved {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Saved>;
    const folded = Array.isArray(saved.folded) ? saved.folded : [];
    return {
      full: saved.full !== false,
      column: saved.column !== false,
      folded: BLOCKS.filter((block) => folded.includes(block)),
    };
  } catch {
    return { full: true, column: true, folded: [] };
  }
}

export function createMixerView(needed: (folded: readonly Block[]) => number) {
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
  const room = () => size().height >= needed(saved().folded);
  const without = (block: Block) => saved().folded.filter((b) => b !== block);
  const covers = () => columnCovers(size().width);
  const full = () => saved().full && room();
  return {
    setSize,
    room,
    full,
    /** What the user chose, also while there is no room for it. */
    wanted: () => saved().full,
    setWanted: (on: boolean) => save({ full: on }),
    /** The blocks that are folded on every full strip. */
    folded: () => saved().folded,
    fold: (block: Block, on: boolean) => save({ folded: on ? [...without(block), block] : without(block) }),
    /** Whether full strips still fit with this block unfolded. */
    unfolds: (block: Block) => size().height >= needed(without(block)),
    covers,
    column: () => !full() && (covers() ? sheet() : saved().column),
    setColumn: (open: boolean) => (covers() ? setSheet(open) : save({ column: open })),
  };
}
export type MixerView = ReturnType<typeof createMixerView>;
