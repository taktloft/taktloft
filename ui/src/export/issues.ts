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
  pedal: m.exportIssuePedal,
  fingering: m.exportIssueFingering,
  fermatas: m.exportIssueFermatas,
  octaveSigns: m.exportIssueOctaveSigns,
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

/** How many characters without a glyph are named; the others are only counted. */
const NAMED = 5;

/** What the window says about characters that the pages show as "?". */
export function missingText(characters: ReadonlySet<string>, locale: string): string {
  if (characters.size === 0) return "";
  // An accent of its own needs something to stand on.
  const all = [...characters].map((c) => c.replace(/^\p{M}/u, "\u25cc$&"));
  // "and 1 more" is no shorter than the character itself.
  const named = all.length > NAMED + 1 ? all.slice(0, NAMED) : all;
  const rest = all.length - named.length;
  const list = rest > 0 ? [...named, m.exportMissingMore({ count: rest })] : named;
  return m.exportMissing({ list: new Intl.ListFormat(locale).format(list) });
}

export function issuesText(report: ExportReport, locale: string): string {
  const list = (issues: ExportIssue[]) => new Intl.ListFormat(locale).format(issues.map((issue) => NAMES[issue]()));
  const parts: string[] = [];
  if (report.changed.length > 0) parts.push(m.exportChanged({ list: list(report.changed) }));
  if (report.left_out.length > 0) parts.push(m.exportLeftOut({ list: list(report.left_out) }));
  return parts.join(" ");
}
