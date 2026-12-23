// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The fields of the status bar's overview (issue #723): which there are, in the order they
// show, and whether they show by default. The settings (settings.ts) make one checkbox of
// each; main/statusfields.ts says what each shows.

import { m } from "../i18n";

export type CursorFieldId = "track" | "bar" | "beat" | "note" | "value" | "voice" | "fill";
export type SelectionFieldId = "bars" | "beats" | "notes" | "tracks" | "range" | "length";

export interface StatusFieldDefinition<Id extends string = CursorFieldId | SelectionFieldId> {
  id: Id;
  /** The setting that shows or hides it. */
  setting: string;
  label: () => string;
  default: boolean;
}

export const CURSOR_FIELDS: readonly StatusFieldDefinition<CursorFieldId>[] = [
  { id: "track", setting: "statusTrack", label: () => m.statusFieldTrack(), default: true },
  { id: "bar", setting: "statusBar", label: () => m.statusFieldBar(), default: true },
  { id: "beat", setting: "statusBeat", label: () => m.statusFieldBeat(), default: true },
  { id: "note", setting: "statusNote", label: () => m.statusFieldNote(), default: true },
  { id: "value", setting: "statusValue", label: () => m.statusFieldValue(), default: true },
  { id: "voice", setting: "statusVoice", label: () => m.statusFieldVoice(), default: true },
  { id: "fill", setting: "statusFill", label: () => m.statusFieldFill(), default: false },
];

export const SELECTION_FIELDS: readonly StatusFieldDefinition<SelectionFieldId>[] = [
  { id: "bars", setting: "statusBars", label: () => m.statusFieldBars(), default: true },
  { id: "beats", setting: "statusBeats", label: () => m.statusFieldBeats(), default: true },
  { id: "notes", setting: "statusNotes", label: () => m.statusFieldNotes(), default: true },
  { id: "tracks", setting: "statusTracks", label: () => m.statusFieldTracks(), default: true },
  { id: "range", setting: "statusRange", label: () => m.statusFieldRange(), default: true },
  { id: "length", setting: "statusLength", label: () => m.statusFieldLength(), default: true },
];
