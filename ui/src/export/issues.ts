// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window says before a song is saved in a format that can't hold all of it
// (`model::ExportIssue`): nothing when everything fits.

import type { ExportIssue, ExportReport } from "../bridge/songs.gen";
import { m } from "../i18n";

const NAMES: Record<ExportIssue, () => string> = {
  meterRegions: m.exportIssueMeterRegions,
  harmonics: m.exportIssueHarmonics,
  overfullBars: m.exportIssueOverfullBars,
  tempoRamps: m.exportIssueTempoRamps,
  grooves: m.exportIssueGrooves,
  strumLengths: m.exportIssueStrumLengths,
  trills: m.exportIssueTrills,
  ringBreaks: m.exportIssueRingBreaks,
  fermatas: m.exportIssueFermatas,
  automation: m.exportIssueAutomation,
  noteDynamics: m.exportIssueNoteDynamics,
  bendCurves: m.exportIssueBendCurves,
  chordDiagrams: m.exportIssueChordDiagrams,
  curves: m.exportIssueCurves,
  volumes: m.exportIssueVolumes,
  masterVolume: m.exportIssueMasterVolume,
  sounds: m.exportIssueSounds,
  unplayableNotes: m.exportIssueUnplayableNotes,
};

export function issuesText(report: ExportReport, locale: string): string {
  const list = (issues: ExportIssue[]) => new Intl.ListFormat(locale).format(issues.map((issue) => NAMES[issue]()));
  const parts: string[] = [];
  if (report.changed.length > 0) parts.push(m.exportChanged({ list: list(report.changed) }));
  if (report.left_out.length > 0) parts.push(m.exportLeftOut({ list: list(report.left_out) }));
  return parts.join(" ");
}
