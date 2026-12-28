// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { createMemo } from "solid-js";
import type { DrumGrid, DrumGroupId } from "../bridge/api";
import { m } from "../i18n";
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
/** The groups in the order of a drum set, top to bottom (#311): the default order. */
export const GROUP_ORDER: readonly DrumGroupId[] = [
  "crash",
  "china",
  "splash",
  "ride",
  "hiHat",
  "toms",
  "snare",
  "kick",
  "percussion",
];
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

/** Whether a piece is a sound in its plain form: a "(hit)", the ride's "(middle)", the closed
 * hi-hat, or a name without a manner of playing. */
export const isPlain = (name: string) => /\((hit|middle|closed)\)|^[^(]*$/.test(name);

/** A sound's name without "(hit)", the plain way to play it (the full name is the tooltip). */
export const shortName = (name: string) => name.replace(/\s*\(hit\)$/, "");

export function drumRows(grid: () => DrumGrid | null, hitCount: () => Map<number, number>) {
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
      const played = candidates
        .filter((p) => count.has(p.index))
        .sort((a, b) => count.get(b.index)! - count.get(a.index)!);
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
    (key.startsWith("p")
      ? grid()?.pieces[Number(key.slice(1))]?.group
      : grid()?.more.find((p) => `m${p.midi}` === key)?.group) ?? "percussion";
  const midiOf = (key: string) =>
    (key.startsWith("p") ? grid()?.pieces[Number(key.slice(1))]?.midi : Number(key.slice(1))) ?? -1;

  /** A lane by its key ("p<index>": a kit piece, "m<midi>": a sound the kit lacks), or null. */
  function laneOf(key: string, used: Set<number>): Lane | null {
    const g = grid()!;
    const label = standard().labels.get(key);
    if (key.startsWith("p")) {
      const piece = g.pieces[Number(key.slice(1))];
      if (!piece) return null;
      return {
        key,
        label: label ?? shortName(piece.name),
        title: piece.name,
        piece: piece.index,
        midi: piece.midi,
        group: piece.group ?? "percussion",
        add: null,
        removable: !used.has(piece.index),
      };
    }
    const gm = g.more.find((p) => `m${p.midi}` === key);
    if (!gm) return null;
    return {
      key,
      label: label ?? shortName(gm.name),
      title: m.drumGridNewSound({ name: gm.name }),
      piece: null,
      midi: gm.midi,
      group: gm.group ?? "percussion",
      add: gm.midi,
      removable: true,
    };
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
      if (shown.has(`${label}|${lane.midi}`) && lane.piece !== null) label = grid()?.pieces[lane.piece]?.name ?? label;
      for (let n = 2; shown.has(`${label}|${lane.midi}`); n++) label = `${lane.label} (${n})`;
      shown.add(`${label}|${lane.midi}`);
      return label === lane.label ? lane : { ...lane, label };
    });
  });

  /** The lanes by group, in the order shown: the groups by their first saved lane, else as in a
   * drum set. The drum grid and the mixer's drum bus both show these. */
  const laneGroups = createMemo((): Array<[DrumGroupId, Lane[]]> => {
    const byGroup = new Map<DrumGroupId, Lane[]>();
    for (const lane of laneList()) {
      const list = byGroup.get(lane.group);
      if (list) list.push(lane);
      else byGroup.set(lane.group, [lane]);
    }
    const order = grid()?.lanes ? [...byGroup.keys()] : GROUP_ORDER.filter((id) => byGroup.has(id));
    return order.map((id) => [id, byGroup.get(id) ?? []]);
  });

  return { standard, laneGroups, groupOf, midiOf };
}
