// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The JSON API of the editor panels (the edit palette on the left, the inspector on the
//! right, the drum grid): the request types, and the helpers that turn the engine's model
//! into JSON.
//!
//! The rule: **reads return JSON; every write returns the binary update** of
//! [`crate::protocol`], which the UI applies like the answer to an edit. IDs travel as text
//! (`Id::to_string()`, e.g. `"1f3a.2c"`). A value that differs across a selection is the
//! string `"mixed"`. The UI's TypeScript types are generated from these types and those of
//! [`reads`] (`crate::typescript`, written to `ui/src/bridge/api.gen.ts` by `docgen write`,
//! #376): a field changed here without regenerating fails `./build.sh check`.

mod reads;

use model::{Duration, Dynamic, Id, NoteValue, Ratio, Tuplet};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use ts_rs::TS;

pub use reads::*;

use crate::Error;
use crate::edit::{CursorRef, Selection};

/// An ID in its text form.
#[derive(Clone, Debug, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "string")]
pub struct IdText(pub String);

impl IdText {
    pub fn id(&self) -> Result<Id, Error> {
        Id::parse(&self.0).ok_or_else(|| Error::Request(format!("not an id: {}", self.0)))
    }
}

/// Parses a JSON request.
pub fn parse<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, Error> {
    serde_json::from_str(text).map_err(|e| Error::Request(e.to_string()))
}

fn no_string() -> u8 {
    255
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct CursorJson {
    pub staff: IdText,
    pub bar: IdText,
    #[serde(default)]
    pub voice: u8,
    #[serde(default)]
    pub beat: Option<IdText>,
    #[serde(default = "no_string")]
    pub string: u8,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct SelectionJson {
    pub start_bar: IdText,
    #[serde(default)]
    pub start_beat: Option<IdText>,
    pub end_bar: IdText,
    #[serde(default)]
    pub end_beat: Option<IdText>,
    pub staves: Vec<IdText>,
    #[serde(default = "all_voices")]
    pub voices: u8,
    #[serde(default)]
    pub pieces: Option<Vec<u16>>,
    /// Only these notes (a selection of single notes); absent: every note of the beats.
    #[serde(default)]
    pub notes: Option<Vec<IdText>>,
    #[serde(default)]
    pub whole_bars: bool,
}

fn all_voices() -> u8 {
    15
}

/// What a request is about: the cursor, or a selection (externally tagged:
/// `{"cursor": {…}}` or `{"selection": {…}}`).
#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Target {
    Cursor(CursorJson),
    Selection(SelectionJson),
}

impl Target {
    /// The cursor (for a selection: its first beat) and the selection, if it is one.
    pub fn resolve(&self) -> Result<(CursorRef, Option<Selection>), Error> {
        match self {
            Target::Cursor(c) => Ok((
                CursorRef {
                    staff: c.staff.id()?,
                    bar: c.bar.id()?,
                    voice: c.voice.min(3),
                    beat: c.beat.as_ref().map(IdText::id).transpose()?,
                    string: c.string,
                },
                None,
            )),
            Target::Selection(s) => {
                let staves = s
                    .staves
                    .iter()
                    .map(IdText::id)
                    .collect::<Result<Vec<_>, _>>()?;
                let first = *staves
                    .first()
                    .ok_or_else(|| Error::Request("a selection needs a staff".into()))?;
                let selection = Selection {
                    start_bar: s.start_bar.id()?,
                    start_beat: s.start_beat.as_ref().map(IdText::id).transpose()?,
                    end_bar: s.end_bar.id()?,
                    end_beat: s.end_beat.as_ref().map(IdText::id).transpose()?,
                    staves,
                    voices: s.voices,
                    pieces: s.pieces.clone(),
                    notes: s
                        .notes
                        .as_ref()
                        .map(|notes| notes.iter().map(IdText::id).collect::<Result<Vec<_>, _>>())
                        .transpose()?,
                    whole_bars: s.whole_bars,
                    whole_tracks: false,
                };
                let cursor = CursorRef {
                    staff: first,
                    bar: selection.start_bar,
                    voice: 0,
                    beat: selection.start_beat,
                    string: 255,
                };
                Ok((cursor, Some(selection)))
            }
        }
    }
}

// ---- Changes (the inspector's writes) -------------------------------------------------------

/// `{"value": "quarter", "dots": 0, "tuplet": [3, 2]}`.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DurationJson {
    #[ts(type = "NoteValueName")]
    pub value: String,
    #[serde(default)]
    pub dots: u8,
    #[serde(default)]
    pub tuplet: Option<[u8; 2]>,
    /// The tuplet that `tuplet` is inside of (#181): `[5, 4]` for a triplet in a quintuplet.
    #[serde(default)]
    pub outer_tuplet: Option<[u8; 2]>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Bar,
    UntilNextChange,
}

#[derive(Clone, Debug, Deserialize, TS)]
pub struct SignatureChange<T> {
    pub value: T,
    pub scope: Scope,
}

/// A change of the meter of the target's staff (polymeter, plan §9; see [`crate::meter`]).
#[derive(Clone, Copy, Debug, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum MeterChange {
    /// Gives the staff its own bars over the selected master bars (else the cursor's bar),
    /// in this time signature; the last bar is shorter if they don't fit.
    Create { time_signature: [u8; 2] },
    /// Changes the time signature of the cursor's local bar: of that bar, or of it and the
    /// bars after it up to the next change.
    SetSignature {
        time_signature: [u8; 2],
        scope: Scope,
    },
    /// Back to the shared master bars.
    Remove,
    /// Makes the local bars add up to the master bars again.
    Fix,
}

/// A clef as it is written.
#[derive(Clone, Debug, Deserialize, Serialize, TS)]
pub struct ClefJson {
    #[ts(type = "ClefName")]
    pub name: String,
    /// What its sign says, how many octaves the notes sound above what is written: -1 with a
    /// small 8 under the clef, 2 with a 15 over it. A guitar's plain clef has 0, unless the
    /// stylesheet's `guitarClefEight` is on.
    pub octaves: i32,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, TS)]
pub struct KeyJson {
    pub accidentals: i8,
    #[serde(default)]
    pub minor: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TempoJson {
    pub beats_per_minute: f64,
    /// The beat's length in whole notes, as `[numerator, denominator]` (a quarter: `[1, 4]`).
    #[serde(default = "quarter_unit")]
    pub beat_unit: [i64; 2],
    #[serde(default)]
    pub ramp: bool,
    /// The text written before the tempo mark ("Allegro"). Left out: a tempo change that
    /// exists keeps its text, a new one has none.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub text: Option<String>,
}

fn quarter_unit() -> [i64; 2] {
    [1, 4]
}

#[derive(Clone, Debug, Deserialize, TS)]
pub struct SectionTextJson {
    pub letter: String,
    pub name: String,
}

/// A section's groove in the inspector's JSON.
#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GrooveJson {
    /// `"eighth"` or `"sixteenth"` ([`GRID_NAMES`]).
    #[ts(type = "SwingGridName")]
    pub grid: String,
    /// 500 (straight) to 750 (dotted); 666 and 667 are the triplet.
    pub swing_permille: u16,
    /// A template's name ([`model::GrooveTemplate::key`]); `null` for none.
    #[serde(default)]
    #[ts(type = "GrooveTemplateName | null")]
    pub template: Option<String>,
    /// 0 to 100.
    pub amount: u8,
}

#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct PartialNoteFx {
    pub palm_mute: Option<bool>,
    pub let_ring: Option<bool>,
    pub dead: Option<bool>,
    pub ghost: Option<bool>,
    /// By hand; `null` for none.
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = "VibratoName | null")]
    pub vibrato: Option<Option<String>>,
    pub hammer_pull: Option<bool>,
    pub tapped: Option<bool>,
    pub tied: Option<bool>,
    pub staccato: Option<bool>,
    pub tenuto: Option<bool>,
    /// "none", "accent" or "heavy".
    #[ts(optional, type = r#""none" | "accent" | "heavy""#)]
    pub accent: Option<String>,
    /// "none", "shift" or "legato".
    #[ts(optional, type = r#""none" | "shift" | "legato""#)]
    pub slide: Option<String>,
    /// The pick scrapes along the string, `null` for none (#185).
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = r#""down" | "up" | null"#)]
    pub pick_scrape: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub harmonic: Option<Option<String>>,
    pub bend: Option<bool>,
    /// A bend preset ([`crate::techniques`]: kind and amount), `null` for none.
    #[serde(default, deserialize_with = "double_option")]
    pub bend_preset: Option<Option<crate::techniques::PresetJson>>,
    /// A bend curve as points `[offset %, hundredths of a whole tone]`, 2 to 4 of them
    /// ([`crate::techniques::curve_from_points`]), `null` for none.
    #[serde(default, deserialize_with = "double_option")]
    pub bend_points: Option<Option<Vec<[f32; 2]>>>,
    #[serde(default, deserialize_with = "double_option")]
    pub trill: Option<Option<u8>>,
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = "DynamicName | null")]
    pub dynamic: Option<Option<String>>,
    /// The finger, 1 (thumb) to 5, `null` for none (#238). Notes of guitars, basses and
    /// drums stay as they are.
    #[serde(default, deserialize_with = "double_option")]
    pub finger: Option<Option<u8>>,
}

#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct PartialBeatFx {
    pub tremolo_picking: Option<u8>,
    /// A ring break on the beat (#697).
    pub ring_break: Option<bool>,
    /// A fermata where the beat starts, `null` for none (#175). A selection has one, on its last
    /// beat.
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = "FermataName | null")]
    pub fermata: Option<Option<String>>,
    /// What the sustain pedal does where the beat starts, `null` for nothing (#238); at the first
    /// beat of a selection. Not on guitars, basses and drums.
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = "PedalName | null")]
    pub pedal: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub stroke: Option<Option<String>>,
    /// How long the strum takes from its first string to its last, in ticks of 960 a quarter
    /// (1 to 960), `null` for the natural length. Only beats with a strum get it (#367).
    #[serde(default, deserialize_with = "double_option")]
    pub strum_length: Option<Option<u16>>,
    /// How much of the strum lies before the beat, in per mille: 0 starts on the beat, at 1000
    /// the last string sounds on it. Only beats with a strum get it (#367).
    pub strum_early: Option<u16>,
    /// The text above the beat, empty for none (#138). On several beats: a text goes on the
    /// first, an empty one takes the texts of all away.
    pub text: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub fade: Option<Option<String>>,
    /// "crescendo" or "decrescendo", `null` for none.
    #[serde(default, deserialize_with = "double_option")]
    pub hairpin: Option<Option<String>>,
    /// The octave sign (#178), `null` for none. The notes sound as before: they are written an
    /// octave or two away.
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = "OctaveName | null")]
    pub octave: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub slap: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub grace: Option<Option<String>>,
    /// A whammy-bar preset ([`crate::techniques`]: kind and amount), `null` for none.
    #[serde(default, deserialize_with = "double_option")]
    pub whammy: Option<Option<crate::techniques::PresetJson>>,
    /// A whammy-bar curve as points, like [`PartialNoteFx::bend_points`] (values negative
    /// below the pitch), `null` for none.
    #[serde(default, deserialize_with = "double_option")]
    pub whammy_points: Option<Option<Vec<[f32; 2]>>>,
    /// The beat is written with slash noteheads (#176).
    pub slashed: Option<bool>,
    /// A vibrato with the whammy bar, `null` for none (#185).
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = "VibratoName | null")]
    pub bar_vibrato: Option<Option<String>>,
    /// The pattern of a rasgueado, `null` for none.
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = "RasgueadoName | null")]
    pub rasgueado: Option<Option<String>>,
    /// The finger of a knock on the guitar's top, `null` for none.
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = "GolpeName | null")]
    pub golpe: Option<Option<String>>,
    /// A slur for legato playing: from a beat to the one after it, or over several beats of a
    /// selection.
    pub legato: Option<bool>,
}

/// A chord to add or to replace (`id` set). Strings are lowest first, `null` is a string that
/// isn't played, 0 an open one.
#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct ChordJson {
    /// The chord to replace; absent when adding one.
    pub id: Option<IdText>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub show_diagram: bool,
    /// The fret at the top of the grid; absent: 1.
    pub first_fret: Option<u8>,
    #[serde(default)]
    pub frets: Vec<Option<u8>>,
    /// Frets where a bar lies across the strings; absent: found from the frets.
    pub barres: Option<Vec<u8>>,
    /// Per string, lowest first: the finger that presses it, 1 to 4 for index to pinky and 0
    /// for the thumb; null for none. Absent: the chord keeps its fingers while its frets stay
    /// the same, and has none otherwise.
    pub fingers: Option<Vec<Option<u8>>>,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AddChordJson {
    pub chord: ChordJson,
    /// Also put it on the beat(s) of the target.
    #[serde(default)]
    pub set_on_beat: bool,
}

#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct PartialBarJson {
    pub repeat_start: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    pub repeat_end: Option<Option<u32>>,
    pub alternate_endings: Option<u32>,
    /// Navigation marks ([`TARGET_NAMES`]); replaces the bar's.
    #[ts(optional, type = "Array<TargetName>")]
    pub targets: Option<Vec<String>>,
    /// Jumps at the end of the bar ([`JUMP_NAMES`]); replaces the bar's.
    #[ts(optional, type = "Array<JumpName>")]
    pub jumps: Option<Vec<String>>,
    #[ts(optional, type = "TripletFeel")]
    pub triplet_feel: Option<String>,
    pub double_bar: Option<bool>,
    /// No meter from here to the next bar without it (#139).
    pub free_time: Option<bool>,
    /// Makes the song's first bar a pickup bar, or a whole bar again; refused elsewhere.
    pub pickup: Option<bool>,
    /// The simile sign (#179) of the target's bars in its staves, in place of their notes;
    /// `null` takes the signs away.
    #[serde(default, deserialize_with = "double_option")]
    #[ts(optional, type = "SimileName | null")]
    pub simile: Option<Option<String>>,
    /// The text above the bar's first beat, in the target's staff and voice (#138).
    pub text: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct PartialTrackJson {
    /// The track to change; without it, the track of the target.
    pub track: Option<IdText>,
    pub name: Option<String>,
    pub short_name: Option<String>,
    /// `#rrggbb`.
    pub color: Option<String>,
    /// The drum grid's lanes in order; `null` takes them back to the default.
    #[serde(default, deserialize_with = "double_option")]
    pub drum_lanes: Option<Option<Vec<DrumLaneJson>>>,
    /// The drum grid's groups shown collapsed (issue #338), by name (`"crash"`, `"hiHat"` …),
    /// saved with the lanes in the same step; without `drumLanes`, with the saved ones.
    #[ts(optional, type = "Array<DrumGroupId>")]
    pub drum_collapsed: Option<Vec<String>>,
    /// Which notation the track shows (issue #141); what is absent stays as it is.
    pub notation: Option<PartialNotationJson>,
    /// How much the track's player varies timing, strength and touch, in percent, 0 (exact)
    /// to 100; a new track starts at 50 (#606).
    pub humanize: Option<u16>,
    /// Adrian mode (#713): `humanize` goes up to 300. Off, an amount above 100 becomes 100.
    pub adrian_mode: Option<bool>,
    /// `true`: a grand staff (a second staff is added), `false`: a single staff (the notes of
    /// the other staves move onto the first). Issue #141.
    pub grand_staff: Option<bool>,
    /// The SoundFont bank of the track's program, or on a drum track its kit (the program in
    /// bank 128); see `model::Instrument::midi_bank`. Issue #487. With `instrument`, the bank
    /// the new instrument starts with (default 0).
    pub bank: Option<u8>,
    /// Another instrument for the track: an id of the General MIDI catalogue, as for a new
    /// track (`AddTrackJson::instrument`). The track gets the instrument's staves, clefs and
    /// strings, and keeps its notes: they keep their pitch, moved by octaves where the new
    /// strings can't reach them (#523). One undo step.
    #[ts(optional, type = "InstrumentId")]
    pub instrument: Option<String>,
}

/// Which notation a track shows: standard notation, tab or both (issue #141), and a staff of
/// slashes with the rhythm (#176).
#[derive(Clone, Copy, Debug, Serialize, TS)]
pub struct NotationJson {
    pub standard: bool,
    pub tab: bool,
    pub slash: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct PartialNotationJson {
    pub standard: Option<bool>,
    pub tab: Option<bool>,
    pub slash: Option<bool>,
}

/// A lane of the drum grid: `{"piece": index}` of the track's kit, or `{"midi": note}` for a
/// General MIDI sound the kit lacks.
#[derive(Clone, Debug, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct DrumLaneJson {
    pub piece: Option<u16>,
    pub midi: Option<u8>,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct TuningChange {
    pub staff: IdText,
    /// MIDI pitch of each open string, lowest first.
    pub strings: Vec<u8>,
    /// "frets": the notes keep their frets; "pitches": they are fingered again.
    #[ts(type = r#""frets" | "pitches""#)]
    pub keep: String,
    /// Where the old strings sit among the new ones: old string `i` becomes string
    /// `i + shift`. 1 is a string added below, -1 the lowest string removed; 0 a string added
    /// or removed above, or none. Every note stays on its own string, notes on a string that
    /// is gone are deleted, and the staff's chord diagrams follow (#655). Absent: the notes
    /// keep their string numbers (and with "pitches" are fingered again, dropping none).
    pub shift: Option<i8>,
}

#[derive(Clone, Debug, Deserialize, TS)]
pub struct CapoChange {
    pub staff: IdText,
    pub fret: u8,
    #[ts(type = r#""frets" | "pitches""#)]
    pub keep: String,
}

#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct PartialSongJson {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub words: Option<String>,
    pub music: Option<String>,
    pub copyright: Option<String>,
    pub tabber: Option<String>,
    pub instructions: Option<String>,
    pub notices: Option<String>,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AddTrackJson {
    /// The instrument of the new track: an id of the General MIDI catalogue
    /// (`model::instruments`, #483; the UI lists it with the `instruments` read of the player).
    /// The words of the five first presets ("electricGuitar", "acousticGuitar", "bass", "drums"
    /// and "piano"), also under the old name `preset`, still work (`crate::tracks`).
    #[serde(alias = "preset")]
    #[ts(type = "InstrumentId")]
    pub instrument: String,
    /// The track the new one goes after. Without `after` and `before`, it is the last track.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub after: Option<IdText>,
    /// The track the new one goes before (#575: "add track above this track"); not together
    /// with `after`.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub before: Option<IdText>,
    /// The track's name (the UI words it; empty: shown as "Track n").
    #[serde(default)]
    pub name: String,
    /// The track's short name, the abbreviation shown beside the staves after the first system
    /// (#573; the UI words it from the instrument). Default: the first four characters of the
    /// name.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub short_name: Option<String>,
    /// The SoundFont bank the track starts with, 0 to 127 (#484): a variation of the
    /// instrument's program from the SoundFont's other banks, or on the drum kit the kit
    /// (`model::Instrument::midi_bank`). Part of the same undo step as the track. Default: 0.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub bank: Option<u8>,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[ts(optional_fields = nullable)]
pub struct MoveTrackJson {
    pub track: IdText,
    #[serde(default)]
    pub before: Option<IdText>,
}

/// One edit of [`Changes::tempo_edits`]: the tempo change `change`, moved to the bar with ID
/// `bar` at `offset` (whole notes into it, default the start) with `tempo`, or removed when
/// `tempo` is `null`.
#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct TempoEditJson {
    pub change: IdText,
    pub bar: IdText,
    pub offset: Option<[i64; 2]>,
    #[serde(default)]
    pub tempo: Option<TempoJson>,
}

#[derive(Clone, Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct Changes {
    pub duration: Option<DurationJson>,
    #[ts(optional, type = "DynamicName")]
    pub dynamic: Option<String>,
    pub note_effects: Option<PartialNoteFx>,
    pub beat_effects: Option<PartialBeatFx>,
    pub time_signature: Option<SignatureChange<[u8; 2]>>,
    pub key_signature: Option<SignatureChange<KeyJson>>,
    /// The clef (#177) of the target's bar in its staff; with several bars selected, of those
    /// in the selection's staves, whatever `scope` is.
    pub clef: Option<SignatureChange<ClefJson>>,
    /// Polymeter: the meter of the target's staff.
    pub meter: Option<MeterChange>,
    /// `null` removes the tempo change at the target's bar.
    #[serde(default, deserialize_with = "double_option")]
    pub tempo: Option<Option<TempoJson>>,
    /// With `tempo`: where in the target's bar the change sits, in whole notes
    /// (`[numerator, denominator]`; default the start of the bar). The tempo lane uses it.
    pub tempo_offset: Option<[i64; 2]>,
    /// With `tempo`: the ID of the tempo change to set or remove (a set moves it to the
    /// target's bar and `tempo_offset`), instead of the one at the bar's position.
    pub tempo_change: Option<IdText>,
    /// Several tempo edits at once (the lane panel moving or deleting a selection), one undo
    /// step. Each names the change to set or remove and, for a set, where it goes.
    pub tempo_edits: Option<Vec<TempoEditJson>>,
    /// `null` removes the section that starts at the target's bar.
    #[serde(default, deserialize_with = "double_option")]
    pub section: Option<Option<SectionTextJson>>,
    /// Sets (`null` clears) the groove of the section the target's bar belongs to; an error
    /// if the bar is in no section.
    #[serde(default, deserialize_with = "double_option")]
    pub groove: Option<Option<GrooveJson>>,
    pub bar: Option<PartialBarJson>,
    pub track: Option<PartialTrackJson>,
    pub tuning: Option<TuningChange>,
    pub capo: Option<CapoChange>,
    pub song: Option<PartialSongJson>,
    /// Stylesheet settings by key, `null` for the default (module `crate::stylesheet`).
    #[ts(optional, type = "StylesheetChange")]
    pub stylesheet: Option<serde_json::Map<String, Value>>,
    pub add_track: Option<AddTrackJson>,
    pub remove_track: Option<IdText>,
    pub move_track: Option<MoveTrackJson>,
    /// The chord of the target beats: an ID of the staff's chords, `null` for none.
    #[serde(default, deserialize_with = "double_option")]
    pub chord: Option<Option<IdText>>,
    /// Adds a chord to the target's staff.
    pub add_chord: Option<AddChordJson>,
    /// Names a chord from the notes of the target beats (the beat at the cursor, or those of
    /// the selection that have notes), adds it to the staff unless it has the same one, and
    /// puts it on the beat.
    pub chord_from_notes: Option<bool>,
    /// Replaces a chord of the target's staff.
    pub set_chord: Option<ChordJson>,
    /// Removes a chord of the target's staff; beats that showed it show none.
    pub remove_chord: Option<IdText>,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InspectorSet {
    pub target: Target,
    pub set: Changes,
    /// The song's revision the changes were worked out from, if they were: if the song has changed
    /// since, they are refused (issue #904).
    #[serde(default)]
    #[ts(as = "Option<f64>", optional)]
    pub revision: Option<u64>,
}

/// A field that can be absent (leave it), `null` (clear it) or a value.
fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Some(Option::deserialize(deserializer)?))
}

// ---- The drum grid ----------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DrumGridRequest {
    pub track: IdText,
    pub first_bar: usize,
    pub bars: usize,
    /// The grid step in whole notes: `[1, 16]`.
    pub step: [u32; 2],
}

#[derive(Clone, Debug, Deserialize, TS)]
pub struct HitSet {
    #[ts(type = "DynamicName")]
    pub dynamic: String,
    #[serde(default)]
    pub accent: bool,
    #[serde(default)]
    pub ghost: bool,
}

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct DrumGridSet {
    /// The song's revision the change was worked out from ([`DrumGrid::revision`]): if the song has
    /// changed since, the write is refused (issue #901).
    #[serde(default)]
    #[ts(as = "f64")]
    pub revision: Option<u64>,
    /// The voice whose hit this changes, if it has one there.
    #[serde(default)]
    pub voice: Option<u8>,
    pub track: IdText,
    pub bar: IdText,
    pub step: [u32; 2],
    pub index: u32,
    pub piece: u16,
    /// The sound's MIDI note as the client knows it: where the kit has another sound at `piece`
    /// by now (an undo took one out), the hit goes to the kit's piece on this note, else as
    /// `addPiece`.
    #[serde(default)]
    pub midi: Option<u8>,
    /// `null` clears the hit.
    #[serde(default)]
    pub hit: Option<HitSet>,
    /// A sound of the General MIDI kit (its MIDI note) that the track's kit lacks: its piece is
    /// added to the kit with the hit, and `piece` is ignored.
    #[serde(default)]
    pub add_piece: Option<u8>,
    /// With `hit: null`: clears every hit of the sound from the step for this long, in whole
    /// notes (a tile over several notes, issue #338).
    #[serde(default)]
    pub span: Option<[u32; 2]>,
}

/// Several hits of the drum grid set or cleared as one undo step (a paste, a cut, Delete).
#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DrumGridWrite {
    /// The song's revision the change was worked out from ([`DrumGrid::revision`]): if the song has
    /// changed since, the write is refused (issue #901).
    #[serde(default)]
    #[ts(as = "f64")]
    pub revision: Option<u64>,
    pub track: IdText,
    pub step: [u32; 2],
    pub hits: Vec<HitWrite>,
    /// Beats divided anew (triplet or straight, issue #338), before the hits are written.
    #[serde(default)]
    #[ts(as = "Option<Vec<BeatDivision>>", optional)]
    pub beats: Vec<BeatDivision>,
    /// All or nothing: a hit that can't be written refuses the whole write (hits that move are
    /// cleared where they were, so none may get lost).
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub whole: bool,
}

/// A hit of the grid as the song has it before a write: `at` is its time in the bar, in whole
/// notes.
#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HitFrom {
    pub bar: IdText,
    pub at: [u32; 2],
    pub piece: u16,
    pub voice: u8,
}

/// A beat (a quarter note) of a bar divided anew: `division` 3 or 6 (eighth or 16th
/// triplets), or 0 for straight cells of `straight` whole notes. The hits in it move to the
/// nearest new cell.
#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BeatDivision {
    pub bar: IdText,
    pub beat: u32,
    pub division: u8,
    #[serde(default = "sixteenth")]
    pub straight: [u32; 2],
}

fn sixteenth() -> [u32; 2] {
    [1, 16]
}

/// One hit of a [`DrumGridWrite`]: as [`DrumGridSet`], without track and step.
#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields = nullable)]
pub struct HitWrite {
    /// The voice whose hit this changes, if it has one there; with `from`, the voice it is
    /// written in.
    #[serde(default)]
    pub voice: Option<u8>,
    pub bar: IdText,
    pub index: u32,
    pub piece: u16,
    #[serde(default)]
    pub midi: Option<u8>,
    #[serde(default)]
    pub hit: Option<HitSet>,
    #[serde(default)]
    pub add_piece: Option<u8>,
    /// This hit's own step (a cell of a triplet beat), else the write's.
    #[serde(default)]
    pub step: Option<[u32; 2]>,
    #[serde(default)]
    pub span: Option<[u32; 2]>,
    /// The hit this one is moved or copied from: it has everything that one's note has (a heavy
    /// accent, let ring …), with the dynamic, accent and ghost of `hit`.
    #[serde(default)]
    pub from: Option<HitFrom>,
}

// ---- Names ---------------------------------------------------------------------------------------

pub const VALUE_NAMES: [&str; 11] = [
    "long",
    "doubleWhole",
    "whole",
    "half",
    "quarter",
    "eighth",
    "sixteenth",
    "thirtySecond",
    "sixtyFourth",
    "oneHundredTwentyEighth",
    "twoHundredFiftySixth",
];

pub const DYNAMIC_NAMES: [&str; 8] = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"];

/// The names of [`model::DirectionTarget`] in the inspector's JSON, in the enum's order.
/// The clefs, in the order of [`model::Clef`].
pub const CLEF_NAMES: [&str; 5] = ["treble", "bass", "alto", "tenor", "neutral"];
/// The octave signs, in the order of [`model::OctaveSign`].
pub const OCTAVE_NAMES: [&str; 4] = ["8va", "8vb", "15ma", "15mb"];
/// How wide a vibrato is, and the finger of a golpe ([`model::Vibrato`], [`model::Golpe`]).
pub const VIBRATO_NAMES: [&str; 2] = ["slight", "wide"];
pub const GOLPE_NAMES: [&str; 2] = ["finger", "thumb"];
/// The simile signs: over one bar or over two (#179).
pub const SIMILE_NAMES: [&str; 2] = ["single", "double"];
/// The fermatas, in the order of [`model::FermataKind`].
pub const FERMATA_NAMES: [&str; 3] = ["short", "medium", "long"];
/// What a pedal mark does, in the order of [`model::Pedal`] (#238).
pub const PEDAL_NAMES: [&str; 3] = ["down", "change", "up"];
pub const TARGET_NAMES: [&str; 5] = ["coda", "doubleCoda", "segno", "segnoSegno", "fine"];

/// The names of [`model::DirectionJump`] in the inspector's JSON, in the enum's order.
pub const JUMP_NAMES: [&str; 14] = [
    "daCapo",
    "daCapoAlCoda",
    "daCapoAlDoubleCoda",
    "daCapoAlFine",
    "dalSegno",
    "dalSegnoAlCoda",
    "dalSegnoAlDoubleCoda",
    "dalSegnoAlFine",
    "dalSegnoSegno",
    "dalSegnoSegnoAlCoda",
    "dalSegnoSegnoAlDoubleCoda",
    "dalSegnoSegnoAlFine",
    "daCoda",
    "daDoubleCoda",
];

/// How many times a repeated range can be played, set in the inspector.
pub const MAX_REPEAT: u32 = 32;

pub const FEEL_NAMES: [&str; 7] = [
    "none",
    "triplet8th",
    "triplet16th",
    "dotted8th",
    "dotted16th",
    "scottish8th",
    "scottish16th",
];

/// The names of [`model::SwingGrid`] in the inspector's JSON, in the enum's order.
pub const GRID_NAMES: [&str; 2] = ["eighth", "sixteenth"];

pub fn duration_json(d: Duration) -> DurationJson {
    DurationJson {
        value: VALUE_NAMES[d.value as usize].into(),
        dots: d.dots,
        tuplet: d.tuplet.map(|t| [t.actual, t.normal]),
        outer_tuplet: d.tuplet.and_then(|t| t.outer).map(|t| [t.actual, t.normal]),
    }
}

pub fn parse_duration(d: &DurationJson) -> Result<Duration, Error> {
    let at = VALUE_NAMES
        .iter()
        .position(|n| *n == d.value)
        .ok_or_else(|| Error::Request(format!("not a note value: {}", d.value)))?;
    let value = crate::edit::NOTE_VALUES[at];
    let value: NoteValue = value;
    if d.dots > 3 {
        return Err(Error::Request("too many dots".into()));
    }
    let ratio = |pair: Option<[u8; 2]>| match pair {
        Some([actual, normal]) if actual >= 2 && normal >= 1 => {
            Ok(Some(Ratio::new(actual, normal)))
        }
        Some(_) => Err(Error::Request("not a tuplet".into())),
        None => Ok(None),
    };
    let tuplet = match (ratio(d.tuplet)?, ratio(d.outer_tuplet)?) {
        (None, None) => None,
        (Some(inner), outer) => Some(Tuplet {
            outer,
            ..Tuplet::new(inner.actual, inner.normal)
        }),
        (None, Some(_)) => {
            return Err(Error::Request(
                "an outer tuplet without an inner one".into(),
            ));
        }
    };
    Ok(Duration {
        value,
        dots: d.dots,
        tuplet,
    })
}

pub fn dynamic_name(d: Dynamic) -> &'static str {
    DYNAMIC_NAMES[d as usize]
}

pub fn parse_dynamic(text: &str) -> Result<Dynamic, Error> {
    DYNAMIC_NAMES
        .iter()
        .position(|n| *n == text)
        .map(|k| crate::edit::DYNAMICS[k])
        .ok_or_else(|| Error::Request(format!("not a dynamic: {text}")))
}
