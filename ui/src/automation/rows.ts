// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import type { LaneTarget, Shape } from "../bridge/automation";
import { m } from "../i18n";
import type { Grid } from "../widgets/curve";
import type { Curve, UiPoint } from "../widgets/curvepoints";

export type { UiPoint };

export interface Row extends Curve {
  key: string;
  laneId: string | null;
  label: string;
  color: string;
  min: number;
  max: number;
  step: number;
  fine: number;
  neutral: number | null;
  points: UiPoint[];
  shapes: readonly Shape[];
  format(value: number): string;
}

export interface Preview {
  row: string;
  ids: Set<string>;
  dTime: number;
  dValue: number;
  anchor: string;
}

export function rgb(color: [number, number, number] | undefined): string {
  return color ? `rgb(${color[0]} ${color[1]} ${color[2]})` : "var(--primary)";
}

export function shapeName(shape: Shape): string {
  switch (shape) {
    case "step":
      return m.automationShapeStep();
    case "linear":
      return m.automationShapeLinear();
    case "exponential":
      return m.automationShapeExponential();
    case "sCurve":
      return m.automationShapeSCurve();
  }
}

export function gridName(grid: Grid): string {
  switch (grid) {
    case "bar":
      return m.automationGridBar();
    case "beat":
      return m.automationGridBeat();
    case "eighth":
      return m.automationGridEighth();
    case "sixteenth":
      return m.automationGridSixteenth();
    case "off":
      return m.automationGridOff();
  }
}

export function laneKey(target: LaneTarget, index: number | null): string {
  return target === "masterVolume" ? "masterVolume" : `${target}:${index}`;
}
