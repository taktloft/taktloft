// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The JSON of `Engine::automation` and the types of its parts: the shapes of the curves
// between points (`model::CurveShape`, ADR 0008 decision 2), lanes, points, the tempo track.
// The bridge owns them because the transport sends and receives them (#377); the automation
// panel and widgets/curve.ts only read them. No imports: node loads curve.ts for the test.

export type Shape = "step" | "linear" | "exponential" | "sCurve";

export type Rat = [number, number];

export interface LanePoint {
  id: string;
  /** The master bar's index. */
  bar: number;
  barId: string;
  /** Whole notes into the bar. */
  offset: Rat;
  value: number;
  shape: Shape;
}

export type LaneTarget = "masterVolume" | "trackVolume" | "trackPan";

export interface Lane {
  id: string;
  target: LaneTarget;
  /** The track's ID, null for the master. */
  track: string | null;
  trackIndex: number | null;
  unit: "dB" | "pan";
  min: number;
  max: number;
  points: LanePoint[];
}

export interface TempoPoint {
  id: string;
  bar: number;
  offset: Rat;
  beatsPerMinute: number;
  quartersPerMinute: number;
  beatUnit: Rat;
  ramp: boolean;
}

/** `Engine::automation`. */
export interface AutomationData {
  /** The length of each master bar in whole notes. */
  bars: Rat[];
  barIds: string[];
  /** The track IDs, by index. */
  tracks: string[];
  /** Each master bar's time signature: the denominator is the beat. */
  signatures: Rat[];
  tempo: TempoPoint[];
  lanes: Lane[];
}

