// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window "Print and export" was last told about a song (#152, #149): the format, the
// tracks, the files and each format's options. It is kept in the user's data per song
// (`Transport.setSongData`), not in the song's file.

/** The key of the choices in the song's data. */
export const CHOICES_KEY = "print";

/** One file (or printout) with all chosen tracks, one per track, or both. */
export type Files = "one" | "parts" | "both";

export interface Choices {
  /** The id of the format (formats.tsx). */
  format: string;
  /** The tracks not wanted, by the ID of their first staff: a track added later is wanted. */
  without: string[];
  files: Files;
  /** What each format remembers, by its id. */
  options: Record<string, unknown>;
}

/** What the options of a format are, as they are remembered. The engine gets them as JSON. */
export type FormatOptions = Record<string, unknown>;

export interface OptionsProps {
  value: FormatOptions;
  set(change: FormatOptions): void;
  /** The bars selected and looped (0-based, first and last), if any. */
  selection: [number, number] | null;
  loop: [number, number] | null;
}

const record = (value: unknown): Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : {};

/** The remembered choices; anything missing or unknown is the default: all tracks, one file. */
export function choicesFrom(kept: unknown, formats: readonly string[], fallback: string): Choices {
  const { format, without, files, options } = record(kept);
  return {
    format: formats.find((id) => id === format) ?? fallback,
    without: Array.isArray(without) ? without.filter((id) => typeof id === "string") : [],
    files: files === "parts" || files === "both" ? files : "one",
    options: record(options),
  };
}

/** A printout or file: a choice of tracks (null: all of the song), by their indices. */
export interface Sheet {
  /** The track's name of a part; null: the score. */
  part: string | null;
  tracks: number[] | null;
}

/** What comes out for the chosen tracks, in the order the engine writes it (`parts` in
 *  crates/workspace/src/app/export.rs). A single track is a part, whatever `files` says. */
export function sheets(names: readonly string[], chosen: readonly number[], files: Files): Sheet[] {
  const of = (tracks: number[]): number[] | null => (tracks.length === names.length ? null : tracks);
  const score: Sheet[] = files !== "parts" && chosen.length > 1 ? [{ part: null, tracks: of([...chosen]) }] : [];
  if (files === "one" && chosen.length > 1) return score;
  return [...score, ...chosen.map((k) => ({ part: names.length > 1 ? (names[k] ?? "") : null, tracks: of([k]) }))];
}

/** The pages a text like "1-3, 5" names (1-based, in order, each once); null if it isn't one
 *  or names a page there isn't. An open end ("4-") goes to the last page. */
export function pagesFrom(text: string, count: number): number[] | null {
  const pages = new Set<number>();
  const items = text.split(/[,;]/).map((item) => item.trim()).filter((item) => item !== "");
  for (const item of items) {
    const range = /^(\d*)\s*(?:([-–])\s*(\d*))?$/.exec(item);
    if (!range || (!range[1] && !range[3])) return null;
    const from = Number(range[1] || 1);
    const to = range[2] ? Number(range[3] || count) : from;
    if (from < 1 || to > count || from > to) return null;
    for (let page = from; page <= to; page++) pages.add(page);
  }
  return pages.size > 0 ? [...pages].sort((a, b) => a - b) : null;
}

const PAPERS: [name: "A3" | "A4" | "A5" | "Letter" | "Legal" | "Tabloid", width: number, height: number][] = [
  ["A3", 297, 420],
  ["A4", 210, 297],
  ["A5", 148, 210],
  ["Letter", 215.9, 279.4],
  ["Legal", 215.9, 355.6],
  ["Tabloid", 279.4, 431.8],
];

/** The name of the paper of this size (millimetres), upright or not; null: the user's own. */
export function paperName(width: number, height: number): (typeof PAPERS)[number][0] | null {
  const [short, long] = [Math.min(width, height), Math.max(width, height)];
  return PAPERS.find(([, w, h]) => Math.abs(w - short) < 0.5 && Math.abs(h - long) < 0.5)?.[0] ?? null;
}
