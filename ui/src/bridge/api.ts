// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The engine's JSON API for the edit palette, the inspector and the drum grid
// (crates/engine/src/api.rs). Reads return JSON; every write returns the binary update, which
// the UI applies like the answer to an edit. IDs are text ("1f3a.2c"); a value that differs
// across a selection is "mixed".
//
// The types are generated from the Rust types into api.gen.ts, names.gen.ts, replay.gen.ts and
// stylesheet.gen.ts (#376):
// change them there, in Rust, and run `cargo run -p docgen -- write`. This file adds only what
// is the UI's own.

import type { ChordJson, JumpName, TargetName } from "./api.gen";

export * from "./api.gen";
export * from "./replay.gen";
export * from "./stylesheet.gen";

/** A chord to add or to replace (`id` set). */
export type ChordEdit = ChordJson;

/** A point of a bend or whammy-bar curve: [percent of the note's duration (0–100), hundredths of
 *  a whole tone (100 = a whole tone; negative below the pitch, whammy bar only)]. A curve has 2
 *  to 4 points (Guitar Pro's origin, middle points and destination), rising in time; after the
 *  last point it holds its value. */
export type CurvePoint = [number, number];

/** The navigation marks in the order the UI lists them. */
export const TARGET_NAMES = ["segno", "segnoSegno", "coda", "doubleCoda", "fine"] as const satisfies readonly TargetName[];

/** The jumps in the order the UI lists them. */
export const JUMP_NAMES = [
  "daCapo",
  "daCapoAlFine",
  "daCapoAlCoda",
  "daCapoAlDoubleCoda",
  "dalSegno",
  "dalSegnoAlFine",
  "dalSegnoAlCoda",
  "dalSegnoAlDoubleCoda",
  "dalSegnoSegno",
  "dalSegnoSegnoAlFine",
  "dalSegnoSegnoAlCoda",
  "dalSegnoSegnoAlDoubleCoda",
  "daCoda",
  "daDoubleCoda",
] as const satisfies readonly JumpName[];

/** A request the engine refused (HTTP 422, or the error of a Tauri command). */
/** The code of the refusal of a drum grid change worked out from an older state of the song. */
export const SONG_CHANGED = 39;

export class ProblemError extends Error {
  constructor(
    readonly problem: number,
    readonly detail: string,
  ) {
    super(`problem ${problem}: ${detail}`);
  }
}
