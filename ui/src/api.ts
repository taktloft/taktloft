// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The types of the engine's JSON API for the edit palette, the inspector and the drum grid
// (crates/engine/src/api.rs). Reads return JSON; every write returns the binary update, which
// the UI applies like the answer to an edit. IDs are text ("1f3a.2c"); a value that differs
// across a selection is "mixed".

export type Tri<T> = T | "mixed";

export interface CursorJson {
  staff: string;
  bar: string;
  voice: number;
  beat: string | null;
  string: number;
}

export interface SelectionJson {
  startBar: string;
  startBeat: string | null;
  endBar: string;
  endBeat: string | null;
  staves: string[];
  voices: number;
  pieces: number[] | null;
  /** Only these notes (IDs); absent: every note of the beats. */
  notes?: string[] | null;
  wholeBars: boolean;
}

export type Target = { cursor: CursorJson } | { selection: SelectionJson };

export type NoteValueName =
  | "long"
  | "doubleWhole"
  | "whole"
  | "half"
  | "quarter"
  | "eighth"
  | "sixteenth"
  | "thirtySecond"
  | "sixtyFourth"
  | "oneHundredTwentyEighth"
  | "twoHundredFiftySixth";

export interface DurationJson {
  value: NoteValueName;
  dots: number;
  tuplet: [number, number] | null;
}

export type DynamicName = "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff";
export const DYNAMIC_NAMES: DynamicName[] = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"];

export interface KeyJson {
  accidentals: number;
  minor: boolean;
}

export interface TempoJson {
  beatsPerMinute: number;
  /** The beat's length in whole notes: a quarter is [1, 4]. */
  beatUnit: [number, number];
  ramp: boolean;
  /** The text before the tempo mark ("Allegro"). Left out when setting: an existing change keeps its text. */
  text?: string;
}

export interface SectionJson {
  id: string;
  letter: string;
  name: string;
}

export interface SongJson {
  title: string;
  subtitle: string;
  artist: string;
  album: string;
  words: string;
  music: string;
  copyright: string;
  tabber: string;
  instructions: string;
  notices: string;
}

export interface StaffJson {
  id: string;
  tuning: number[];
  capo: number;
}

export interface PieceJson {
  index: number;
  name: string;
  midi: number;
  line: number;
}

export interface TrackJson {
  id: string;
  index: number;
  name: string;
  shortName: string;
  color: string;
  instrument: { kind: "fretted" | "drums" | "pitched"; gpType: string; program: number; pickup: string | null };
  /** Which notation the track shows (issue #141); only fretted tracks have tab. */
  notation: NotationJson;
  staves: StaffJson[];
  drumPieces: PieceJson[];
}

export interface NotationJson {
  standard: boolean;
  tab: boolean;
}

export type TripletFeel = "none" | "triplet8th" | "triplet16th" | "dotted8th" | "dotted16th" | "scottish8th" | "scottish16th";

export const GROOVE_TEMPLATES = ["laidBack", "pushed", "funk16ths", "hipHop", "shuffle", "bossaNova", "reggaeOneDrop", "backbeat"] as const;
export type GrooveTemplateName = (typeof GROOVE_TEMPLATES)[number];

/** A section's swing and groove template. `swingPermille` is 500 (straight) to 750 (dotted). */
export interface GrooveJson {
  grid: "eighth" | "sixteenth";
  swingPermille: number;
  template: GrooveTemplateName | null;
  amount: number;
}

export interface BarJson {
  index: number;
  id: string;
  timeSignature: [number, number];
  keySignature: KeyJson;
  tempo: TempoJson | null;
  tempoChangeHere: string | null;
  section: SectionJson | null;
  /** The groove of the section the bar belongs to (which may start before it). */
  groove: GrooveJson | null;
  /** That section: its ID and the index of its first bar; null before the first section. */
  grooveSection: { id: string; firstBar: number } | null;
  repeatStart: boolean;
  repeatEnd: number | null;
  alternateEndings: number;
  /** Navigation marks on the bar. */
  targets: TargetName[];
  /** Jumps at the end of the bar. */
  jumps: JumpName[];
  tripletFeel: TripletFeel;
  doubleBar: boolean;
}

export const TARGET_NAMES = ["segno", "segnoSegno", "coda", "doubleCoda", "fine"] as const;
export type TargetName = (typeof TARGET_NAMES)[number];

export const JUMP_NAMES = [
  "daCapo",
  "daCapoAlFine",
  "daCapoAlCoda",
  "daCapoAlDoubleCoda",
  "dalSegno",
  "dalSegnoAlFine",
  "dalSegnoAlCoda",
  "dalSegnoAlDoubleCoda",
  "dalSegnoSegno",
  "dalSegnoSegnoAlFine",
  "dalSegnoSegnoAlCoda",
  "dalSegnoSegnoAlDoubleCoda",
  "daCoda",
  "daDoubleCoda",
] as const;
export type JumpName = (typeof JUMP_NAMES)[number];

/** How many times a repeated range can be played (the engine's limit). */
export const MAX_REPEAT = 32;

export interface BeatsJson {
  count: number;
  /** The ghost rest at the end slot (issue #333): not in the song yet; Enter adds it. */
  ghost?: boolean;
  duration: Tri<DurationJson>;
  /** Each duration of the beats once (issue #315). */
  durations?: DurationJson[];
  dynamic: Tri<DynamicName>;
  rest: Tri<boolean>;
  tremoloPicking: Tri<number>;
  stroke: Tri<string | null>;
  fade: Tri<string | null>;
  /** "crescendo" or "decrescendo" (issue #136). */
  hairpin: Tri<string | null>;
  slap: Tri<string | null>;
  grace: Tri<string | null>;
  whammy: Tri<CurvePreset | null>;
  /** The whammy-bar curve's points (see `CurvePoint`), null for none. */
  whammyPoints: Tri<CurvePoint[] | null>;
  /** The ID of the beat's chord (one of `Inspection.chords`). */
  chord: Tri<string | null>;
  /** The syllable of each of the five lyric lines. */
  lyrics: Tri<string[]>;
  /** Whether the beat can carry a syllable (it has a struck note). */
  sung: Tri<boolean>;
}

/** A chord of the staff under the cursor. Strings are lowest first. */
export interface ChordInfo {
  id: string;
  name: string;
  showDiagram: boolean;
  firstFret: number;
  /** Per string: null for a string that isn't played, 0 for an open one. */
  frets: Array<number | null>;
  /** Per string: null, or 0 (thumb) to 4 (pinky). */
  fingers: Array<number | null>;
  barres: number[];
}

/** A chord to add or to replace (`id` set). */
export interface ChordEdit {
  id?: string;
  name: string;
  showDiagram: boolean;
  firstFret?: number;
  frets: Array<number | null>;
  /** Per string: null, or 0 (thumb) to 4 (pinky). Absent: kept while the frets stay. */
  fingers?: Array<number | null>;
}

/** A bend or whammy-bar curve: one of the presets with its size in hundredths of a whole tone
 *  (100 = a whole tone), or `custom` for any other (e.g. imported) curve. */
export type CurvePreset = { kind: string; amount: number } | { kind: "custom" };

/** A point of a bend or whammy-bar curve: [percent of the note's duration (0–100), hundredths of
 *  a whole tone (100 = a whole tone; negative below the pitch, whammy bar only)]. A curve has 2
 *  to 4 points (Guitar Pro's origin, middle points and destination), rising in time; after the
 *  last point it holds its value. */
export type CurvePoint = [number, number];

/** The bend presets, and the sizes (hundredths of a whole tone) of bends and whammy-bar presets. */
export const BEND_KINDS = ["bend", "bendRelease", "preBend", "preBendRelease", "release"] as const;
export const BEND_AMOUNTS = [25, 50, 100, 150, 200, 300] as const;
export const WHAMMY_KINDS = ["dive", "dip", "hold", "release"] as const;
export const WHAMMY_AMOUNTS = [50, 100, 150, 200, 250] as const;

export interface NotesJson {
  count: number;
  palmMute: Tri<boolean>;
  letRing: Tri<boolean>;
  dead: Tri<boolean>;
  ghost: Tri<boolean>;
  vibrato: Tri<boolean>;
  hammerPull: Tri<boolean>;
  tapped: Tri<boolean>;
  tied: Tri<boolean>;
  staccato: Tri<boolean>;
  tenuto: Tri<boolean>;
  accent: Tri<"none" | "accent" | "heavy">;
  slide: Tri<"none" | "shift" | "legato">;
  harmonic: Tri<string | null>;
  bend: Tri<boolean>;
  bendPreset: Tri<CurvePreset | null>;
  /** The bend curve's points (see `CurvePoint`), null for none. */
  bendPoints: Tri<CurvePoint[] | null>;
  trill: Tri<number | null>;
  dynamic: Tri<DynamicName | null>;
}

/** What is wrong with a staff's meter region (the totals of its local bars and the master bars). */
export interface MeterProblem {
  kind: "lengthMismatch" | "crossesSection" | "brokenRange" | "overlap";
  /** For `lengthMismatch`: the two lengths in whole notes, as [numerator, denominator]. */
  master?: [number, number];
  local?: [number, number];
}

/** The staff's own meter under the cursor (polymeter), and what making one would do. */
export interface MeterInfo {
  staff: string;
  /** The cursor is in a local bar of a region. */
  local: boolean;
  region: {
    id: string;
    /** The master bars it covers (indices). */
    firstBar: number;
    lastBar: number;
    /** The time signature of each local bar. */
    signatures: [number, number][];
    /** The cursor's local bar. */
    index: number;
    problem: MeterProblem | null;
    /** Whether "fix" makes the totals match again. */
    fixable: boolean;
  } | null;
  /** The master bars a new region would cover; \`problem\` is the code of why it can't (or null). */
  create: { firstBar: number | null; lastBar: number | null; problem: number | null };
}

/** What the inspector shows for the cursor or the selection. */
/** The text sung in one bar on one lyric line of a track (the search's index of lyrics). */
export interface LyricText {
  /** Indices: the track in the song, the master bar, the lyric line (0–4). */
  track: number;
  bar: number;
  line: number;
  text: string;
}

/** The song's stylesheet (issue #145; engine `stylesheet.rs`): page, margins and staff size in
 * millimetres, header and footer texts with %TITLE%-style fields, and the notation switches.
 * A new switch is one more boolean key here and in `STYLE_SWITCHES` (inspector/stylesheet.tsx). */
export interface StylesheetJson {
  paper: PaperName;
  landscape: boolean;
  marginTop: number;
  marginBottom: number;
  marginLeft: number;
  marginRight: number;
  staffSize: number;
  headerLeft: string;
  headerCenter: string;
  headerRight: string;
  footerLeft: string;
  footerCenter: string;
  footerRight: string;
  hideTabRhythm: boolean;
  hideChordDiagrams: boolean;
  hideDynamics: boolean;
  hideTempo: boolean;
  barNumbers: boolean;
}
export const PAPER_NAMES = ["a4", "a3", "a5", "letter", "legal", "tabloid"] as const;
export type PaperName = (typeof PAPER_NAMES)[number];
/** A change of the stylesheet: the settings it sets; `null` takes one back to its default. */
export type StylesheetChange = { [K in keyof StylesheetJson]?: StylesheetJson[K] | null };

export interface Inspection {
  song: SongJson;
  stylesheet: StylesheetJson;
  track: TrackJson | null;
  bar: BarJson | null;
  /** Polymeter: the staff's own meter; null without a staff. */
  meter: MeterInfo | null;
  beats: BeatsJson | null;
  /** The chords of the staff under the cursor; null without one. */
  chords: ChordInfo[] | null;
  notes: NotesJson | null;
  /** The duration the next typed beat gets. */
  entry: DurationJson;
}

export type Scope = "bar" | "untilNextChange";

/** A change of the target staff's meter: its own bars over the selected master bars, a new
 * time signature for its local bars, back to the shared meter, or the totals made to match. */
export type MeterChange =
  | { op: "create"; timeSignature: [number, number] }
  | { op: "setSignature"; timeSignature: [number, number]; scope: Scope }
  | { op: "remove" }
  | { op: "fix" };
export type TrackPreset = "electricGuitar" | "acousticGuitar" | "bass" | "drums" | "piano";

export interface Changes {
  duration?: DurationJson;
  dynamic?: DynamicName;
  noteEffects?: Partial<{
    palmMute: boolean;
    letRing: boolean;
    dead: boolean;
    ghost: boolean;
    vibrato: boolean;
    hammerPull: boolean;
    tapped: boolean;
    tied: boolean;
    staccato: boolean;
    tenuto: boolean;
    accent: "none" | "accent" | "heavy";
    slide: "none" | "shift" | "legato";
    harmonic: string | null;
    bend: boolean;
    bendPreset: { kind: string; amount: number } | null;
    bendPoints: CurvePoint[] | null;
    trill: number | null;
    dynamic: DynamicName | null;
  }>;
  beatEffects?: Partial<{
    tremoloPicking: number;
    stroke: string | null;
    fade: string | null;
    hairpin: string | null;
    slap: string | null;
    grace: string | null;
    whammy: { kind: string; amount: number } | null;
    whammyPoints: CurvePoint[] | null;
  }>;
  timeSignature?: { value: [number, number]; scope: Scope };
  keySignature?: { value: KeyJson; scope: Scope };
  meter?: MeterChange;
  /** null removes the tempo change at the bar. */
  tempo?: TempoJson | null;
  /** With `tempo`: whole notes into the bar (default 0). */
  tempoOffset?: [number, number];
  /** With `tempo`: the tempo change to set (moving it to the bar) or remove. */
  tempoChange?: string;
  /** Several tempo changes set or removed (`tempo: null`) at once: one undo step. */
  tempoEdits?: { change: string; bar: string; offset?: [number, number]; tempo: TempoJson | null }[];
  /** null removes the section that starts at the bar. */
  section?: { letter: string; name: string } | null;
  /** Sets or clears (null) the groove of the section the bar belongs to. */
  groove?: GrooveJson | null;
  bar?: Partial<{
    repeatStart: boolean;
    repeatEnd: number | null;
    alternateEndings: number;
    targets: TargetName[];
    jumps: JumpName[];
    tripletFeel: TripletFeel;
    doubleBar: boolean;
  }>;
  track?: Partial<{
    track: string;
    name: string;
    shortName: string;
    color: string;
    /** The drum grid's lanes in order (a kit piece, or a General MIDI sound the kit lacks); null: the standard. */
    drumLanes: Array<{ piece: number } | { midi: number }> | null;
    /** The drum grid's groups shown collapsed (issue #338), saved with the lanes in the same step. */
    drumCollapsed: DrumGroupId[];
    /** Which notation the track shows (issue #141). */
    notation: NotationJson;
    /** true: a grand staff (adds a second staff); false: a single staff (merges the others into the first). */
    grandStaff: boolean;
  }>;
  tuning?: { staff: string; strings: number[]; keep: "frets" | "pitches" };
  capo?: { staff: string; fret: number; keep: "frets" | "pitches" };
  song?: Partial<SongJson>;
  stylesheet?: StylesheetChange;
  addTrack?: { preset: TrackPreset; after?: string | null; name?: string };
  removeTrack?: string;
  moveTrack?: { track: string; before: string | null };
  /** The chord of the target beats: an ID of the staff's chords, null for none. */
  chord?: string | null;
  addChord?: { chord: ChordEdit; setOnBeat: boolean };
  /** A chord named and drawn from the notes of the target beats, put on them. */
  chordFromNotes?: boolean;
  setChord?: ChordEdit;
  removeChord?: string;
}

export interface InspectorSet {
  target: Target;
  set: Changes;
}

export interface DrumGridRequest {
  track: string;
  firstBar: number;
  bars: number;
  /** The grid step in whole notes: [1, 16]. */
  step: [number, number];
}

/** The drum grid's groups: a drum or cymbal of the set, or percussion (issue #338). */
export type DrumGroupId = "crash" | "china" | "splash" | "ride" | "hiHat" | "toms" | "snare" | "kick" | "percussion";

export interface DrumGrid {
  pieces: Array<PieceJson & { group: DrumGroupId }>;
  /** Sounds of the General MIDI kit the track's kit lacks (a hit on one adds it to the kit). */
  more: { name: string; midi: number; line: number; group: DrumGroupId }[];
  /** The lanes saved with the track, in order; null: not set (the standard kit). */
  lanes: Array<{ piece: number } | { midi: number }> | null;
  /** The groups shown collapsed (issue #338). */
  collapsed: DrumGroupId[];
  /** `division`: per beat (quarter note) what its notes are: 0 nothing off the beat, 1 straight,
   * 3 or 6 a triplet (issue #338); empty for bars in eighths (6/8 …). */
  bars: { id: string; index: number; steps: number; timeSignature: [number, number]; local?: boolean; division: number[] }[];
  /** The beats of every voice (0–3), where they start and end in steps of their bar (`bar` as in `hits`). */
  beats: { bar: number; voice: number; id: string; start: number; end: number }[];
  /** The hits of every voice of the drum staff (issue #312): `at` where in its bar, in whole
   * notes (`[1, 12]`); `step` only where that is on a step of the request. */
  hits: { bar: number; at: [number, number]; step?: number; piece: number; voice: number; dynamic: DynamicName; accent: boolean; note: string }[];
  /** Notes of tuplets other than triplets (5, 7 …): not on any cell. */
  offGrid: number;
}

/** One hit set or cleared. The engine picks the voice (issue #312): the one that has the hit,
 * else the voice the track uses for the sound. */
export interface DrumGridSet {
  track: string;
  bar: string;
  step: [number, number];
  index: number;
  piece: number;
  /** null clears the hit. */
  hit: { dynamic: DynamicName; accent: boolean } | null;
  /** A sound of `DrumGrid.more` (its MIDI note): added to the kit with the hit; `piece` is ignored. */
  addPiece?: number;
  /** With `hit: null`: clears every hit of the sound from the step for this long (whole notes). */
  span?: [number, number];
}

/** Several hits set or cleared as one undo step (a paste, a cut, Delete). Hits that can't be
 * written are left out. */
export interface DrumGridWrite {
  track: string;
  step: [number, number];
  /** Each hit may have its own step (a cell of a triplet beat). */
  hits: Array<Omit<DrumGridSet, "track" | "step"> & { step?: [number, number] }>;
  /** Beats (quarter notes, counted from 0) divided anew before the hits are written: 3 or 6
   * (eighth or 16th triplets), or 0 for straight cells of `straight`. The hits in them move to
   * the nearest new cell; two on one cell refuse the write (problem 28). */
  beats?: Array<{ bar: string; beat: number; division: number; straight: [number, number] }>;
}

export interface SectionList {
  sections: { id: string; letter: string; name: string; firstBar: number; bars: number }[];
}

/** A request the engine refused (HTTP 422, or the error of a Tauri command). */
export class ProblemError extends Error {
  constructor(
    readonly problem: number,
    readonly detail: string,
  ) {
    super(`problem ${problem}: ${detail}`);
  }
}
