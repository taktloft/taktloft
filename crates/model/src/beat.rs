// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Staves, bars, voices and beats.

use crate::{
    Bend, Chord, Duration, Dynamic, Golpe, Grace, Id, MeterRegion, Note, OctaveSign, Pedal,
    Rasgueado, Score, Simile, Vibrato,
};
use timing::Rational;

#[derive(Clone, Debug, PartialEq)]
pub struct Staff {
    pub id: Id,
    /// MIDI pitch of each open string, **lowest string first**. Empty for instruments without
    /// strings.
    pub tuning: Vec<u8>,
    pub capo_fret: u8,
    /// One bar per master bar: `bars[i]` belongs to `Score::master_bars[i]`.
    pub bars: Vec<Bar>,
    /// Polymeter: ranges of master bars in which this staff has its own bars. Where a region
    /// applies, its local bars replace `bars` (see [`Score::staff_timeline`]).
    pub regions: Vec<MeterRegion>,
    /// The chords beats of this staff can refer to, ordered by ID.
    pub chords: Vec<Chord>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub clef: Clef,
    /// The octave sign of the clef, see [`crate::BarClef`].
    pub clef_octave: Option<OctaveSign>,
    /// The simile sign stored here; what counts is [`crate::Score::simile`].
    pub simile: Option<Simile>,
    /// Only voices that have content, ordered by slot.
    pub voices: Vec<Voice>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Clef {
    #[default]
    Treble,
    Bass,
    Alto,
    Tenor,
    /// Percussion clef.
    Neutral,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    /// Voice number 0–3 (Guitar Pro's voices 1–4).
    pub slot: u8,
    pub beats: Vec<Beat>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    pub id: Id,
    pub duration: Duration,
    /// Grace beats are played before or on the following beat and don't fill the bar.
    pub grace: Option<Grace>,
    pub dynamic: Dynamic,
    /// A pick-stroke, strum or arpeggio mark, if the beat has one.
    pub stroke: Option<Stroke>,
    /// Marks that colour the whole beat: tremolo picking, fades, slap and pop, whammy bar,
    /// hairpins.
    pub marks: BeatMarks,
    /// The chord written above the beat: an entry of [`Staff::chords`]. A reference to a
    /// chord that isn't there (removed by someone else meanwhile) shows nothing.
    pub chord: Option<Id>,
    /// The lyrics sung on the beat: one syllable per lyric line (the index is the line), empty
    /// for no syllable on that line; at most [`MAX_LYRIC_LINES`] lines. A syllable ending in `-`
    /// continues its word on the next sung beat; `_` alone extends the previous syllable.
    pub lyrics: Vec<String>,
    /// Free text written above the staff at the beat ("with distortion"); empty for none. One
    /// line: [`one_line`] turns line breaks into spaces.
    pub text: String,
    /// Empty: the beat is a rest.
    pub notes: Vec<Note>,
}

/// Everything about a beat except its ID and notes.
#[derive(Clone, Debug, PartialEq)]
pub struct BeatProperties {
    pub duration: Duration,
    pub grace: Option<Grace>,
    pub dynamic: Dynamic,
    pub stroke: Option<Stroke>,
    pub marks: BeatMarks,
    pub chord: Option<Id>,
    pub lyrics: Vec<String>,
    pub text: String,
}

/// Marks on a beat that Guitar Pro stores per beat (or per note, but meant for the beat).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BeatMarks {
    /// Tremolo picking: the number of slashes on the stem (1 = eighths, 2 = sixteenths,
    /// 3 = thirty-seconds); 0 for none.
    pub tremolo_picking: u8,
    pub fade: Option<Fade>,
    pub slap: Option<Slap>,
    /// Whammy (tremolo) bar: a curve of the same shape as a bend; values are negative for a
    /// dip.
    pub whammy: Option<Bend>,
    /// A crescendo or decrescendo hairpin over the beat. Consecutive beats of a voice with the
    /// same hairpin form one, which leads to the dynamic of the beat after them.
    pub hairpin: Option<Hairpin>,
    /// An octave sign over the beat (#178). Consecutive beats of a voice with the same one
    /// share a dashed bracket.
    pub octave: Option<OctaveSign>,
    /// A ring break (#697): every note of the staff still ringing from an earlier beat stops
    /// where this beat starts, and a let ring line ends before it and begins again on it.
    pub ring_break: bool,
    /// What happens with the instrument's sustain pedal where the beat starts (#238).
    pub pedal: Option<Pedal>,
    /// The beat is written as a slash (#176): its rhythm, without its notes, which stay and
    /// sound.
    pub slashed: bool,
    /// Vibrato with the whammy bar (#185), on every note of the beat.
    pub bar_vibrato: Option<Vibrato>,
    /// The notes are strummed several times (#185).
    pub rasgueado: Option<Rasgueado>,
    /// A knock on the guitar's top (#185).
    pub golpe: Option<Golpe>,
    /// A legato slur to the next beat of the voice (#185): only the first beat of the slur is
    /// picked.
    pub legato: bool,
    /// The grace beat is heard for its note value (#797), as grace notes made or changed in
    /// Taktloft are. Without it, as in every imported song, it sounds as a 32nd at most.
    pub grace_by_value: bool,
}

impl BeatMarks {
    pub fn is_empty(&self) -> bool {
        *self == BeatMarks::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fade {
    In,
    Out,
    VolumeSwell,
}

/// Guitar Pro's crescendo and decrescendo hairpins (`<Hairpin>` of a beat).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hairpin {
    /// Louder.
    Crescendo,
    /// Softer.
    Decrescendo,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slap {
    Tap,
    Slap,
    Pop,
}

/// The most a strum can be [early](StrokeKind::Brush): its last string sounds on the beat.
pub const MAX_STRUM_EARLY: u16 = 1000;

/// `text` as a beat's [free text](Beat::text): in one line, without space around it.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How the strings of a beat are struck, as marked in the score (Guitar Pro's PickStroke,
/// Brush and Arpeggio). Unmarked beats are left to the player (or the playback compiler).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke {
    pub direction: StrokeDirection,
    pub kind: StrokeKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeDirection {
    /// From the lowest string towards the highest.
    Down,
    Up,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrokeKind {
    /// The pick's direction only.
    Pick,
    /// A strum whose notes are spread over `length` (whole notes, from the first string to
    /// the last); zero when the score doesn't say ("natural"). `early` is how much of the
    /// strum lies before the beat, in per mille up to [`MAX_STRUM_EARLY`]: at 0 its first
    /// string sounds on the beat, at the most its last one does.
    Brush { length: Rational, early: u16 },
    /// A rolled (arpeggiated) chord.
    Arpeggio,
}

impl Beat {
    pub fn properties(&self) -> BeatProperties {
        BeatProperties {
            duration: self.duration,
            grace: self.grace,
            dynamic: self.dynamic,
            stroke: self.stroke,
            marks: self.marks.clone(),
            chord: self.chord,
            lyrics: self.lyrics.clone(),
            text: self.text.clone(),
        }
    }

    pub fn set_properties(&mut self, p: BeatProperties) {
        self.duration = p.duration;
        self.grace = p.grace;
        self.dynamic = p.dynamic;
        self.stroke = p.stroke;
        self.marks = p.marks;
        self.chord = p.chord;
        self.lyrics = p.lyrics;
        self.text = p.text;
    }

    /// A rest with these properties.
    pub fn rest(id: Id, p: BeatProperties) -> Beat {
        Beat {
            id,
            duration: p.duration,
            grace: p.grace,
            dynamic: p.dynamic,
            stroke: p.stroke,
            marks: p.marks,
            chord: p.chord,
            lyrics: p.lyrics,
            text: p.text,
            notes: Vec::new(),
        }
    }

    pub fn is_rest(&self) -> bool {
        self.notes.is_empty()
    }

    /// How much of the bar this beat fills: zero for grace beats.
    pub fn bar_fill(&self) -> Rational {
        if self.grace.is_some() {
            Rational::ZERO
        } else {
            self.duration.length()
        }
    }
}

impl Score {
    /// Iterates over every bar of every staff of every track.
    pub fn bars(&self) -> impl Iterator<Item = &Bar> {
        self.tracks
            .iter()
            .flat_map(|t| t.staves.iter())
            .flat_map(|s| s.bars.iter())
    }
}

impl Bar {
    pub fn beats(&self) -> impl Iterator<Item = &Beat> {
        self.voices.iter().flat_map(|v| v.beats.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duration::tests::duration;
    use crate::{IdGen, NoteValue};

    #[test]
    fn a_text_becomes_one_line() {
        assert_eq!(one_line("  let\r\nfeedback\tring "), "let feedback ring");
        assert_eq!(one_line(" \n "), "");
    }

    #[test]
    fn grace_beats_do_not_fill_the_bar() {
        let mut ids = IdGen::default();
        let mut beat = Beat {
            id: ids.next_id(),
            duration: duration(NoteValue::Eighth, 0, None),
            grace: None,
            dynamic: Dynamic::MF,
            stroke: None,
            marks: BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes: Vec::new(),
        };
        assert_eq!(beat.bar_fill(), Rational::new(1, 8));
        assert!(beat.is_rest());
        beat.grace = Some(Grace::BeforeBeat);
        assert_eq!(beat.bar_fill(), Rational::ZERO);
    }
}
