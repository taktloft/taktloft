// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The mix of the second round of mock-ups for #695 (between a hardware desk and the plain
// look): the demo song's tracks with an open drum bus, a group bus, two effect channels and
// the master, while playing. Levels in decibels.

import { icon } from "../data.mjs";
export { icon };

const GUITAR = "rgb(214 88 66)";
const DRUMS = "rgb(82 132 232)";

/** The fader's scale, as the app has it: decibels and their place in percent. */
export const MARKS = [
  [10, 100],
  [5, 87],
  [0, 75],
  [-5, 66],
  [-10, 58],
  [-20, 42],
  [-30, 28],
  [-40, 16],
  [-100, 0],
];
export function place(db) {
  const i = MARKS.findIndex(([d]) => db >= d);
  if (i <= 0) return i === 0 ? 100 : 0;
  const [hi, a] = MARKS[i - 1];
  const [lo, b] = MARKS[i];
  return b + ((db - lo) / (hi - lo)) * (a - b);
}
export const text = (db) => (db <= -100 ? "−∞" : (db > 0 ? "+" : "") + db.toFixed(1).replace("-", "−"));
export const panText = (p) => (p === 0 ? "C" : (p < 0 ? "L" : "R") + Math.abs(p));

const ch = (name, kind, color, rest) => ({
  name, kind, color, icon: "guitar", db: 0, pan: 0, trim: 0, inserts: [], sends: [], out: "Master", level: [-100, -100], ...rest,
});
export const channels = [
  ch("Guitar 1", "track", GUITAR, {
    selected: true, about: "Guitar, 6 strings", db: -2, pan: -35, out: "Guitars", level: [-9, -13],
    inserts: [{ name: "DI", on: true }, { name: "Amp", on: true }],
    sends: [{ to: "Reverb", db: -12 }, { to: "Delay", db: -18, pre: true }],
  }),
  ch("Guitar 2", "track", GUITAR, {
    about: "Guitar, 6 strings", db: -3.5, pan: 35, out: "Guitars", level: [-15, -11],
    inserts: [{ name: "Amp", on: true }], sends: [{ to: "Reverb", db: -15 }],
  }),
  ch("Guitars", "bus", "rgb(238 127 166)", { icon: "bus", about: "Bus", db: -1, level: [-7, -8], inserts: [{ name: "Compressor", on: false }] }),
  ch("Bass", "track", "rgb(224 160 64)", {
    about: "Bass, 4 strings", db: -4, trim: 2, mute: true, inserts: [{ name: "Compressor", on: true }],
  }),
  ch("Drums", "drums", DRUMS, { icon: "drums", about: "Drum bus", open: true, db: 0, level: [-3.5, -5], sends: [{ to: "Reverb", db: -20 }] }),
  ch("Kick", "drum", DRUMS, { icon: "drums", parent: "Drums", db: 1.5, out: "Drums", level: [-6, -6] }),
  ch("Snare", "drum", DRUMS, { icon: "drums", parent: "Drums", db: -2, pan: 8, out: "Drums", level: [-13, -12], sends: [{ to: "Reverb", db: -9 }] }),
  ch("Reverb", "fx", "rgb(143 195 90)", { icon: "sliders", about: "Effect channel", db: -6, level: [-19, -21], inserts: [{ name: "Plate", on: true }] }),
  ch("Delay", "fx", "rgb(111 159 234)", { icon: "sliders", about: "Effect channel", db: -8, level: [-26, -24], inserts: [{ name: "Tape delay", on: true }] }),
];
export const master = ch("Master", "master", "var(--primary)", { icon: "out", about: "Output", out: "", level: [-4, -5], inserts: [{ name: "Limiter", on: true }] });
export const selected = channels.find((c) => c.selected);

/** What a strip is, in a word, when it isn't a plain track. */
export const tag = (c) => ({ bus: "BUS", drums: "BUS", fx: "FX", drum: "↳ " + c.parent })[c.kind] ?? "";
