// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The fields of the status bar's overview (issue #723): which there are, in the order they
// show. Each has an on/off setting (settings.json: its name and whether it shows by default);
// main/statusfields.ts says what each shows.

export type CursorFieldId = "track" | "bar" | "beat" | "note" | "value" | "voice" | "fill";
export type SelectionFieldId = "bars" | "beats" | "notes" | "tracks" | "range" | "length";

export interface StatusFieldDefinition<Id extends string = CursorFieldId | SelectionFieldId> {
  id: Id;
  /** The setting that shows or hides it. */
  setting: string;
}

export const CURSOR_FIELDS: readonly StatusFieldDefinition<CursorFieldId>[] = [
  { id: "track", setting: "statusTrack" },
  { id: "bar", setting: "statusBar" },
  { id: "beat", setting: "statusBeat" },
  { id: "note", setting: "statusNote" },
  { id: "value", setting: "statusValue" },
  { id: "voice", setting: "statusVoice" },
  { id: "fill", setting: "statusFill" },
];

export const SELECTION_FIELDS: readonly StatusFieldDefinition<SelectionFieldId>[] = [
  { id: "bars", setting: "statusBars" },
  { id: "beats", setting: "statusBeats" },
  { id: "notes", setting: "statusNotes" },
  { id: "tracks", setting: "statusTracks" },
  { id: "range", setting: "statusRange" },
  { id: "length", setting: "statusLength" },
];
