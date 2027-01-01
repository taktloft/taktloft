// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the API's reads answer, as typed structs: the inspection, the drum grid, the section
//! list and the lyrics. They are serialized to JSON, and their TypeScript types are generated
//! from them (`crate::typescript`, #376), so the UI can't drift from them.
//!
//! A field whose TypeScript type is narrower than its Rust type (a name out of a fixed list
//! such as [`super::DYNAMIC_NAMES`]) says so with `#[ts(type = "…")]`; the named unions are
//! written by `crate::typescript` from the same lists.

use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{ClefJson, DurationJson, GrooveJson, KeyJson, NotationJson, TempoJson};

/// A value that is the same for every item of a selection, or `"mixed"` when they differ.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(untagged)]
pub enum Tri<T> {
    Mixed(Mixed),
    Same(T),
}

/// The word `"mixed"` of [`Tri`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub enum Mixed {
    #[serde(rename = "mixed")]
    Mixed,
}

/// The value if every item is the same, `"mixed"` if not (and for no items: callers have at
/// least one).
pub fn tri<T: PartialEq, I: IntoIterator<Item = T>>(items: I) -> Tri<T> {
    let mut items = items.into_iter();
    let Some(first) = items.next() else {
        return Tri::Mixed(Mixed::Mixed);
    };
    if items.all(|v| v == first) {
        Tri::Same(first)
    } else {
        Tri::Mixed(Mixed::Mixed)
    }
}

/// What the inspector shows for the cursor or the selection.
#[derive(Clone, Debug, Serialize, TS)]
pub struct Inspection {
    pub song: SongJson,
    #[ts(type = "StylesheetJson")]
    pub stylesheet: Map<String, Value>,
    pub track: Option<TrackJson>,
    /// Polymeter: the staff's own meter; null without a staff.
    pub meter: Option<MeterInfo>,
    /// The chords of the staff under the cursor; null without one.
    pub chords: Option<Vec<ChordInfo>>,
    pub bar: Option<BarJson>,
    pub beats: Option<BeatsJson>,
    pub notes: Option<NotesJson>,
    /// The duration the next typed beat gets.
    pub entry: DurationJson,
    /// How long the song plays and when the cursor is.
    pub timing: TimingJson,
}

/// Playing time in seconds, repeats and jumps unrolled and tempo changes included (the
/// count-in is not part of it).
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TimingJson {
    /// The whole song.
    pub song_seconds: f64,
    /// Where the cursor's beat starts (the bar's start at the end slot), the first time the
    /// song plays its bar; null if the cursor has no such bar or the song never plays it.
    pub cursor_seconds: Option<f64>,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct SongJson {
    pub title: String,
    pub subtitle: String,
    pub artist: String,
    pub album: String,
    pub words: String,
    pub music: String,
    pub copyright: String,
    pub tabber: String,
    pub instructions: String,
    pub notices: String,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TrackJson {
    pub id: String,
    pub index: usize,
    pub name: String,
    pub short_name: String,
    /// `#rrggbb`.
    pub color: String,
    pub instrument: InstrumentJson,
    /// Which notation the track shows (issue #141); only fretted tracks have tab.
    pub notation: NotationJson,
    /// How much the track's player varies timing, strength and touch, in percent, 0 to 100
    /// (#606).
    pub humanize: u16,
    /// Whether the track is in Adrian mode (#713), with `humanize` up to 300.
    pub adrian_mode: bool,
    pub staves: Vec<StaffJson>,
    pub drum_pieces: Vec<PieceJson>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentJson {
    #[ts(type = r#""fretted" | "drums" | "pitched""#)]
    pub kind: &'static str,
    pub gp_type: String,
    pub program: u8,
    /// The SoundFont bank of `program`; on a drum track the kit (the program in bank 128).
    pub bank: u8,
    pub pickup: Option<&'static str>,
    /// Whether the track has a sustain pedal and fingers 1 to 5: not guitars, basses and drums
    /// (#238).
    pub pedal: bool,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct StaffJson {
    pub id: String,
    /// MIDI pitch of each open string, lowest first.
    pub tuning: Vec<u8>,
    pub capo: u8,
}

/// A piece of a drum kit.
#[derive(Clone, Debug, Serialize, TS)]
pub struct PieceJson {
    pub index: usize,
    pub name: String,
    pub midi: u8,
    pub line: i8,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct SectionJson {
    pub id: String,
    pub letter: String,
    pub name: String,
}

/// The section a bar belongs to: its ID and the index of its first bar.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GrooveSectionJson {
    pub id: String,
    pub first_bar: usize,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BarJson {
    pub index: usize,
    pub id: String,
    pub time_signature: [u8; 2],
    pub key_signature: KeyJson,
    /// The clef of the bar in the cursor's staff; null without a five-line staff, and for drums.
    pub clef: Option<ClefJson>,
    pub tempo: Option<TempoJson>,
    pub tempo_change_here: Option<String>,
    pub section: Option<SectionJson>,
    /// The groove of the section the bar belongs to (which may start before it).
    pub groove: Option<GrooveJson>,
    /// That section; null before the first section.
    pub groove_section: Option<GrooveSectionJson>,
    pub repeat_start: bool,
    pub repeat_end: Option<u32>,
    pub alternate_endings: u32,
    /// Navigation marks on the bar.
    #[ts(type = "Array<TargetName>")]
    pub targets: Vec<&'static str>,
    /// Jumps at the end of the bar.
    #[ts(type = "Array<JumpName>")]
    pub jumps: Vec<&'static str>,
    #[ts(type = "TripletFeel")]
    pub triplet_feel: &'static str,
    pub double_bar: bool,
    pub free_time: bool,
    /// The simile sign of the bar in the cursor's staff (#179).
    #[ts(type = "SimileName | null")]
    pub simile: Option<&'static str>,
    /// The song starts with this bar, a pickup (#399). Its number in the score is 0.
    pub pickup: bool,
    /// The text above the bar's first beat, in the cursor's staff and voice; null when the bar
    /// has no beat that could carry one (#138).
    pub text: Option<String>,
}

/// A bend or whammy-bar curve: one of the presets with its size in hundredths of a whole tone
/// (100 = a whole tone), or `custom` for any other (e.g. imported) curve.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(untagged)]
pub enum CurvePreset {
    Preset {
        #[ts(type = "BendKind | WhammyKind")]
        kind: &'static str,
        amount: u32,
    },
    Custom {
        #[ts(type = r#""custom""#)]
        kind: &'static str,
    },
}

/// A point of a bend or whammy-bar curve: [percent of the note's duration (0–100), hundredths
/// of a whole tone (100 = a whole tone; negative below the pitch, whammy bar only)]. A curve
/// has 2 to 4 points (Guitar Pro's origin, middle points and destination), rising in time;
/// after the last point it holds its value.
pub type CurvePoint = [f64; 2];

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BeatsJson {
    pub count: usize,
    /// The ghost rest at the end slot (issue #333): not in the song yet; Enter adds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ghost: Option<bool>,
    pub duration: Tri<DurationJson>,
    /// Each duration of the beats once (issue #315).
    pub durations: Vec<DurationJson>,
    #[ts(type = "Tri<DynamicName>")]
    pub dynamic: Tri<&'static str>,
    pub rest: Tri<bool>,
    pub tremolo_picking: Tri<u8>,
    /// A ring break on the beat (#697).
    pub ring_break: Tri<bool>,
    /// The fermata where the beat starts, where the last one starts for a selection (#175).
    #[ts(type = "FermataName | null")]
    pub fermata: Option<&'static str>,
    /// What the sustain pedal does where the first of the beats starts, whichever staff of the
    /// track has the mark (#238).
    #[ts(type = "PedalName | null")]
    pub pedal: Option<&'static str>,
    pub stroke: Tri<Option<&'static str>>,
    /// The strums among the beats; null when there is none (#367).
    pub strum: Option<StrumJson>,
    /// The text above the beat, empty for none (#138).
    pub text: Tri<String>,
    pub fade: Tri<Option<&'static str>>,
    /// "crescendo" or "decrescendo" (issue #136).
    pub hairpin: Tri<Option<&'static str>>,
    /// The octave sign (#178).
    #[ts(type = "Tri<OctaveName | null>")]
    pub octave: Tri<Option<&'static str>>,
    pub slap: Tri<Option<&'static str>>,
    pub whammy: Tri<Option<CurvePreset>>,
    /// The whammy-bar curve's points (see `CurvePoint`), null for none.
    pub whammy_points: Tri<Option<Vec<CurvePoint>>>,
    /// Slash noteheads (#176).
    pub slashed: Tri<bool>,
    #[ts(type = "Tri<VibratoName | null>")]
    pub bar_vibrato: Tri<Option<String>>,
    #[ts(type = "Tri<RasgueadoName | null>")]
    pub rasgueado: Tri<Option<&'static str>>,
    #[ts(type = "Tri<GolpeName | null>")]
    pub golpe: Tri<Option<String>>,
    /// Under a legato slur; that the last of several beats goes on doesn't count (#185).
    pub legato: Tri<bool>,
    /// The ID of the beat's chord (one of `Inspection.chords`).
    pub chord: Tri<Option<String>>,
    /// The syllable of each of the five lyric lines.
    pub lyrics: Tri<Vec<String>>,
    /// Whether the beat can carry a syllable (it has a struck note).
    pub sung: Tri<bool>,
    /// "before" or "on" the beat.
    pub grace: Tri<Option<&'static str>>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NotesJson {
    pub count: usize,
    pub palm_mute: Tri<bool>,
    pub let_ring: Tri<bool>,
    pub dead: Tri<bool>,
    pub ghost: Tri<bool>,
    #[ts(type = "Tri<VibratoName | null>")]
    pub vibrato: Tri<Option<String>>,
    pub hammer_pull: Tri<bool>,
    pub tapped: Tri<bool>,
    pub tied: Tri<bool>,
    pub staccato: Tri<bool>,
    pub tenuto: Tri<bool>,
    #[ts(type = r#"Tri<"none" | "accent" | "heavy">"#)]
    pub accent: Tri<&'static str>,
    #[ts(type = r#"Tri<"none" | "shift" | "legato">"#)]
    pub slide: Tri<&'static str>,
    #[ts(type = r#"Tri<"down" | "up" | null>"#)]
    pub pick_scrape: Tri<Option<&'static str>>,
    pub harmonic: Tri<Option<String>>,
    pub bend: Tri<bool>,
    pub bend_preset: Tri<Option<CurvePreset>>,
    /// The bend curve's points (see `CurvePoint`), null for none.
    pub bend_points: Tri<Option<Vec<CurvePoint>>>,
    pub trill: Tri<Option<u8>>,
    #[ts(type = "Tri<DynamicName | null>")]
    pub dynamic: Tri<Option<&'static str>>,
    /// The finger on a keyboard, 1 to 5 (#238).
    pub finger: Tri<Option<u8>>,
}

/// A chord of the staff under the cursor. Strings are lowest first.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChordInfo {
    pub id: String,
    pub name: String,
    pub show_diagram: bool,
    pub first_fret: u8,
    /// Per string: null for a string that isn't played, 0 for an open one.
    pub frets: Vec<Option<u8>>,
    /// Per string: null, or 0 (thumb) to 4 (pinky).
    pub fingers: Vec<Option<u8>>,
    pub barres: Vec<u8>,
}

/// What is wrong with a staff's meter region (the totals of its local bars and the master
/// bars). For `lengthMismatch`: the two lengths in whole notes, as `[numerator, denominator]`.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MeterProblem {
    LengthMismatch { master: [i64; 2], local: [i64; 2] },
    CrossesSection,
    BrokenRange,
    Overlap,
}

/// The staff's own meter under the cursor (polymeter), and what making one would do.
#[derive(Clone, Debug, Serialize, TS)]
pub struct MeterInfo {
    pub staff: String,
    /// The cursor is in a local bar of a region.
    pub local: bool,
    pub region: Option<MeterRegionJson>,
    pub create: MeterCreate,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MeterRegionJson {
    pub id: String,
    /// The master bars it covers (indices).
    pub first_bar: usize,
    pub last_bar: usize,
    /// The time signature of each local bar.
    pub signatures: Vec<[u8; 2]>,
    /// The cursor's local bar.
    pub index: usize,
    pub problem: Option<MeterProblem>,
    /// Whether "fix" makes the totals match again.
    pub fixable: bool,
}

/// The master bars a new region would cover; `problem` is the code of why it can't (or null).
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MeterCreate {
    pub first_bar: Option<usize>,
    pub last_bar: Option<usize>,
    pub problem: Option<u32>,
}

/// How the strums of the beats are played (#367).
#[derive(Clone, Debug, Serialize, TS)]
pub struct StrumJson {
    /// From the first string to the last, in ticks of 960 a quarter; null: the natural length.
    pub length: Tri<Option<u32>>,
    /// How much of it lies before the beat, in per mille (0 to 1000).
    pub early: Tri<u16>,
}

/// A text written above beats, and on how many (#138).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct BeatText {
    pub text: String,
    pub count: usize,
}

/// The text sung in one bar on one lyric line of a track (the search's index of lyrics).
#[derive(Clone, Debug, Serialize, TS)]
pub struct LyricText {
    /// The track's index in the song.
    pub track: usize,
    /// The master bar.
    pub bar: usize,
    /// The lyric line (0–4).
    pub line: usize,
    pub text: String,
}

/// A section of the song for the arranger; it runs to the next one, or the song's end.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SectionSpan {
    pub id: String,
    pub letter: String,
    pub name: String,
    pub first_bar: usize,
    pub bars: usize,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct SectionList {
    pub sections: Vec<SectionSpan>,
}

/// A lane of the drum grid: a piece of the track's kit, or a General MIDI sound it lacks.
#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(untagged)]
pub enum LaneJson {
    Piece { piece: u16 },
    Sound { midi: u8 },
}

/// A piece of the track's kit in the drum grid.
#[derive(Clone, Debug, Serialize, TS)]
pub struct GridPiece {
    pub key: u8,
    pub index: usize,
    pub name: String,
    pub midi: u8,
    pub line: i8,
    #[ts(type = "DrumGroupId")]
    pub group: &'static str,
}

/// A sound of the General MIDI kit that the track's kit lacks (a hit on one adds it).
#[derive(Clone, Debug, Serialize, TS)]
pub struct GridSound {
    pub name: String,
    pub midi: u8,
    pub line: i8,
    #[ts(type = "DrumGroupId")]
    pub group: &'static str,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GridBar {
    pub id: String,
    pub index: usize,
    pub steps: i64,
    pub time_signature: [u8; 2],
    /// A local bar of the staff's own meter.
    pub local: bool,
    /// Per beat (quarter note) what its notes are: 0 nothing off the beat, 1 straight, 3 or 6
    /// a triplet (issue #338); empty for bars in eighths (6/8 …).
    pub division: Vec<u8>,
}

/// A beat of a voice (0–3), where it starts and ends in steps of its bar (`bar` counts from
/// the request's first bar).
#[derive(Clone, Debug, Serialize, TS)]
pub struct GridBeat {
    pub bar: usize,
    pub voice: u8,
    pub id: String,
    pub start: f64,
    pub end: f64,
}

/// A hit of a voice of the drum staff (issue #312): `at` where in its bar, in whole notes
/// (`[1, 12]`); `step` only where that is on a step of the request.
#[derive(Clone, Debug, Serialize, TS)]
pub struct GridHit {
    pub bar: usize,
    pub at: [i64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub step: Option<i64>,
    pub piece: u16,
    pub voice: u8,
    #[ts(type = "DynamicName")]
    pub dynamic: &'static str,
    pub accent: bool,
    /// A ghost note (in parentheses in the score).
    pub ghost: bool,
    pub note: String,
}

/// A drum track's hits on a grid.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DrumGrid {
    /// Counts the song's changes: a write names the revision it was worked out from (issue #901).
    #[ts(as = "f64")]
    pub revision: u64,
    pub pieces: Vec<GridPiece>,
    pub more: Vec<GridSound>,
    /// The lanes saved with the track, in order; null: not set (the standard kit).
    pub lanes: Option<Vec<LaneJson>>,
    /// The groups shown collapsed (issue #338).
    #[ts(type = "Array<DrumGroupId>")]
    pub collapsed: Vec<&'static str>,
    pub bars: Vec<GridBar>,
    pub beats: Vec<GridBeat>,
    pub hits: Vec<GridHit>,
    /// Notes of tuplets other than triplets (5, 7 …): not on any cell.
    pub off_grid: usize,
}

/// What an undo or redo did and where (#863); it comes with the update.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplayInfo {
    /// The number of the undo step: the one the update of the edit that made it had.
    pub step: u32,
    /// Taken back (undo) or made again (redo).
    pub undone: bool,
    #[ts(type = "StepKind")]
    pub kind: &'static str,
    /// The value before and after, where the step is one value: a volume in dB, a pan (-1 to
    /// 1), a fret, a capo.
    pub values: Option<[f64; 2]>,
    /// Whether it changed something in the score, where the cursor is now; else it is a
    /// setting of a track (the cursor is on it), of the mixer or of the song.
    pub in_score: bool,
    /// The master bar of the cursor (0-based).
    pub bar: Option<u32>,
    /// The track it is about (0-based).
    pub track: Option<usize>,
    /// It is about the master's channel.
    pub master: bool,
    /// The bus of the mixer it is about, or the output of an instrument: its channel's number.
    pub bus: Option<usize>,
    /// The insert it is about, if that is there now: its ID.
    #[ts(type = "number | null")]
    pub insert: Option<u64>,
    /// The names of the plugin's knobs it set (kind `knobs`).
    pub knobs: Vec<String>,
    /// How many other steps went with it, because they build on it (#865).
    pub also: usize,
    /// The notes it selects one by one; empty: the selection's beats or bars.
    pub notes: Vec<ReplayNote>,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReplayNote {
    pub id: String,
    pub staff: String,
    pub bar: String,
    pub beat: String,
    /// The bar's master bar (0-based).
    pub column: u32,
}

/// The latest steps that can be undone and redone, the next one first (the menus of the undo and
/// redo buttons, #865).
#[derive(Clone, Debug, Serialize, TS)]
pub struct History {
    pub undo: Vec<HistoryStep>,
    pub redo: Vec<HistoryStep>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct HistoryStep {
    /// Its number: an undo (or redo) command with it as its text takes this one.
    pub step: u32,
    #[ts(type = "StepKind")]
    pub kind: &'static str,
    /// The master bar it is in (0-based); null: not in the score.
    pub bar: Option<u32>,
    /// The track it is about (0-based).
    pub track: Option<usize>,
    /// It is about the master's channel.
    pub master: bool,
    /// The bus of the mixer it is about, or the output of an instrument: its channel's number.
    pub bus: Option<usize>,
    /// The names of the plugin's knobs it turned (kind `knobs`).
    pub knobs: Vec<String>,
    /// How many other steps go with it, because they build on it (undo) or it builds on them
    /// (redo).
    pub also: usize,
}
