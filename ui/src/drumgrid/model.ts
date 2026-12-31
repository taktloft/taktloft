// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the drum grid's parts share: the sizes, the steps and kits, the groups, and the shapes of
// a bar's layout, a lane and a group.

import { DYNAMIC_NAMES, type DrumGroupId, type DynamicName, type DrumGrid as Grid } from "../bridge/api";
import { m } from "../i18n";

/** Time in a bar, in ticks of 1/192 of a whole note: every cell of every step size (1/1 … 1/64,
 * 1/3 … 1/96) starts on a whole tick. */
export const TICKS = 192;

export const QUARTER = TICKS / 4;

/** The straight step that goes with a step size (eighths with eighth triplets), and the
 * division of a triplet step's beats (0: a straight step). */
export const straightOf = (d: number) => (d % 3 === 0 ? (d * 2) / 3 : d);

const tripletOf = (d: number) => (d % 3 === 0 && d >= 12 ? d / 4 : 0);

/** A tile of a bar (issue #338): where it starts and how long it is (ticks), where it is drawn
 * (px from the bar's left edge), the step its hit is written with and its index there, the beat
 * it is in and how that beat is divided (3, 6, 12 or 24: a triplet, 0: straight). */
interface Cell {
  start: number;
  length: number;
  x: number;
  w: number;
  step: [number, number];
  index: number;
  beat: number;
  division: number;
}

/** A beat (quarter note) of a bar: how it is divided as shown, what its notes are (the engine's
 * `division`), and whether it is a triplet for this session only (still empty). */
interface BeatView {
  x: number;
  w: number;
  division: number;
  detected: number;
  session: boolean;
}

/** A bar of the grid: its tiles, width, length in ticks and quarter-note beats (none for bars
 * in eighths, 6/8 …). */
export interface BarLayout {
  cells: Cell[];
  width: number;
  ticks: number;
  beats: BeatView[];
}

/** Lays out a bar for a step of 1/`d`; `session(q)`: the division beat q got in this session. */
export function layoutBar(
  bar: Grid["bars"][number],
  d: number,
  session: (q: number) => number | undefined,
  width?: number,
): BarLayout {
  const ticks = Math.round((TICKS * bar.timeSignature[0]) / bar.timeSignature[1]);
  // Every quarter is as wide as on the step's own grid.
  const quarterW = width ?? (d / 4) * STEP_W;
  const px = (t: number) => (t / QUARTER) * quarterW;
  const straight = straightOf(d);
  const cells: Cell[] = [];
  const beats: BeatView[] = [];
  const push = (start: number, length: number, division: number, beat: number) => {
    const sd = division > 0 ? division * 4 : straight;
    cells.push({
      start,
      length,
      x: px(start),
      w: px(length),
      step: [1, sd],
      index: Math.round(start / (TICKS / sd)),
      beat,
      division,
    });
  };
  const divisions = bar.division ?? [];
  if (d < 8 || divisions.length === 0) {
    const size = TICKS / d,
      pulse = TICKS / bar.timeSignature[1];
    for (let t = 0; t < ticks; t += size) {
      const length = Math.min(size, ticks - t);
      cells.push({
        start: t,
        length,
        x: px(t),
        w: px(length),
        step: [1, d],
        index: Math.round(t / size),
        beat: Math.floor(t / pulse),
        division: tripletOf(d),
      });
    }
    for (let i = 0; i < bar.timeSignature[0]; i++)
      beats.push({ x: px(i * pulse), w: px(pulse), division: 0, detected: 0, session: false });
  } else {
    divisions.forEach((detected, q) => {
      const own = session(q);
      // The song's triplets show as triplets; straight notes as straight cells; an empty beat
      // as switched in this session, else as the step size says.
      let division: number;
      if (detected >= 3) division = Math.max(detected, own ?? 0, tripletOf(d));
      else if (detected === 1) division = 0;
      else division = own ?? tripletOf(d);
      beats.push({ x: px(q * QUARTER), w: quarterW, division, detected, session: division > 0 && detected < 3 });
      const n = division || straight / 4;
      for (let i = 0; i < n; i++) push(q * QUARTER + (i * QUARTER) / n, QUARTER / n, division, q);
    });
  }
  return { cells, width: px(ticks), ticks, beats };
}

/** The cell of a layout that time `t` (ticks) falls in, or -1. */
export function cellAt(layout: BarLayout, t: number): number {
  const cells = layout.cells;
  let lo = 0;
  let hi = cells.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (cells[mid].start <= t + 1e-9) lo = mid;
    else hi = mid - 1;
  }
  const c = cells[lo];
  return c && t >= c.start - 1e-9 && t < c.start + c.length - 1e-9 ? lo : -1;
}

/** Where a hit is in its bar, in ticks. */
export const tickOf = (h: { at: [number, number] }) => (h.at[0] * TICKS) / h.at[1];

export const STEPS: Array<{ id: string; step: [number, number]; label: () => string }> = [
  ...[1, 2, 4, 8, 16, 32, 64, 3, 6, 12, 24, 48, 96].map((d) => ({
    id: String(d),
    step: [1, d] as [number, number],
    label: () => "1/" + straightOf(d) + (d % 3 === 0 ? "t" : ""),
  })),
];

import type {Lane} from "../widgets/drumrows";
export {isPlain,shortName,STANDARD,type Lane} from "../widgets/drumrows";

/** Sizes in CSS px: a step, the gap before a bar, a lane, a group's header, the ruler, the
 * lane names (wider than before the groups, for the chevron and the numbers). */
export const STEP_W = 22;

export const BAR_GAP = 1;

/** The room before the first bar: half of the largest diamond, which stands on its line. */
export const FIRST_GAP = 12;

export const ROW = 26;

export const GROUP_ROW = 24;

export const RULER = 30;

export const HEAD = 172;

/** How far into the grid the line that shows where a dragged lane goes reaches. */
export const LANE_DROP_W = 300;

/** The groups, in the order of a drum set top to bottom (#311): the default order. */
export const GROUPS: Array<{ id: DrumGroupId; label: () => string }> = [
  { id: "crash", label: () => m.drumGridGroupCrash() },
  { id: "china", label: () => m.drumGridGroupChina() },
  { id: "splash", label: () => m.drumGridGroupSplash() },
  { id: "ride", label: () => m.drumGridGroupRide() },
  { id: "hiHat", label: () => m.drumGridGroupHiHat() },
  { id: "toms", label: () => m.drumGridGroupToms() },
  { id: "snare", label: () => m.drumGridGroupSnare() },
  { id: "kick", label: () => m.drumGridGroupKick() },
  { id: "percussion", label: () => m.drumGridGroupPercussion() },
];

export const groupRank = (id: DrumGroupId) => GROUPS.findIndex((g) => g.id === id);

export const groupLabel = (id: DrumGroupId) => GROUPS[groupRank(id)]?.label() ?? id;

/** The class that gives an element its group's colours (`--gc`, `--gt`). */
export const groupClass = (id: DrumGroupId) => `drumgrid-g g-${id.replace(/[A-Z]/g, (x) => `-${x.toLowerCase()}`)}`;

/** A group as shown: its lanes in order, whether collapsed, its rows' top (px under the ruler). */
export interface Group {
  id: DrumGroupId;
  lanes: Lane[];
  collapsed: boolean;
  top: number;
  height: number;
}

/** Bars made beyond the edges of the view, so scrolling and the arrows find cells there. */
export const BUFFER_PX = 400;

/** How strong the mark of a collapsed group's hit is, in percent. */
export const STRENGTH: Record<DynamicName, number> = {
  ppp: 28,
  pp: 38,
  p: 48,
  mp: 58,
  mf: 70,
  f: 82,
  ff: 92,
  fff: 100,
};

/** How large a hit's diamond is (its side, px), from a dot (ppp) to nearly the row's height. */
export const diamondSize = (d: DynamicName) => 6 + DYNAMIC_NAMES.indexOf(d) * 1.5;

/** The drum letters (issue #879): each enters a hit of the first of its General MIDI sounds that
 * has a lane, else that the kit has. */
export const LETTERS: Readonly<Record<string, readonly number[]>> = {
  c: [49, 57],
  r: [51, 59],
  h: [42],
  j: [46],
  u: [50, 48],
  i: [47, 45],
  o: [43, 41],
  s: [38, 40],
  k: [36, 35],
};

/** A cell of the grid by lane row and step counted through the whole song. */
export interface Spot {
  row: number;
  at: number;
}

/** The "Add lane" menu's entry that takes the lanes back to the standard kit. */
export const RESET = "reset";

/** A sound "Add lane" offers: its lane key, its kit name, for a standard lane that name, and
 * its General MIDI note. */
export interface Offer {
  key: string;
  name: string;
  label?: string;
  midi?: number;
  group?: DrumGroupId;
}

/** Whether every word of `query` is in the sound's names or its number (case does not matter). */
export function matches(offer: Offer, query: string): boolean {
  const text = `${offer.name} ${offer.label ?? ""} ${offer.midi ?? ""}`.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => text.includes(word));
}
