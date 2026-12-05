// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The lanes and their groups: which sounds have a lane, in which order, which groups are
// collapsed, the rows and their heights, the marks of a collapsed group, and what "Add lane"
// offers.

import { createMemo, createSignal } from "solid-js";
import type { DrumGroupId } from "../bridge/api";
import { m } from "../i18n";
import { GROUPS, GROUP_ROW, type Group, type Lane, ROW, STANDARD, STRENGTH, cellAt, isPlain, shortName, tickOf } from "./model";
import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";

export function createLanes(ctx: StatePart & TilesPart) {
  const { grid, scrollY, layouts, hitCount } = ctx;

  /** The standard kit's lanes for this kit: each slot's piece (or new sound) and its name. A
   * Guitar Pro kit has several pieces per note (two kicks, a ride's edge and middle …): a slot
   * takes the plain one the song plays most, else the first plain one in its notes' order. */
  const standard = createMemo(() => {
    const g = grid();
    const out = new Map<string, string>();
    if (!g) return { keys: [] as string[], labels: out };
    const count = hitCount();
    const taken = new Set<number>();
    const keys: string[] = [];
    for (const s of STANDARD) {
      const free = g.pieces.filter((p) => s.midi.includes(p.midi) && !taken.has(p.index));
      const plain = free.filter((p) => isPlain(p.name));
      const candidates = plain.length > 0 ? plain : free;
      const played = candidates.filter((p) => count.has(p.index)).sort((a, b) => count.get(b.index)! - count.get(a.index)!);
      const byOrder = [...candidates].sort((a, b) => s.midi.indexOf(a.midi) - s.midi.indexOf(b.midi));
      const piece = played[0] ?? byOrder[0];
      let key: string | null = null;
      if (piece) {
        taken.add(piece.index);
        key = `p${piece.index}`;
      } else if (g.more.some((p) => p.midi === s.midi[0])) {
        key = `m${s.midi[0]}`;
      }
      if (key) {
        keys.push(key);
        out.set(key, s.label());
      }
    }
    return { keys, labels: out };
  });

  /** The group of a lane key's sound. */
  const groupOf = (key: string): DrumGroupId =>
    (key.startsWith("p") ? grid()?.pieces[Number(key.slice(1))]?.group : grid()?.more.find((p) => `m${p.midi}` === key)?.group) ?? "percussion";
  const midiOf = (key: string) => (key.startsWith("p") ? grid()?.pieces[Number(key.slice(1))]?.midi : Number(key.slice(1))) ?? -1;

  /** A lane by its key ("p<index>": a kit piece, "m<midi>": a sound the kit lacks), or null. */
  function laneOf(key: string, used: Set<number>): Lane | null {
    const g = grid()!;
    const label = standard().labels.get(key);
    if (key.startsWith("p")) {
      const piece = g.pieces[Number(key.slice(1))];
      if (!piece) return null;
      return { key, label: label ?? shortName(piece.name), title: piece.name, piece: piece.index, midi: piece.midi, group: piece.group ?? "percussion", add: null, removable: !used.has(piece.index) };
    }
    const gm = g.more.find((p) => `m${p.midi}` === key);
    if (!gm) return null;
    return { key, label: label ?? shortName(gm.name), title: m.drumGridNewSound({ name: gm.name }), piece: null, midi: gm.midi, group: gm.group ?? "percussion", add: gm.midi, removable: true };
  }

  /** The lane keys in order: the ones saved with the track, else the standard kit; then every
   * sound with a hit that isn't among them, so nothing is hidden. */
  const laneKeys = createMemo((): string[] => {
    const g = grid();
    if (!g) return [];
    // The sounds with hits, most played first.
    const count = hitCount();
    const playedKeys = [...count.keys()].sort((a, b) => count.get(b)! - count.get(a)!).map((i) => `p${i}`);
    if (g.lanes) {
      // The saved lanes, then the sounds with hits they lack.
      const keys = g.lanes.map((l) => ("piece" in l ? `p${l.piece}` : `m${l.midi}`));
      const seen = new Set(keys);
      return [...keys, ...playedKeys.filter((k) => !seen.has(k))];
    }
    // The standard kit, each other sound with hits next to its family (the toms by pitch, high
    // to low), the rest after them.
    const std = standard().keys;
    const extras = playedKeys.filter((k) => !std.includes(k));
    const family = groupOf;
    const keys: string[] = [];
    for (const [i, key] of std.entries()) {
      const f = family(key);
      if (f === "toms") {
        if (keys.some((k) => family(k) === "toms")) continue;
        const toms = [...std, ...extras].filter((k) => family(k) === "toms");
        keys.push(...toms.sort((a, b) => midiOf(b) - midiOf(a)));
        continue;
      }
      keys.push(key);
      // After the family's last standard lane, its other sounds.
      if (f && !std.slice(i + 1).some((k) => family(k) === f)) keys.push(...extras.filter((k) => family(k) === f));
    }
    return [...keys, ...extras.filter((k) => !keys.includes(k))];
  });
  /** Every lane, in the order of the saved setup (or the standard), before grouping. */
  const laneList = createMemo((): Lane[] => {
    if (!grid()) return [];
    const used = new Set(grid()!.hits.map((h) => h.piece));
    const list = laneKeys().flatMap((key) => laneOf(key, used) ?? []);
    // No two lanes show the same name and number (issue #338, point 2): a kit can have two
    // pieces with one note, both with hits. The later one shows its full name, else a count.
    const shown = new Set<string>();
    return list.map((lane) => {
      let label = lane.label;
      if (shown.has(`${label}|${lane.midi}`) && lane.piece !== null) label = grid()!.pieces[lane.piece].name;
      for (let n = 2; shown.has(`${label}|${lane.midi}`); n++) label = `${lane.label} (${n})`;
      shown.add(`${label}|${lane.midi}`);
      return label === lane.label ? lane : { ...lane, label };
    });
  });

  /** The groups shown collapsed: the saved ones, and the change being saved until the grid
   * answers (so a click folds at once). */
  const [pendingCollapsed, setPendingCollapsed] = createSignal<DrumGroupId[] | null>(null);
  const collapsedIds = () => new Set(pendingCollapsed() ?? grid()?.collapsed ?? []);
  /** The groups with their lanes: in the order of their first saved lane, else of a drum set. */
  const groups = createMemo((): Group[] => {
    const byGroup = new Map<DrumGroupId, Lane[]>();
    for (const lane of laneList()) {
      const list = byGroup.get(lane.group);
      if (list) list.push(lane);
      else byGroup.set(lane.group, [lane]);
    }
    const order = grid()?.lanes ? [...byGroup.keys()] : GROUPS.map((g) => g.id).filter((id) => byGroup.has(id));
    const collapsed = collapsedIds();
    let top = 0;
    return order.map((id) => {
      const list = byGroup.get(id)!;
      const isCollapsed = collapsed.has(id);
      const height = GROUP_ROW + (isCollapsed ? 0 : list.length * ROW);
      const group = { id, lanes: list, collapsed: isCollapsed, top, height };
      top += height;
      return group;
    });
  });
  /** Every lane, grouped. */
  const allLanes = createMemo(() => groups().flatMap((g) => g.lanes));
  /** The lanes shown (those of expanded groups), top to bottom: the rows of the cells. */
  const lanes = createMemo(() => groups().flatMap((g) => (g.collapsed ? [] : g.lanes)));
  /** Where each shown lane's row starts, in px under the ruler. */
  const laneTops = createMemo(() => groups().flatMap((g) => (g.collapsed ? [] : g.lanes.map((_, k) => g.top + GROUP_ROW + k * ROW))));
  const rowsHeight = () => groups().reduce((sum, g) => sum + g.height, 0);
  /** The rows of a bar's cells: a group's band row, then its lanes. */
  const rows = createMemo(() => groups().flatMap((g) => [{ group: g, lane: null as Lane | null }, ...(g.collapsed ? [] : g.lanes.map((lane) => ({ group: g, lane })))]));
  /** What "Add lane" offers: the kit's other pieces, and the General MIDI sounds it lacks; never
   * a note that has a lane already, and each note once, since the player plays a note the same
   * whichever piece it is written with (issue #338, point 2). */
  const offers = createMemo(() => {
    const g = grid();
    if (!g) return { kit: [], more: [] };
    const taken = new Set(allLanes().map((l) => l.midi));
    const once = (midi: number) => {
      if (taken.has(midi)) return false;
      taken.add(midi);
      return true;
    };
    // Of a note's pieces, the plain one (without a manner of playing in its name) is offered.
    const plainFirst = [...g.pieces].sort((a, b) => Number(isPlain(b.name)) - Number(isPlain(a.name)));
    const offered = new Set(plainFirst.filter((p) => once(p.midi)).map((p) => p.index));
    return {
      kit: g.pieces
        .filter((p) => offered.has(p.index))
        .map((p) => ({ key: `p${p.index}`, name: p.name, label: standard().labels.get(`p${p.index}`), midi: p.midi, group: p.group })),
      more: g.more.filter((p) => once(p.midi)).map((p) => ({ key: `m${p.midi}`, name: p.name, label: standard().labels.get(`m${p.midi}`), midi: p.midi, group: p.group })),
    };
  });

  /** The marks of a collapsed group's band: per bar, the steps where one of its sounds has a
   * hit, with the strongest velocity there. */
  const marks = createMemo(() => {
    const out = new Map<DrumGroupId, Map<number, Map<number, number>>>();
    const groupOfPiece = new Map<number, DrumGroupId>();
    for (const g of groups()) if (g.collapsed) for (const l of g.lanes) if (l.piece !== null) groupOfPiece.set(l.piece, g.id);
    for (const h of grid()?.hits ?? []) {
      const id = groupOfPiece.get(h.piece);
      const layout = layouts()[h.bar];
      if (!id || !layout) continue;
      const cell = cellAt(layout, tickOf(h));
      if (cell < 0) continue;
      let bars = out.get(id);
      if (!bars) out.set(id, (bars = new Map()));
      let steps = bars.get(h.bar);
      if (!steps) bars.set(h.bar, (steps = new Map()));
      steps.set(cell, Math.max(steps.get(cell) ?? 0, STRENGTH[h.dynamic]));
    }
    return out;
  });

  /** The group whose header is pinned at the top while its lanes scroll under it. */
  const pinned = createMemo(() => {
    const y = scrollY();
    return groups().find((g) => !g.collapsed && g.top < y && g.top + g.height > y + GROUP_ROW)?.id ?? null;
  });
  /** The group whose header has the pointer or the keyboard focus (its band shows it too). */
  const [hoverGroup, setHoverGroup] = createSignal<DrumGroupId | null>(null);
  const [focusGroup, setFocusGroup] = createSignal<DrumGroupId | null>(null);

  return {
    groupOf, midiOf, setPendingCollapsed, collapsedIds, groups, allLanes, lanes, laneTops, rowsHeight,
    rows, offers, marks, pinned, hoverGroup, setHoverGroup, setFocusGroup, focusGroup,
  };
}

export type LanesPart = ReturnType<typeof createLanes>;
