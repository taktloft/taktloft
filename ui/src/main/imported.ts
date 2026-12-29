// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

/** What the app says after opening a file of another program: nothing when everything came over
 * (#152). Every importer reports through the same kinds (`model::ImportIssue`). */

import type { ImportIssue, ImportReport } from "../bridge/songs.gen";
import { m } from "../i18n";

const NAMES: Record<ImportIssue, () => string> = {
  notes: m.importIssueNotes,
  lyrics: m.importIssueLyrics,
  fingering: m.importIssueFingering,
  octaveMarks: m.importIssueOctaveMarks,
  slurs: m.importIssueSlurs,
  beatVibrato: m.importIssueBeatVibrato,
  rasgueado: m.importIssueRasgueado,
  wah: m.importIssueWah,
  ornaments: m.importIssueOrnaments,
  fermatas: m.importIssueFermatas,
  simileMarks: m.importIssueSimileMarks,
  pickupBar: m.importIssuePickupBar,
  navigationMarks: m.importIssueNavigationMarks,
  slashNotation: m.importIssueSlashNotation,
  soundChanges: m.importIssueSoundChanges,
  effectChanges: m.importIssueEffectChanges,
  partialCapo: m.importIssuePartialCapo,
  transposition: m.importIssueTransposition,
  audioTracks: m.importIssueAudioTracks,
  graceBends: m.importIssueGraceBends,
  tremoloBar: m.importIssueTremoloBar,
  trackKeys: m.importIssueTrackKeys,
  trackEffects: m.importIssueTrackEffects,
  drumSounds: m.importIssueDrumSounds,
  rhythm: m.importIssueRhythm,
  pitches: m.importIssuePitches,
  tempo: m.importIssueTempo,
  pedal: m.importIssuePedal,
};

/** The message for a report, or null when there is nothing to say. */
export function importMessage(report: ImportReport, locale: string): string | null {
  const list = (issues: ImportIssue[]) => new Intl.ListFormat(locale).format(issues.map((issue) => NAMES[issue]()));
  const parts: string[] = [];
  if (report.left_out.length > 0) parts.push(m.importLeftOut({ list: list(report.left_out) }));
  if (report.guessed.length > 0) parts.push(m.importGuessed({ list: list(report.guessed) }));
  return parts.length > 0 ? parts.join(" ") : null;
}
