// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The JSON of `Engine::automation`: its types are generated from the Rust ones into
// api.gen.ts (#444); this file gives them the short names the automation panel uses and adds
// `Rat`, which the panel's writes use too. The bridge owns them because the transport sends
// and receives them (#377); the panel and widgets/curve.ts only read them. Type imports
// only: node loads curve.ts for the test.

import type { AutomationTargetName, CurveShapeName } from "./api.gen";

export type {
  AutomationData,
  AutomationLaneJson as Lane,
  LanePointJson as LanePoint,
  TempoPointJson as TempoPoint,
} from "./api.gen";

/** The shape of the curve between two points (`model::CurveShape`, ADR 0008 decision 2). */
export type Shape = CurveShapeName;

export type LaneTarget = AutomationTargetName;

export type Rat = [number, number];
