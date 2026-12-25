// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the score view's parts share: its state and what it tells others (plan §7).

import type { ColumnData, Id, Note, Paper, System, SystemInfo } from "../bridge/protocol";
import type { ViewMode } from "../bridge/viewmodes";
import type { ParkedColumns } from "../renderer";

/** What the UI keeps of a song in the back (another tab is in front): its view as the
 * engine sent it, with the columns still on the GPU. */
export interface Parked {
  system: System;
  generation: number;
  /** The room per track its layout was asked for (staff spaces, #571). */
  room: number;
  mode: ViewMode;
  systems: SystemInfo[];
  paper: Paper | null;
  systemGap: number;
  offsets: Float32Array<ArrayBufferLike>;
  columns: Map<number, ColumnData>;
  buffers: ParkedColumns;
  pageWidth: number;
  shown: number[] | null;
  allColumnsAt: number;
  bytes: number;
}

/** The note value of the ghost rest: index into `NoteValueName` order, and dots. */
export interface GhostDuration {
  value: number;
  dots: number;
}

export interface Cursor {
  /** Model staff. */
  staff: number;
  column: number;
  /** The bar (master or local) the cursor is in. */
  bar: Id;
  voice: number;
  /** null: the end slot, after the last beat of the voice in this bar, where typing appends. */
  beat: Id | null;
  /** Fretted: string (0 = lowest). Drums: index of the note in the beat, top first; 255: none. */
  string: number;
}

/** A place in the score the selection starts or ends at. `beat` null: the end of the bar. */
export interface Pos {
  column: number;
  bar: Id;
  beat: Id | null;
}

/** What is selected: a range of beats (or whole bars) over some model staves. */
export interface SelectionState {
  anchor: Pos;
  /** The model staff the selection started on. */
  anchorStaff: number;
  focus: Pos;
  /** First and last model staff (inclusive). */
  staves: [number, number];
  /** Bit k: voice k. */
  voices: number;
  /** Drum pieces; null: all. */
  pieces: number[] | null;
  /** Only these notes (Alt+drag, issue #104); null: every note of the beats. */
  notes: SelectedNote[] | null;
  wholeBars: boolean;
  /** A selection of whole tracks (dragged in the track overview, or left by pasting whole
   * tracks): all staves of those tracks, hidden ones too, in the song's order. Copy and cut
   * take these instead of `staves` (#471). */
  trackStaves?: Id[];
}

/** A note of a selection of single notes: its ID, and where its beat is. */
export interface SelectedNote {
  id: Id;
  pos: Pos;
  /** Its model staff. */
  staff: number;
}

/** A rubber band in CSS pixels of the canvas. `free`: Alt+drag, it selects only the notes in
 * the rectangle; otherwise it selects whole beats on every staff it touches. */
export interface RubberBand {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  free: boolean;
}

/** What a rubber band covers in the world: the systems it spans (the horizontal view has
 * one), its rectangle, and the model staves it touches. */
export interface BandArea {
  systems: [number, number];
  left: number;
  right: number;
  top: number;
  bottom: number;
  /** World x of its corner at the top and of its corner at the bottom: a band over several
   * systems of the page view selects like text, from the one to the other. */
  topX: number;
  bottomX: number;
  /** First and last model staff it touches; null: none. */
  staves: [number, number] | null;
}

/** Where a note is: the IDs of its staff, bar (a local one too), beat and itself, as text. */
export interface NotePlace {
  staff: string;
  bar: string;
  voice: number;
  beat: string;
  note: string;
}

/** What is under a point of the score. */
export interface Hit {
  cursor: Cursor;
  /** The note under the point, if the point is on one. */
  note: Note | null;
  /** The drawn staff (index into `system.staves`) and its kind. */
  drawn: number;
  /** Position within the staff, in half spaces from its top line (down positive). */
  halfSpace: number;
  /** x within the column, in staff spaces. */
  local: number;
}
