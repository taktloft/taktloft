// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the drum grid's parts share: the sizes, the steps and kits, the groups, and the shapes of
// a bar's layout, a lane and a group.

import { DYNAMIC_NAMES, type DrumGroupId, type DynamicName, type DrumGrid as Grid } from "../bridge/api";
import { m } from "../i18n";

/** Time in a bar, in ticks of 1/96 of a whole note: every cell of every step size (1/8 … 1/32,
 * 1/12, 1/24) starts on a whole tick. */
export const TICKS = 96;

export const QUARTER = TICKS / 4;

/** The straight step that goes with a step size (eighths with eighth triplets), and the
 * division of a triplet step's beats (0: a straight step). */
export const straightOf = (d: number) => (d === 12 ? 8 : d === 24 ? 16 : d);

const tripletOf = (d: number) => (d === 12 ? 3 : d === 24 ? 6 : 0);

/** A tile of a bar (issue #338): where it starts and how long it is (ticks), where it is drawn
 * (px from the bar's left edge), the step its hit is written with and its index there, the beat
 * it is in and how that beat is divided (3 or 6: a triplet, 0: straight). */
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
export function layoutBar(bar: Grid["bars"][number], d: number, session: (q: number) => number | undefined): BarLayout {
  const ticks = Math.round((TICKS * bar.timeSignature[0]) / bar.timeSignature[1]);
  // Every quarter is as wide as on the step's own grid.
  const quarterW = (d / 4) * STEP_W;
  const px = (t: number) => (t / QUARTER) * quarterW;
  const straight = straightOf(d);
  const cells: Cell[] = [];
  const beats: BeatView[] = [];
  const push = (start: number, length: number, division: number, beat: number) => {
    const sd = division === 3 ? 12 : division === 6 ? 24 : straight;
    cells.push({ start, length, x: px(start), w: px(length), step: [1, sd], index: Math.round(start / (TICKS / sd)), beat, division });
  };
  const divisions = bar.division ?? [];
  if (divisions.length > 0) {
    divisions.forEach((detected, q) => {
      const own = session(q);
      // The song's triplets show as triplets; straight notes as straight cells; an empty beat
      // as switched in this session, else as the step size says.
      let division: number;
      if (detected === 3 || detected === 6) division = own === 6 ? 6 : detected;
      else if (detected === 1) division = 0;
      else division = own ?? tripletOf(d);
      beats.push({ x: px(q * QUARTER), w: quarterW, division, detected, session: division > 0 && detected !== 3 && detected !== 6 });
      const n = division || straight / 4;
      for (let i = 0; i < n; i++) push(q * QUARTER + (i * QUARTER) / n, QUARTER / n, division, q);
    });
  } else {
    const size = TICKS / straight;
    const beatTicks = TICKS / bar.timeSignature[1];
    for (let t = 0; t + size <= ticks; t += size) push(t, size, 0, Math.floor(t / beatTicks));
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
  { id: "16", step: [1, 16], label: () => "1/16" },
  { id: "8", step: [1, 8], label: () => "1/8" },
  { id: "32", step: [1, 32], label: () => "1/32" },
  { id: "12", step: [1, 12], label: () => "1/12" },
  { id: "24", step: [1, 24], label: () => "1/24" },
];

/** The standard kit, top to bottom as a drummer sees the kit: cymbals, hi-hat, toms, snare,
 * kick. Each lane plays the plain piece of its General MIDI notes the song plays most, else the
 * first one the track's kit has, else the first note (added to the kit with the first hit). */
export const STANDARD: Array<{ id: string; midi: number[]; label: () => string }> = [
  { id: "crash1", midi: [49], label: () => m.drumGridLaneCrash1() },
  { id: "crash2", midi: [57], label: () => m.drumGridLaneCrash2() },
  { id: "ride", midi: [51], label: () => m.drumGridLaneRide() },
  { id: "bell", midi: [53], label: () => m.drumGridLaneBell() },
  { id: "hiHat", midi: [42], label: () => m.drumGridLaneHiHat() },
  { id: "highTom", midi: [48, 50], label: () => m.drumGridLaneHighTom() },
  { id: "midTom", midi: [47, 45], label: () => m.drumGridLaneMidTom() },
  { id: "floorTom", midi: [41, 43], label: () => m.drumGridLaneFloorTom() },
  { id: "snare", midi: [38, 40], label: () => m.drumGridLaneSnare() },
  { id: "kick", midi: [36, 35], label: () => m.drumGridLaneKick() },
];

/** Sizes in CSS px: a step, the gap before a bar, a lane, a group's header, the ruler, the
 * lane names (wider than before the groups, for the chevron and the numbers). */
export const STEP_W = 22;

export const BAR_GAP = 8;

export const ROW = 21;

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

/** How strong a hit's colour is, in percent. */
export const STRENGTH: Record<DynamicName, number> = { ppp: 28, pp: 38, p: 48, mp: 58, mf: 70, f: 82, ff: 92, fff: 100 };

export const louder = (d: DynamicName, by: number): DynamicName =>
  DYNAMIC_NAMES[Math.max(0, Math.min(DYNAMIC_NAMES.length - 1, DYNAMIC_NAMES.indexOf(d) + by))];

/** A lane: a piece of the track's kit, or a sound of the General MIDI kit it lacks (`add`). */
export interface Lane {
  key: string;
  label: string;
  title: string;
  piece: number | null;
  /** Its General MIDI note, shown after its name (issue #338, point 6). */
  midi: number;
  /** The group of its drum or cymbal (issue #338). */
  group: DrumGroupId;
  add: number | null;
  /** Without hits: it can be hidden. */
  removable: boolean;
}

/** A cell of the grid by lane row and step counted through the whole song. */
export interface Spot {
  row: number;
  at: number;
}

/** The "Add lane" menu's entry that takes the lanes back to the standard kit. */
export const RESET = "reset";

/** Whether a piece is a sound in its plain form: a "(hit)", the ride's "(middle)", the closed
 * hi-hat, or a name without a manner of playing. */
export const isPlain = (name: string) => /\((hit|middle|closed)\)|^[^(]*$/.test(name);

/** A sound's name without "(hit)", the plain way to play it (the full name is the tooltip). */
export const shortName = (name: string) => name.replace(/\s*\(hit\)$/, "");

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
