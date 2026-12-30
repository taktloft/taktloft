// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lanes above and below the staves that techniques, chords, lyrics and dynamics need,
//! and what decides how many a score has.

use super::*;
use crate::column::chords::ChordLook;

/// Space above the first staff at least: bar numbers and section names.
pub(super) const TOP_MARGIN: f32 = 5.0;
/// Above a five-line staff: stems up, beams, ledger lines. Drum staves need more: hi-hats
/// and cymbals sit above the staff with their stems up. These are minimums: a staff whose
/// notes reach further gets more (`notation::pitch_reach`), the same in every system.
pub(super) const ABOVE_STANDARD: f32 = 2.5;
pub(super) const ABOVE_PERCUSSION: f32 = 5.0;
/// Above and below the lines a staff of slashes would have if it had five.
pub(super) const ABOVE_SLASH: f32 = 3.0;
pub(super) const BELOW_SLASH: f32 = 1.0;
/// Above a tab staff, below its technique lanes.
pub(super) const ABOVE_TAB: f32 = 0.8;
/// Below a five-line staff: stems, ledger lines.
pub(super) const BELOW_STANDARD: f32 = 7.5;
/// Below a tab staff: the rhythm.
pub(super) const BELOW_TAB: f32 = 6.0;
/// Below a tab staff without rhythm (the stylesheet hides it under standard notation).
pub(super) const BELOW_TAB_PLAIN: f32 = 2.5;
pub(super) const BETWEEN_TRACKS: f32 = 1.5;
/// Room kept beyond the furthest notehead of a staff: its ledger lines' ends and marks.
pub(super) const REACH_MARGIN: f32 = 1.5;

/// Heights of the lanes above a staff and above the system, in staff spaces.
pub(super) const BEND_LANE: f32 = 2.9;
pub(super) const VIBRATO_LANE: f32 = 1.2;
/// The whammy bar's curve: room above its resting line and below it.
pub(super) const WHAMMY_LANE: f32 = 3.0;
pub(super) const WHAMMY_REST: f32 = 1.0;
pub(super) const TEXT_LANE: f32 = 1.4;
/// Free text above a staff.
pub(super) const FREE_TEXT_LANE: f32 = 2.0;
pub(super) const FREE_TEXT_BASELINE: f32 = 1.4;
/// Fermatas above a staff.
pub(super) const FERMATA_LANE: f32 = 2.2;
pub(super) const FERMATA_BASELINE: f32 = 1.8;
/// Octave signs above and below a five-line staff.
pub(super) const OCTAVE_LANE: f32 = 2.2;
pub(super) const OCTAVE_BASELINE: f32 = 1.8;
pub(super) const VOLTA_LANE: f32 = 2.0;
pub(super) const DIRECTION_LANE: f32 = 2.6;
/// Distance between the rows of a lane of directions.
pub(crate) const DIRECTION_ROW: f32 = 1.4;
pub(super) const SECTION_LANE: f32 = 2.2;
/// Tempo marks (♩ = 120) above the system.
pub(super) const TEMPO_LANE: f32 = 2.8;
/// What the bracket of a triplet feel beside them needs more.
pub(super) const FEEL_ROOM: f32 = 0.9;
/// The chord names above a staff, and the room of a fretboard diagram (with the x and o row
/// over its strings); a diagram's name sits in a second name row above it. Fingering, when a
/// chord has it, takes a row below the grid.
pub(super) const CHORD_NAME_LANE: f32 = 2.2;
pub(crate) const CHORD_DIAGRAM_LANE: f32 = 6.2;
pub(crate) const CHORD_FINGER_LANE: f32 = 1.5;
/// The kinds of chord a staff shows ([`chord_shape`]): a name only, a diagram, and fingering
/// under the diagram.
pub(crate) const CHORD_NAME: u8 = 1;
pub(crate) const CHORD_DIAGRAM: u8 = 2;
pub(crate) const CHORD_FINGERING: u8 = 4;
/// From a lane's top edge to the baseline of its text.
pub(super) const TEXT_BASELINE: f32 = 1.05;
/// Lyrics: the height of one line below a staff, and from the top of the room to the
/// baseline of the first.
pub(crate) const LYRIC_LINE: f32 = 1.9;
pub(super) const LYRIC_BASELINE: f32 = 1.5;
/// Dynamics below a five-line staff: what they keep clear of below the bottom line (stems
/// down and the notes' own reach, if more), from there to the marks' baseline, and the room
/// kept below the baseline.
pub(super) const DYNAMICS_CLEAR: f32 = 2.5;
pub(super) const DYNAMICS_BASELINE: f32 = 1.2;
pub(super) const DYNAMICS_DESCENT: f32 = 0.8;
/// Dynamics below a tab staff without standard notation: from the end of its room (the
/// rhythm) to the baseline, and the height they add.
pub(super) const DYNAMICS_TAB_BASELINE: f32 = 1.0;
pub(super) const DYNAMICS_TAB_LANE: f32 = 2.0;

/// The sustain pedal below a track: from the end of its room to the line, and the height it
/// adds.
pub(super) const PEDAL_BASELINE: f32 = 2.0;
pub(super) const PEDAL_LANE: f32 = 2.6;

/// Lanes above the staff that shows a staff's techniques (its tab, or its five-line staff
/// when it has no tab), one per kind of technique the staff uses anywhere in the song, so
/// that "P.M.", "let ring", vibrato and bends never overlap (Guitar Pro's effect bands).
/// Each is a y: the baseline of the lane's text, the centre of the vibrato line, or the
/// height that bend arrows reach.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lanes {
    pub let_ring: Option<f32>,
    pub palm_mute: Option<f32>,
    pub harmonic: Option<f32>,
    pub vibrato: Option<f32>,
    /// Vibrato with the whammy bar: the middle of its saw-tooth line.
    pub bar_vibrato: Option<f32>,
    /// "rasg." and its dashed line (baseline of the text).
    pub rasgueado: Option<f32>,
    pub bend: Option<f32>,
    /// Trills, slap, pop, tap, golpe, pick strokes and fades (baseline of the text).
    pub marks: Option<f32>,
    /// The whammy bar: y of the line the curve starts from.
    pub whammy: Option<f32>,
    /// Free text on the beats: its baseline, above everything else that belongs to the staff
    /// alone. It is above the upper of the two when a staff is drawn as notation and tab.
    pub text: Option<f32>,
    /// Fermatas: the bottom of the signs, under the free text. Every staff has them, as `text`
    /// on the upper of its two drawn ones.
    pub fermata: Option<f32>,
    /// Octave signs (8va, 15ma) above a five-line staff: the baseline of the sign, under the
    /// fermatas. `None` when the staff has none.
    pub octave_above: Option<f32>,
    /// 8vb and 15mb below it, above the dynamics.
    pub octave_below: Option<f32>,
    /// Dynamics (ppp … fff) and hairpins, below the staff that also has the lyrics, right
    /// under its notes: the baseline of the marks. `None` when the staff has none to show, or
    /// the stylesheet hides them ([`Switch::HideDynamics`]).
    pub dynamics: Option<f32>,
    /// Lyrics, below the staff (its standard notation when shown, else its tab): the baseline
    /// of the first line, and how many lines the staff has, one below the other.
    pub lyrics: Option<f32>,
    pub lyric_lines: u8,
    /// The sustain pedal, under everything else of the track's lowest staff: the bottom of its
    /// line, or the baseline of the classic signs.
    pub pedal: Option<f32>,
    /// Chords of a staff other than the first (those of the first are in [`SystemLanes`]),
    /// above the staff: like `SystemLanes::chord_name` and `chord_diagram`.
    pub chord_name: Option<f32>,
    pub chord_diagram: Option<f32>,
}

impl Lanes {
    pub(super) fn shift(&mut self, dy: f32) {
        for value in [
            &mut self.let_ring,
            &mut self.palm_mute,
            &mut self.harmonic,
            &mut self.vibrato,
            &mut self.bar_vibrato,
            &mut self.rasgueado,
            &mut self.bend,
            &mut self.marks,
            &mut self.whammy,
            &mut self.fermata,
            &mut self.octave_above,
            &mut self.octave_below,
            &mut self.text,
            &mut self.dynamics,
            &mut self.lyrics,
            &mut self.pedal,
            &mut self.chord_name,
            &mut self.chord_diagram,
        ]
        .into_iter()
        .flatten()
        {
            *value += dy;
        }
    }

    /// The lanes above the staff, without the dynamics, lyrics and pedal below it.
    pub(crate) fn techniques(self) -> Lanes {
        Lanes {
            octave_below: None,
            dynamics: None,
            lyrics: None,
            lyric_lines: 0,
            pedal: None,
            chord_name: None,
            chord_diagram: None,
            ..self
        }
    }
}

/// The master bars with a tempo change, in order, each once.
pub(super) fn tempo_bars(score: &Score) -> Vec<usize> {
    let mut bars: Vec<usize> = score.tempo_changes.iter().map(|c| c.bar).collect();
    bars.dedup();
    bars
}

/// What is drawn above the first staff: the baselines of bar numbers, directions (Segno,
/// Coda, D.S., …) and section names, and the line of the volta brackets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SystemLanes {
    pub bar_number: f32,
    pub volta: Option<f32>,
    pub direction: Option<f32>,
    /// How many rows of directions the lane has: 2 when a bar has signs and texts that could
    /// meet. `direction` is the baseline of the lower row.
    pub direction_rows: u8,
    pub section: Option<f32>,
    /// Tempo marks, and the feel and free time marks beside them: their baseline. `None` when
    /// the song has neither (the stylesheet can hide the tempo: [`Switch::HideTempo`]).
    pub tempo: Option<f32>,
    /// Whether the song has feel or free time marks: they need more room.
    pub feel: bool,
    /// Whether the staves have room for fermatas ([`Lanes::fermata`]).
    pub fermatas: bool,
    /// Chords of the first staff shown as a name only: the baseline of the name.
    pub chord_name: Option<f32>,
    /// Chords shown with a fretboard diagram: y of the top of the diagram's room; its name is
    /// in the row above.
    pub chord_diagram: Option<f32>,
}

/// Which lanes above the first staff a score needs: they depend on the master bars and the
/// sections only, so this is cheap enough to ask after every edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SystemShape {
    pub(super) volta: bool,
    /// 0 without directions; 2 when a bar has a sign (Segno, Coda) at its start and text
    /// (Fine, D.S., ×N) at its end, which could meet.
    pub(super) direction_rows: u8,
    pub(super) section: bool,
    pub(super) tempo: bool,
    pub(super) feel: bool,
    pub(super) fermatas: bool,
    /// The shown staves with chords and the kinds they show: see [`chord_shape`].
    pub(super) chords: Vec<(usize, u8)>,
}

impl SystemShape {
    pub(super) fn of(score: &Score, options: &Options) -> SystemShape {
        let bars = &score.master_bars;
        let directions = bars.iter().any(|b| {
            !b.targets.is_empty() || !b.jumps.is_empty() || b.repeat_end.is_some_and(|n| n > 2)
        });
        let two_rows = bars.iter().any(|b| {
            b.targets
                .iter()
                .any(|&t| !notation::target_signs(t).0.is_empty())
                && (!b.jumps.is_empty()
                    || b.repeat_end.is_some_and(|n| n > 2)
                    || b.targets
                        .iter()
                        .any(|&t| !notation::target_signs(t).1.is_empty()))
        });
        let feel =
            score.stylesheet.switch(Switch::FeelMarks) && crate::column::feel::has_marks(score);
        let tempo = !score.tempo_changes.is_empty() && !score.stylesheet.switch(Switch::HideTempo);
        SystemShape {
            volta: bars.iter().any(|b| b.alternate_endings != 0),
            direction_rows: match (directions, two_rows) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => 2,
            },
            section: !score.sections.is_empty(),
            tempo: tempo || feel,
            feel,
            fermatas: bars.iter().any(|b| !b.fermatas.is_empty()),
            chords: chord_shape(score, options),
        }
    }

    /// The kinds of chord the shown staff `model` shows (0 for none).
    pub(super) fn chord_kinds(&self, model: usize) -> u8 {
        chord_kinds(&self.chords, model)
    }

    pub(super) fn of_lanes(lanes: &SystemLanes, chords: &[(usize, u8)]) -> SystemShape {
        SystemShape {
            volta: lanes.volta.is_some(),
            direction_rows: lanes.direction_rows,
            section: lanes.section.is_some(),
            tempo: lanes.tempo.is_some(),
            feel: lanes.feel,
            fermatas: lanes.fermatas,
            chords: chords.to_vec(),
        }
    }
}

pub(super) fn chord_kinds(chords: &[(usize, u8)], model: usize) -> u8 {
    chords
        .iter()
        .find(|(m, _)| *m == model)
        .map_or(0, |&(_, kinds)| kinds)
}

/// Where the chords of a staff go, stacked upwards from `edge`: the baseline of the names
/// (if any are written without a diagram), the top of the diagrams' room (their names are in
/// the row above), and the new top edge.
pub(super) fn stack_chords(
    kinds: u8,
    look: &ChordLook,
    mut edge: f32,
) -> (Option<f32>, Option<f32>, f32) {
    let (mut name, mut diagram) = (None, None);
    if kinds & CHORD_NAME != 0 {
        edge -= CHORD_NAME_LANE;
        name = Some(edge + CHORD_NAME_LANE - 0.5);
    }
    if kinds & CHORD_DIAGRAM != 0 {
        let fingering = if kinds & CHORD_FINGERING != 0 {
            CHORD_FINGER_LANE
        } else {
            0.0
        };
        let more_frets = (look.frets as f32 - 5.0) * crate::column::chords::FRET_GAP;
        edge -= (CHORD_DIAGRAM_LANE + more_frets + fingering) * look.size + CHORD_NAME_LANE;
        diagram = Some(edge + CHORD_NAME_LANE);
    }
    (name, diagram, edge)
}

/// The shown staves whose beats use chords, as their indices among the shown staves, with
/// which kinds of chord those beats show ([`CHORD_NAME`]: a name only, [`CHORD_DIAGRAM`]: a
/// diagram, [`CHORD_FINGERING`]: a diagram with fingering). Each staff writes its chords above
/// its own top staff. Cheap for scores without chords: a staff without a chord list isn't
/// looked into, and none is allocated for.
pub(super) fn chord_shape(score: &Score, options: &Options) -> Vec<(usize, u8)> {
    let mut found = Vec::new();
    let mut model = 0;
    for (track_index, track) in score.tracks.iter().enumerate() {
        if !options.shows_track(track_index, score.tracks.len()) {
            continue;
        }
        for staff in &track.staves {
            if !staff.chords.is_empty() {
                let look = ChordLook::above(&score.stylesheet);
                let shows = |chord: &model::Chord| look.shows_diagram(chord);
                let any_diagram = staff.chords.iter().any(shows);
                if !any_diagram && !look.names {
                    model += 1;
                    continue;
                }
                let any_fingering = staff.chords.iter().any(|c| shows(c) && look.has_fingers(c));
                // What a staff with these chords can show at most.
                let most = match (any_diagram, any_fingering) {
                    (false, _) => CHORD_NAME,
                    (true, false) => CHORD_NAME | CHORD_DIAGRAM,
                    (true, true) => CHORD_NAME | CHORD_DIAGRAM | CHORD_FINGERING,
                };
                let mut kinds = 0u8;
                for beat in all_bars(staff).flat_map(Bar::beats) {
                    let Some(chord) = beat
                        .chord
                        .and_then(|id| staff.chords.iter().find(|c| c.id == id))
                    else {
                        continue;
                    };
                    kinds |= if !shows(chord) {
                        if look.names { CHORD_NAME } else { 0 }
                    } else if look.has_fingers(chord) {
                        CHORD_DIAGRAM | CHORD_FINGERING
                    } else {
                        CHORD_DIAGRAM
                    };
                    // Without any diagram in the list the first use settles it.
                    if kinds == most || !any_diagram {
                        break;
                    }
                }
                let names_repeated =
                    look.names && score.stylesheet.choice(Choice::ChordRepeat) == "name";
                if names_repeated && kinds != 0 {
                    kinds |= CHORD_NAME;
                }
                if kinds != 0 {
                    found.push((model, kinds));
                }
            }
            model += 1;
        }
    }
    found
}

/// The bars of a staff as they are drawn: its own, and those of its polymeter regions.
pub(super) fn all_bars(staff: &model::Staff) -> impl Iterator<Item = &Bar> {
    staff.bars.iter().chain(
        staff
            .regions
            .iter()
            .flat_map(|r| r.bars.iter().map(|b| &b.bar)),
    )
}

/// Which techniques occur on a staff, to give it lanes.
#[derive(Default)]
pub(super) struct Uses {
    pub(super) let_ring: bool,
    pub(super) palm_mute: bool,
    pub(super) harmonic: bool,
    pub(super) vibrato: bool,
    pub(super) bar_vibrato: bool,
    pub(super) rasgueado: bool,
    pub(super) bend: bool,
    pub(super) marks: bool,
    pub(super) whammy: bool,
    /// A beat has a text.
    pub(super) text: bool,
    /// How many lyric lines the beats use (the highest line with a syllable, plus one).
    pub(super) lyric_lines: u8,
    /// A dynamic is drawn somewhere: a beat with notes is not *mf* (the dynamic a staff
    /// starts with), so it or the beat after it shows one; or a beat has a hairpin.
    pub(super) dynamics: bool,
    /// An octave sign above the staff, and one below it.
    pub(super) octave_above: bool,
    pub(super) octave_below: bool,
    /// A beat has a mark for the sustain pedal.
    pub(super) pedal: bool,
}

impl Uses {
    pub(super) fn of(staff: &model::Staff, style: &Stylesheet) -> Uses {
        Uses::of_bars(all_bars(staff), style)
    }

    /// What the bars use of what the stylesheet shows.
    pub(super) fn of_bars<'a>(bars: impl Iterator<Item = &'a Bar>, style: &Stylesheet) -> Uses {
        let picks = style.switch(Switch::PickStrokes);
        let hairpins = style.switch(Switch::Hairpins);
        let mut uses = Uses::default();
        for beat in bars.flat_map(Bar::beats) {
            uses.marks |= beat.marks.fade.is_some()
                || beat.marks.slap.is_some()
                || beat.marks.golpe.is_some()
                || (picks
                    && beat
                        .stroke
                        .is_some_and(|s| s.kind == model::StrokeKind::Pick));
            uses.octave_above |= beat.marks.octave.is_some_and(OctaveSign::above);
            uses.octave_below |= beat.marks.octave.is_some_and(|sign| !sign.above());
            uses.pedal |= beat.marks.pedal.is_some();
            uses.whammy |= beat.marks.whammy.is_some();
            uses.bar_vibrato |= beat.marks.bar_vibrato.is_some();
            uses.rasgueado |= beat.marks.rasgueado.is_some();
            uses.text |= !beat.text.is_empty();
            uses.lyric_lines = uses.lyric_lines.max(beat.lyrics.len() as u8);
            uses.dynamics |= (!beat.notes.is_empty() && beat.dynamic != model::Dynamic::MF)
                || (hairpins && beat.marks.hairpin.is_some());
            for note in &beat.notes {
                uses.note(note);
            }
        }
        uses.dynamics &= !style.switch(Switch::HideDynamics);
        uses.text &= style.switch(Switch::FreeTexts);
        if !style.switch(Switch::Lyrics) {
            uses.lyric_lines = 0;
        }
        uses
    }

    /// Whether a technique used here has no lane in `lanes`.
    pub(super) fn lacks_lane_in(&self, lanes: &Lanes) -> bool {
        (self.let_ring && lanes.let_ring.is_none())
            || (self.palm_mute && lanes.palm_mute.is_none())
            || (self.harmonic && lanes.harmonic.is_none())
            || (self.vibrato && lanes.vibrato.is_none())
            || (self.bar_vibrato && lanes.bar_vibrato.is_none())
            || (self.rasgueado && lanes.rasgueado.is_none())
            || (self.bend && lanes.bend.is_none())
            || (self.marks && lanes.marks.is_none())
            || (self.whammy && lanes.whammy.is_none())
    }

    /// Whether an octave sign is drawn on the five-line staff that has `lanes`, and has no room.
    pub(super) fn lacks_octave_in(&self, lanes: &Lanes) -> bool {
        (self.octave_above && lanes.octave_above.is_none())
            || (self.octave_below && lanes.octave_below.is_none())
    }

    /// Whether the lyrics used here need more lines than `lanes` has, or a dynamic is drawn and
    /// there is no room for it.
    pub(super) fn lacks_room_in(&self, lanes: &Lanes) -> bool {
        self.lyric_lines > lanes.lyric_lines || (self.dynamics && lanes.dynamics.is_none())
    }

    /// Whether a text is written over a beat and there is no room for it.
    pub(super) fn lacks_text_in(&self, lanes: &Lanes) -> bool {
        self.text && lanes.text.is_none()
    }

    pub(super) fn note(&mut self, note: &model::Note) {
        let effects = &note.effects;
        self.marks |= effects.trill.is_some() || effects.tapped;
        self.let_ring |= effects.let_ring;
        self.palm_mute |= effects.palm_mute;
        self.harmonic |= effects.harmonic.is_some();
        self.vibrato |= effects.vibrato.is_some();
        self.bend |= effects
            .bend
            .is_some_and(|b| notation::bend_shape(&b).is_some());
    }

    /// Stacks the lanes upwards from `edge`; returns them and the new top edge.
    pub(super) fn stack(&self, mut edge: f32) -> (Lanes, f32) {
        let mut lanes = Lanes::default();
        if self.bend {
            lanes.bend = Some(edge - BEND_LANE + 1.2);
            edge -= BEND_LANE;
        }
        if self.whammy {
            lanes.whammy = Some(edge - WHAMMY_LANE + WHAMMY_REST);
            edge -= WHAMMY_LANE;
        }
        if self.vibrato {
            lanes.vibrato = Some(edge - VIBRATO_LANE / 2.0);
            edge -= VIBRATO_LANE;
        }
        if self.bar_vibrato {
            lanes.bar_vibrato = Some(edge - VIBRATO_LANE / 2.0);
            edge -= VIBRATO_LANE;
        }
        let mut text = |used: bool| {
            used.then(|| {
                edge -= TEXT_LANE;
                edge + TEXT_BASELINE
            })
        };
        lanes.harmonic = text(self.harmonic);
        lanes.palm_mute = text(self.palm_mute);
        lanes.let_ring = text(self.let_ring);
        lanes.rasgueado = text(self.rasgueado);
        lanes.marks = text(self.marks);
        (lanes, edge)
    }

    pub(super) fn height(&self) -> f32 {
        -self.stack(0.0).1
    }
}
