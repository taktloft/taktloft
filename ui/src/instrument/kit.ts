// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum kit of the instrument panel: its drums and cymbals seen from the drummer's seat, and
// the sounds each can make (General MIDI numbers, the usual one first).

import { m } from "../i18n";

export interface Pad {
  id: string;
  name: () => string;
  /** The middle and the radius, in a box of 520 × 200. */
  x: number;
  y: number;
  r: number;
  cymbal?: boolean;
  sounds: ReadonlyArray<{ midi: number; name: () => string }>;
}

export const KIT_WIDTH = 520;
export const KIT_HEIGHT = 200;

export const PADS: readonly Pad[] = [
  {
    id: "crash",
    name: () => m.kitCrash(),
    x: 120,
    y: 42,
    r: 40,
    cymbal: true,
    sounds: [
      { midi: 49, name: () => m.kitSoundCrash() },
      { midi: 55, name: () => m.kitSoundSplash() },
      { midi: 52, name: () => m.kitSoundChina() },
    ],
  },
  {
    id: "hihat",
    name: () => m.kitHihat(),
    x: 52,
    y: 104,
    r: 34,
    cymbal: true,
    sounds: [
      { midi: 42, name: () => m.kitSoundClosed() },
      { midi: 46, name: () => m.kitSoundOpen() },
      { midi: 44, name: () => m.kitSoundPedal() },
    ],
  },
  {
    id: "tom1",
    name: () => m.kitTom({ number: 1 }),
    x: 214,
    y: 52,
    r: 32,
    sounds: [
      { midi: 48, name: () => m.kitSoundMid() },
      { midi: 50, name: () => m.kitSoundHigh() },
    ],
  },
  {
    id: "tom2",
    name: () => m.kitTom({ number: 2 }),
    x: 292,
    y: 52,
    r: 32,
    sounds: [
      { midi: 47, name: () => m.kitSoundMid() },
      { midi: 45, name: () => m.kitSoundLow() },
    ],
  },
  {
    id: "snare",
    name: () => m.kitSnare(),
    x: 136,
    y: 138,
    r: 38,
    sounds: [
      { midi: 38, name: () => m.kitSoundHit() },
      { midi: 37, name: () => m.kitSoundSideStick() },
      { midi: 40, name: () => m.kitSoundElectric() },
    ],
  },
  {
    id: "kick",
    name: () => m.kitKick(),
    x: 250,
    y: 146,
    r: 48,
    sounds: [
      { midi: 36, name: () => m.kitSoundKick({ number: 1 }) },
      { midi: 35, name: () => m.kitSoundKick({ number: 2 }) },
    ],
  },
  {
    id: "floortom",
    name: () => m.kitFloorTom(),
    x: 366,
    y: 138,
    r: 42,
    sounds: [
      { midi: 43, name: () => m.kitSoundHigh() },
      { midi: 41, name: () => m.kitSoundLow() },
    ],
  },
  {
    id: "ride",
    name: () => m.kitRide(),
    x: 404,
    y: 46,
    r: 42,
    cymbal: true,
    sounds: [
      { midi: 51, name: () => m.kitSoundBow() },
      { midi: 53, name: () => m.kitSoundBell() },
      { midi: 59, name: () => m.kitSoundEdge() },
    ],
  },
  { id: "crash2", name: () => m.kitCrash2(), x: 480, y: 108, r: 34, cymbal: true, sounds: [{ midi: 57, name: () => m.kitSoundCrash() }] },
];

/** The sound a click on a pad enters until another is chosen: the first one the track's kit
 * has, else the usual one (which the click adds to the kit). */
export function usualSound(pad: Pad, kit: ReadonlySet<number>): number {
  const own = pad.sounds.find((s) => kit.has(s.midi)) ?? pad.sounds[0];
  return own?.midi ?? 0;
}

const ON_PADS = new Set(PADS.flatMap((pad) => pad.sounds.map((s) => s.midi)));

/** The sounds of a track's kit that no pad has (a cowbell), each once. */
export function otherSounds(pieces: ReadonlyArray<{ midi: number; name: string }>): { midi: number; name: string }[] {
  const seen = new Set(ON_PADS);
  return pieces.filter((piece) => !seen.has(piece.midi) && seen.add(piece.midi)).map(({ midi, name }) => ({ midi, name: name.replace(/ \(hit\)$/i, "") }));
}
