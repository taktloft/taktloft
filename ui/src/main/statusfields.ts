// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the status bar's overview says (issue #723), from the engine's answer: one entry per
// field that has something to say, and which of them stay when the bar is too narrow.

import { CURSOR_FIELDS, type CursorFieldId, SELECTION_FIELDS, type SelectionFieldId } from "../app/statusbar";
import type { DurationJson, StatusCursor, StatusInfo, StatusNote } from "../bridge/api";
import { m } from "../i18n";
import { barNumber } from "../barnumbers";

export interface StatusField {
  id: CursorFieldId | SelectionFieldId;
  /** The words before the value; empty where the value says what it is. */
  caption: string;
  value: string;
}

/** Seconds as `m:ss`. */
export function clock(seconds: number): string {
  const whole = Math.max(0, Math.round(seconds));
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

const VALUE_NAMES: Record<DurationJson["value"], () => string> = {
  whole: () => m.paletteValueWhole(),
  half: () => m.paletteValueHalf(),
  quarter: () => m.paletteValueQuarter(),
  eighth: () => m.paletteValueEighth(),
  sixteenth: () => m.paletteValueSixteenth(),
  thirtySecond: () => m.paletteValueThirtySecond(),
  sixtyFourth: () => m.paletteValueSixtyFourth(),
  doubleWhole: () => m.statusValueDoubleWhole(),
  long: () => m.statusValueLong(),
  oneHundredTwentyEighth: () => m.statusValue128th(),
  twoHundredFiftySixth: () => m.statusValue256th(),
};

function valueText(duration: DurationJson, rest: boolean): string {
  let text = VALUE_NAMES[duration.value]();
  if (duration.dots === 1) text = m.statusDotted({ value: text });
  else if (duration.dots > 1) text = m.statusDoubleDotted({ value: text });
  if (duration.tuplet && duration.outerTuplet) {
    const [actual, normal] = duration.tuplet;
    const [outerActual, outerNormal] = duration.outerTuplet;
    text = m.tupletStatusInside({ value: text, actual, normal, outerActual, outerNormal });
  } else if (duration.tuplet) text = m.statusTuplet({ value: text, actual: duration.tuplet[0], normal: duration.tuplet[1] });
  return rest ? m.statusRest({ value: text }) : text;
}

/** The string and fret, the pitch, or the drum piece under the cursor; null without any. */
function noteField(string: number | null, note: StatusNote | null): StatusField | null {
  const id = "note";
  if (string !== null) {
    const at = String(string);
    let value = at;
    if (note?.dead) value = m.statusDead({ string: at });
    else if (note && note.fret === 0) value = m.statusOpen({ string: at, pitch: note.pitch ?? "" });
    else if (note && note.fret !== null) value = m.statusFret({ string: at, fret: note.fret, pitch: note.pitch ?? "" });
    return { id, caption: m.statusCaptionString(), value };
  }
  if (note?.piece) return { id, caption: m.statusCaptionDrum(), value: note.piece };
  if (note?.pitch) return { id, caption: m.statusFieldNote(), value: note.pitch };
  return null;
}

/** A fraction of a whole note in the bar's unit where it fits (`6/8` in 4/4 stays `3/4`). */
export function barFill([count, unit]: [number, number], [beats, beatUnit]: [number, number]): string {
  const inUnit = (count * beatUnit) / unit;
  const filled = Number.isInteger(inUnit) ? `${inUnit}/${beatUnit}` : `${count}/${unit}`;
  return m.statusOfN({ n: filled, total: `${beats}/${beatUnit}` });
}

/** Which beat the cursor is on; a grace note is none of them, but belongs to one. */
function beatText({ beat, beats, grace }: StatusCursor): string {
  if (beat === null) return m.statusBeatEnd();
  const place = { n: String(beat), total: String(beats) };
  if (grace === null) return m.statusOfN(place);
  if (beat > beats) return m.statusGraceEnd();
  return grace === "on" ? m.statusGraceOn(place) : m.statusGraceBefore(place);
}

function cursorField(id: CursorFieldId, info: StatusInfo, cursor: StatusCursor): StatusField | null {
  switch (id) {
    case "track":
      if (!info.track) return null;
      return { id, caption: "", value: info.track.name || m.trackUnnamed({ number: info.track.index + 1 }) };
    case "bar":
      return { id, caption: m.statusFieldBar(), value: m.statusOfN({ n: String(barNumber(info.bar)), total: String(barNumber(info.bars - 1)) }) };
    case "beat": {
      const value = beatText(cursor);
      return { id, caption: m.statusFieldBeat(), value };
    }
    case "note":
      return noteField(cursor.string, cursor.note);
    case "value":
      return { id, caption: "", value: valueText(cursor.duration, cursor.rest) };
    case "voice":
      return { id, caption: m.statusFieldVoice(), value: String(cursor.voice + 1) };
    case "fill":
      return { id, caption: m.statusFieldFill(), value: barFill(cursor.filled, cursor.signature) };
  }
}

function selectionField(id: SelectionFieldId, info: StatusInfo): StatusField | null {
  const selection = info.selection;
  if (!selection) return null;
  switch (id) {
    case "bars": {
      const first = barNumber(selection.firstBar);
      const last = barNumber(selection.lastBar);
      const count = last - first + 1;
      const value = count === 1 ? m.statusOneBar({ bar: first }) : m.statusBarRange({ count, first, last });
      return { id, caption: m.statusFieldBars(), value };
    }
    case "beats":
      return { id, caption: m.statusFieldBeats(), value: String(selection.beats) };
    case "notes":
      return { id, caption: m.statusFieldNotes(), value: String(selection.notes) };
    case "tracks":
      return { id, caption: m.statusFieldTracks(), value: String(selection.tracks) };
    case "range": {
      const { lowest, highest } = selection;
      if (lowest === null || highest === null) return null;
      return { id, caption: m.statusCaptionRange(), value: lowest === highest ? lowest : `${lowest}–${highest}` };
    }
    case "length":
      return { id, caption: m.statusFieldLength(), value: clock(selection.seconds) };
  }
}

/** The fields to show, in their order: the selection's if there is one, else the cursor's. */
export function statusFields(info: StatusInfo, enabled: (setting: string) => boolean): StatusField[] {
  const cursor = info.cursor;
  const fields = info.selection
    ? SELECTION_FIELDS.filter((f) => enabled(f.setting)).map((f) => selectionField(f.id, info))
    : cursor
      ? CURSOR_FIELDS.filter((f) => enabled(f.setting)).map((f) => cursorField(f.id, info, cursor))
      : [];
  return fields.filter((f): f is StatusField => f !== null);
}

/** The order fields are given up in a narrow bar: the first here stays longest. */
const KEEP: ReadonlyArray<StatusField["id"]> = ["bar", "bars", "beat", "beats", "note", "notes", "value", "tracks", "track", "length", "range", "voice", "fill"];

/**
 * Which fields fit into `room` px, given each one's width: all of them, or else the most
 * important ones that fit beside the "+n" button (`more` px).
 */
export function fitFields(ids: ReadonlyArray<StatusField["id"]>, widths: readonly number[], room: number, more: number): boolean[] {
  if (widths.reduce((sum, w) => sum + w, 0) <= room) return ids.map(() => true);
  const shown = ids.map(() => false);
  let left = room - more;
  const order = ids.map((id, index) => ({ index, rank: KEEP.indexOf(id) })).sort((a, b) => a.rank - b.rank);
  for (const { index } of order) {
    const width = widths[index] ?? 0;
    if (width > left) break;
    shown[index] = true;
    left -= width;
  }
  return shown;
}
