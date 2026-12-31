// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the parts of the drum grid panel make, and how they are put together: each part is a
// function of everything the parts before it made, and adds its own.

import type { StatePart } from "./state";
import type { TilesPart } from "./tiles";
import type { CursorPart } from "./cursor";
import type { LoadingPart } from "./loading";
import type { LanesPart } from "./lanes";
import type { ArrangePart } from "./arrange";
import type { DragPart } from "./drag";
import type { AreaPart } from "./area";
import type { WritingPart } from "./writing";
import type { SelectionPart } from "./selection";
import type { MovingPart } from "./moving";
import type { PointerPart } from "./pointer";
import type { ShapingPart } from "./shaping";
import type { TripletsPart } from "./triplets";
import type { KeysPart } from "./keys";
import type { CanvasPart } from "./canvas";

/** Everything the panel's parts made: signals, memos and functions (stable for the panel's life). */
export type Ctx =
  StatePart &
  TilesPart &
  CursorPart &
  LoadingPart &
  LanesPart &
  ArrangePart &
  DragPart &
  AreaPart &
  WritingPart &
  SelectionPart &
  MovingPart &
  PointerPart &
  ShapingPart &
  TripletsPart &
  KeysPart &
  CanvasPart;

/** Makes one more part from what the parts before it made, and adds it. */
export function add<A extends object, B extends object>(before: A, make: (before: A) => B): A & B {
  return { ...before, ...make(before) };
}
