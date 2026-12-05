// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The score view: what the engine has sent (system, column offsets, columns), the camera,
// the cursor, and everything local to the UI that needs no round trip: scrolling, zooming,
// hit-testing, cursor movement (plan §7).
//
// `ScoreView` is built from the parts in `view/`, one per topic. Each part is a class that
// extends the one before it (`core` is the base, `edits` the last), so a method can call any
// method of the parts below it; the three calls upward are declared in `view/core.ts`. Other
// files import from here only.

import { ViewEdits } from "./view/edits";

export { DIGIT_WINDOW_MS } from "./view/edits";
export type {
  BandArea,
  Cursor,
  GhostDuration,
  Hit,
  Pos,
  RubberBand,
  SelectedNote,
  SelectionState,
} from "./view/types";

export class ScoreView extends ViewEdits {}
