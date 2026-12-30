// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From a score to MusicXML 4.0 (partwise).
//!
//! A track is a part. A guitar that shows standard notation and tab has two staves with the
//! same notes, as Guitar Pro and MuseScore write it; the import puts them together again. What
//! belongs to the song (tempo, sections, navigation marks, swing) is written in the first part.

use std::collections::{BTreeSet, HashMap};

use model::{
    BarClef, Clef, Dynamic, ExportIssue, FermataKind, Hairpin, Id, InstrumentKind, KeySignature,
    MasterBar, Notation, NotePitch, OctaveSign, Score, Simile, Staff, StrokeKind, Track,
    tuplet_groups,
};
use timing::{Rational, TimeSignature};

use crate::directions::{self, Place, Swing};
use crate::links::Links;
use crate::measures::{Changed, Measure, Piece, measures};
use crate::notes::{
    BeatContext, Bracket, StaffContext, Syllable, drum_id, step_name, write_beat, write_fermata,
};
use crate::octaves;
use crate::write::Xml;

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n\
    <!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \
    \"http://www.musicxml.org/dtds/partwise.dtd\">\n";

/// Which staves a track with tab gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Staves {
    /// Those it shows in Taktloft.
    #[default]
    Shown,
    /// Standard notation; its notes still name their strings and frets.
    Standard,
    Tab,
}

/// The most divisions of a quarter note; rarer rhythms are rounded to them.
const MAX_DIVISIONS: i64 = 1_000_000;

/// Writes the tracks at these indices (`None`: all) as a MusicXML document. `progress` hears how
/// far it is (0 to 1); when it answers `false`, writing stops and the answer is `None`.
pub fn export(
    score: Score,
    tracks: Option<&[usize]>,
    staves: Staves,
    progress: &mut dyn FnMut(f64) -> bool,
) -> Option<String> {
    let score = &only(score, tracks);
    let mut xml = Xml::new(HEAD);
    xml.start("score-partwise", &[("version", "4.0")]);
    write_header(&mut xml, score);
    xml.start("part-list", &[]);
    let mut melodic = 0;
    for (index, track) in score.tracks.iter().enumerate() {
        let channel = if track.instrument.kind == InstrumentKind::Drums {
            10
        } else {
            melodic += 1;
            // Channel 10 is the drums'.
            let channel = (melodic - 1) % 15 + 1;
            channel + usize::from(channel >= 10)
        };
        write_part_info(&mut xml, score, track, index + 1, channel);
    }
    xml.end();
    let count = score.tracks.len().max(1) as f64;
    for (index, track) in score.tracks.iter().enumerate() {
        if !progress(index as f64 / count) {
            return None;
        }
        Part::new(score, track, index, staves).write(&mut xml);
    }
    progress(1.0).then(|| xml.finish())
}

fn only(mut score: Score, tracks: Option<&[usize]>) -> Score {
    if let Some(wanted) = tracks {
        score.keep_tracks(wanted);
    }
    score
}

/// The fermata at a place in a bar.
fn fermata_at(bar: &MasterBar, at: Rational) -> Option<FermataKind> {
    let found = bar.fermatas.iter().find(|f| f.offset == at);
    found.map(|f| f.kind)
}

/// What of the song a MusicXML file can't hold as it is.
pub fn issues(score: &Score, tracks: Option<&[usize]>, staves: Staves) -> BTreeSet<ExportIssue> {
    let mut found = BTreeSet::new();
    let mut add = |issue, is: bool| {
        if is {
            found.insert(issue);
        }
    };
    let ramps = score.tempo_changes.iter().any(|c| c.ramp_to_next);
    add(ExportIssue::TempoRamps, ramps);
    let grooves = score.sections.iter().filter_map(|s| s.groove.as_ref());
    add(
        ExportIssue::Grooves,
        grooves.into_iter().any(|g| g.template.is_some()),
    );
    let chosen = score
        .tracks
        .iter()
        .enumerate()
        .filter(|(index, _)| tracks.is_none_or(|wanted| wanted.contains(index)));
    let chosen: Vec<&Track> = chosen.map(|(_, track)| track).collect();
    let moves = |lane: &model::AutomationLane| {
        let track = lane.target.track();
        !lane.points.is_empty() && track.is_none_or(|id| chosen.iter().any(|t| t.id == id))
    };
    add(ExportIssue::Automation, score.automation.iter().any(moves));
    // The places in each bar where the file has a note or a rest that a fermata can be over.
    let mut starts: Vec<BTreeSet<Rational>> =
        vec![[Rational::ZERO].into(); score.master_bars.len()];
    let written = chosen
        .iter()
        .flat_map(|t| t.staves.iter().map(move |s| (t, s)));
    for (track, staff) in written {
        let shown = shown(track, staff, staves);
        // A staff of tab alone says the pitches by its frets.
        let only_tab = !shown.standard && !shown.slash;
        let (written, changed) = measures(score, staff);
        for (starts, measure) in starts.iter_mut().zip(&written) {
            let pieces = measure.voices.iter().flatten();
            starts.extend(pieces.filter(|p| p.first).map(|p| p.at));
        }
        add(ExportIssue::MeterRegions, changed.regions);
        add(ExportIssue::OverfullBars, changed.overfull);
        for beat in score
            .staff_timeline(staff)
            .iter()
            .flat_map(|bar| bar.bar.beats())
        {
            add(ExportIssue::RingBreaks, beat.marks.ring_break);
            add(
                ExportIssue::OctaveSigns,
                only_tab && beat.marks.octave.is_some(),
            );
            let strum = beat.stroke.is_some_and(|s| match s.kind {
                StrokeKind::Brush { length, early } => !length.is_zero() || early > 0,
                _ => false,
            });
            add(ExportIssue::StrumLengths, strum);
            for note in &beat.notes {
                let effects = &note.effects;
                let harmonic = effects.harmonic.as_ref();
                add(
                    ExportIssue::Harmonics,
                    harmonic.is_some_and(|h| h.kind != "Natural"),
                );
                let from = match note.pitch {
                    NotePitch::Fretted { fret, .. } => fret,
                    NotePitch::Pitched { midi } => midi,
                    NotePitch::Drum { .. } => continue,
                };
                add(
                    ExportIssue::Trills,
                    effects.trill.is_some_and(|to| to.abs_diff(from) > 2),
                );
            }
        }
    }
    for ((index, bar), starts) in score.master_bars.iter().enumerate().zip(&starts) {
        let length = score.bar_length(index);
        let mut fermatas = bar.fermatas.iter().filter(|f| f.offset < length);
        let lost = fermatas.any(|f| !starts.contains(&f.offset));
        add(ExportIssue::Fermatas, lost);
    }
    found
}

// ---- The head of the file -------------------------------------------------------------------

/// The fields of the song MusicXML has no element for.
pub(crate) const FIELDS: [&str; 4] = ["subtitle", "album", "instructions", "notices"];

fn write_header(xml: &mut Xml, score: &Score) {
    let song = &score.meta;
    if !song.title.trim().is_empty() {
        xml.inside("work", &[], |xml| xml.text("work-title", song.title.trim()));
    }
    xml.start("identification", &[]);
    for (kind, name) in [
        ("artist", &song.artist),
        ("composer", &song.music),
        ("lyricist", &song.words),
        ("transcriber", &song.tabber),
    ] {
        if !name.trim().is_empty() {
            xml.text_with("creator", &[("type", kind)], name.trim());
        }
    }
    if !song.copyright.trim().is_empty() {
        xml.text("rights", song.copyright.trim());
    }
    xml.inside("encoding", &[], |xml| xml.text("software", "Taktloft"));
    let values = [
        &song.subtitle,
        &song.album,
        &song.instructions,
        &song.notices,
    ];
    let fields = || {
        FIELDS
            .iter()
            .zip(values)
            .filter(|(_, v)| !v.trim().is_empty())
    };
    if fields().next().is_some() {
        xml.inside("miscellaneous", &[], |xml| {
            for (name, value) in fields() {
                xml.text_with("miscellaneous-field", &[("name", name)], value.trim());
            }
        });
    }
    xml.end();
}

/// The drum pieces a track uses, by their index.
fn used_pieces(score: &Score, track: &Track) -> BTreeSet<u16> {
    let bars = track.staves.iter().flat_map(|s| score.staff_timeline(s));
    let notes = bars.flat_map(|b| b.bar.beats()).flat_map(|b| &b.notes);
    let pieces = notes.filter_map(|note| match note.pitch {
        NotePitch::Drum { piece } => Some(piece),
        _ => None,
    });
    pieces.collect()
}

fn write_part_info(xml: &mut Xml, score: &Score, track: &Track, number: usize, channel: usize) {
    xml.start("score-part", &[("id", &format!("P{number}"))]);
    xml.text("part-name", track.name.trim());
    if !track.short_name.trim().is_empty() {
        xml.text("part-abbreviation", track.short_name.trim());
    }
    let instrument = &track.instrument;
    let mix = score.mixer.channel(Some(track.id));
    let sound = &instrument.gp_sound;
    let volume = match mix {
        Some(mix) if mix.volume_db <= model::VOLUME_MIN_DB => 0.0,
        Some(mix) => 80.0 * 10f32.powf(mix.volume_db / 40.0),
        None => sound.mixer_volume.unwrap_or(0.8) * 100.0,
    };
    let volume = format!("{:.1}", volume.clamp(0.0, 100.0));
    let pan = mix.map_or(sound.mixer_pan.unwrap_or(0.0), |m| m.pan);
    let pan = format!("{:.0}", pan.clamp(-1.0, 1.0) * 90.0);
    let write_sound = |xml: &mut Xml, id: &str, unpitched: Option<u8>| {
        // A drum kit is a program too.
        let (bank, program) = match unpitched {
            Some(_) => (0, instrument.midi_bank),
            None => (instrument.midi_bank, instrument.midi_program),
        };
        xml.inside("midi-instrument", &[("id", id)], |xml| {
            xml.text("midi-channel", channel);
            if bank > 0 {
                xml.text("midi-bank", u32::from(bank) + 1);
            }
            xml.text("midi-program", program.min(127) + 1);
            if let Some(note) = unpitched {
                xml.text("midi-unpitched", note.min(127) + 1);
            }
            xml.text("volume", &volume);
            xml.text("pan", &pan);
        });
    };
    if instrument.kind == InstrumentKind::Drums {
        let used = used_pieces(score, track);
        let pieces: Vec<(String, &model::DrumPiece)> = used
            .into_iter()
            .filter_map(|p| {
                let id = drum_id(number, p.into());
                Some((id, instrument.drum_pieces.get(usize::from(p))?))
            })
            .collect();
        for (id, piece) in &pieces {
            xml.inside("score-instrument", &[("id", id)], |xml| {
                xml.text("instrument-name", &piece.name);
            });
        }
        for (id, piece) in &pieces {
            write_sound(xml, id, Some(piece.midi_note));
        }
    } else {
        let id = drum_id(number, 0);
        xml.inside("score-instrument", &[("id", &id)], |xml| {
            xml.text("instrument-name", track.name.trim());
        });
        write_sound(xml, &id, None);
    }
    xml.end();
}

// ---- A part ---------------------------------------------------------------------------------

/// A staff of the file.
struct Written<'a> {
    staff: &'a Staff,
    /// Which of the track's staves it is.
    source: usize,
    tab: bool,
    /// It shows slashes instead of its notes.
    slash: bool,
    /// Another one with the same notes: marks are only on the standard notation, or else on the
    /// tab.
    copy: bool,
}

/// What goes on from bar to bar in a voice.
#[derive(Clone, Default)]
struct VoiceState {
    dynamic: Option<Dynamic>,
    hairpin: Option<Hairpin>,
    octave: Option<OctaveSign>,
    /// A legato slur goes on from the last beat.
    slur: bool,
    palm_mute: bool,
    /// Per lyric line, whether the last syllable has a hyphen.
    inside_word: HashMap<usize, bool>,
}

struct Part<'a> {
    score: &'a Score,
    track: &'a Track,
    index: usize,
    /// Per staff of the track.
    measures: Vec<Vec<Measure<'a>>>,
    links: Vec<Links>,
    written: Vec<Written<'a>>,
    divisions: i64,
}

fn lcm(a: i64, b: i64) -> i64 {
    let (mut x, mut y) = (a, b);
    while y != 0 {
        (x, y) = (y, x % y);
    }
    a / x.max(1) * b
}

/// Divisions that hold every one of these times exactly, if there are any.
fn divisions(times: impl Iterator<Item = Rational>) -> i64 {
    let mut found = 1;
    for time in times {
        let next = lcm(found, (time * Rational::integer(4)).den());
        if next > MAX_DIVISIONS {
            // Close enough for what doesn't fit.
            return found * (MAX_DIVISIONS / found);
        }
        found = next;
    }
    found
}

/// What the file shows of a staff.
fn shown(track: &Track, staff: &Staff, staves: Staves) -> Notation {
    let fretted = track.instrument.kind == InstrumentKind::Fretted && !staff.tuning.is_empty();
    match staves {
        Staves::Shown => track.notation.shown(fretted),
        Staves::Tab if fretted => Notation::TAB_ONLY,
        Staves::Standard | Staves::Tab => Notation::STANDARD_ONLY,
    }
}

impl<'a> Part<'a> {
    fn new(score: &'a Score, track: &'a Track, index: usize, staves: Staves) -> Part<'a> {
        let mut written = Vec::new();
        for (source, staff) in track.staves.iter().enumerate() {
            let shown = shown(track, staff, staves);
            let (standard, tab) = (shown.standard, shown.tab);
            // One staff of slashes above a grand staff, as in the layout.
            if shown.slash && (source == 0 || !standard) {
                written.push(Written {
                    staff,
                    source,
                    tab: false,
                    slash: true,
                    copy: standard || tab,
                });
            }
            for (is, tab) in [(standard, false), (tab, true)] {
                if is {
                    written.push(Written {
                        staff,
                        source,
                        tab,
                        slash: false,
                        copy: tab && standard,
                    });
                }
            }
        }
        let measures: Vec<Vec<Measure>> = track
            .staves
            .iter()
            .map(|staff| -> (Vec<Measure>, Changed) { measures(score, staff) })
            .map(|(measures, _)| measures)
            .collect();
        let pieces = measures
            .iter()
            .flatten()
            .flat_map(|m| m.voices.iter().flatten());
        let times = pieces.flat_map(|p| [p.at, p.length]);
        let tempo = score.tempo_changes.iter().map(|c| c.offset);
        let bars = score.bar_lengths().into_iter();
        Part {
            divisions: divisions(bars.chain(tempo).chain(times)),
            links: track.staves.iter().map(|s| Links::of(score, s)).collect(),
            measures,
            written,
            score,
            track,
            index,
        }
    }

    fn units(&self, time: Rational) -> i64 {
        let parts = i128::from(time.num()) * i128::from(self.divisions) * 4;
        let den = i128::from(time.den());
        ((parts * 2 + den) / (den * 2)) as i64
    }

    /// The number of a staff, where the file needs one.
    fn staff_number(&self, index: usize) -> Option<usize> {
        (self.written.len() > 1).then_some(index + 1)
    }

    fn write(&self, xml: &mut Xml) {
        let mut state: HashMap<(usize, usize), VoiceState> = HashMap::new();
        let mut last = Last::default();
        let mut pedal_down = false;
        let count = self.score.master_bars.len();
        xml.start("part", &[("id", &format!("P{}", self.index + 1))]);
        for index in 0..count {
            let Some(bar) = self.score.master_bars.get(index) else {
                break;
            };
            let number = self.score.bar_number(index).to_string();
            let mut attributes = vec![("number", number.as_str())];
            if self.score.is_pickup(index) {
                attributes.push(("implicit", "yes"));
            }
            xml.start("measure", &attributes);
            self.write_left(xml, index);
            self.write_attributes(xml, index, &mut last);
            if self.index == 0 {
                self.write_song(xml, index, &mut last);
            }
            let end = self.units(self.score.bar_length(index));
            let mut cursor = 0;
            for (staff, written) in self.written.iter().enumerate() {
                let measure = self.measures.get(written.source).and_then(|m| m.get(index));
                let empty = Measure::default();
                let voices = &measure.unwrap_or(&empty).voices;
                let sounds = voices.iter().any(|v| !v.is_empty());
                for (slot, pieces) in voices.iter().enumerate() {
                    if pieces.is_empty() && (sounds || slot > 0) {
                        continue;
                    }
                    if cursor > 0 {
                        xml.inside("backup", &[], |xml| xml.text("duration", cursor));
                    }
                    let state = state.entry((staff, slot)).or_default();
                    cursor = 0;
                    if pieces.is_empty() {
                        self.write_bar_rest(xml, staff, end, fermata_at(bar, Rational::ZERO));
                        cursor = end;
                        continue;
                    }
                    self.write_voice(xml, (staff, slot), pieces, bar, state, &mut cursor);
                    let next = self.measures.get(written.source);
                    let next = next.and_then(|m| m.get(index + 1)?.voices.get(slot));
                    let ends = next.is_none_or(Vec::is_empty);
                    if ends && state.octave.take().is_some() {
                        octaves::write(xml, None, slot + 1, self.place(staff, slot));
                    }
                    if ends && state.hairpin.take().is_some() && !written.copy {
                        directions::wedge(xml, None, slot + 1, self.place(staff, slot));
                    }
                    if cursor < end {
                        self.write_forward(xml, (staff, slot), end - cursor);
                        cursor = end;
                    }
                }
            }
            let lowest = self.staff_number(self.written.len().saturating_sub(1));
            crate::pedal::write(
                xml,
                (self.score, self.track, index),
                lowest,
                &mut pedal_down,
                (cursor, end),
                |time| self.units(time),
            );
            if self.index == 0 {
                directions::jumps(xml, bar);
            }
            self.write_right(xml, index);
            xml.end();
        }
        xml.end();
    }

    // ---- Bar lines --------------------------------------------------------------------------

    /// The endings that begin with a bar, as MusicXML numbers them.
    fn ending(&self, index: usize) -> Option<String> {
        let set = self.score.master_bars.get(index)?.alternate_endings;
        let numbers: Vec<String> = (0..32)
            .filter(|bit| set >> bit & 1 == 1)
            .map(|bit| (bit + 1).to_string())
            .collect();
        (!numbers.is_empty()).then(|| numbers.join(","))
    }

    /// The numbers of the ending that stops with a bar: it goes on until its repeat, or to the
    /// next ending; the last one, without a repeat, is one bar long.
    fn ending_stops(&self, index: usize) -> Option<(String, bool)> {
        let bars = &self.score.master_bars;
        let start = (0..=index).rev().find(|&i| self.ending(i).is_some())?;
        let repeat = |i: usize| bars.get(i).is_some_and(|b| b.repeat_end.is_some());
        let begins =
            |i: usize| bars.get(i).is_none_or(|b| b.repeat_start) || self.ending(i).is_some();
        let end = (start..bars.len()).find(|&i| repeat(i) || begins(i + 1));
        let end = end.filter(|&i| repeat(i)).unwrap_or(start);
        (end == index).then(|| self.ending(start).map(|numbers| (numbers, repeat(end))))?
    }

    fn write_left(&self, xml: &mut Xml, index: usize) {
        let repeats = self
            .score
            .master_bars
            .get(index)
            .is_some_and(|b| b.repeat_start);
        let ending = self.ending(index);
        if !repeats && ending.is_none() {
            return;
        }
        xml.start("barline", &[("location", "left")]);
        if repeats {
            xml.text("bar-style", "heavy-light");
        }
        if let Some(numbers) = ending {
            xml.empty("ending", &[("number", &numbers), ("type", "start")]);
        }
        if repeats {
            xml.empty("repeat", &[("direction", "forward")]);
        }
        xml.end();
    }

    fn write_right(&self, xml: &mut Xml, index: usize) {
        let bars = &self.score.master_bars;
        let Some(bar) = bars.get(index) else {
            return;
        };
        let last = index + 1 == bars.len();
        let ending = self.ending_stops(index);
        let style = match bar.repeat_end {
            Some(_) => Some("light-heavy"),
            None if bar.double_bar => Some("light-light"),
            None if last => Some("light-heavy"),
            None => None,
        };
        if style.is_none() && ending.is_none() {
            return;
        }
        xml.start("barline", &[("location", "right")]);
        if let Some(style) = style {
            xml.text("bar-style", style);
        }
        if let Some((numbers, closed)) = ending {
            let kind = if closed { "stop" } else { "discontinue" };
            xml.empty("ending", &[("number", &numbers), ("type", kind)]);
        }
        if let Some(times) = bar.repeat_end {
            let times = times.max(2).to_string();
            xml.empty("repeat", &[("direction", "backward"), ("times", &times)]);
        }
        xml.end();
    }

    // ---- The start of a bar -----------------------------------------------------------------

    fn write_attributes(&self, xml: &mut Xml, index: usize, last: &mut Last) {
        let Some(bar) = self.score.master_bars.get(index) else {
            return;
        };
        let first = index == 0;
        let drums = self.track.instrument.kind == InstrumentKind::Drums;
        let key = Some(bar.key_signature);
        let time = Some((bar.time_signature, bar.free_time));
        let clefs: Vec<BarClef> = self
            .written
            .iter()
            .map(|w| {
                let measure = self.measures.get(w.source).and_then(|m| m.get(index));
                measure.map_or(BarClef::default(), |m| m.clef)
            })
            .collect();
        let new_key = last.key != key;
        let new_time = last.time != time;
        let new_clefs = last.clefs != clefs;
        // For how many bars the simile sign of each staff is.
        let sign = |w: &Written| self.measures.get(w.source)?.get(index)?.simile;
        let similes = self.written.iter().map(|w| sign(w).map(Simile::back));
        let similes: Vec<Option<usize>> = similes.collect();
        last.similes.resize(similes.len(), None);
        let new_similes = last.similes != similes;
        if !first && !new_key && !new_time && !new_clefs && !new_similes {
            return;
        }
        xml.start("attributes", &[]);
        if first {
            xml.text("divisions", self.divisions);
        }
        if new_key {
            xml.inside("key", &[], |xml| {
                xml.text("fifths", bar.key_signature.accidentals);
                xml.text(
                    "mode",
                    if bar.key_signature.minor {
                        "minor"
                    } else {
                        "major"
                    },
                );
            });
        }
        if new_time {
            xml.inside("time", &[], |xml| {
                if bar.free_time {
                    xml.text("senza-misura", "");
                } else {
                    xml.text("beats", bar.time_signature.numerator);
                    xml.text("beat-type", bar.time_signature.denominator);
                }
            });
        }
        if first && self.written.len() > 1 {
            xml.text("staves", self.written.len());
        }
        let octave_up = self.track.instrument.written_octave_up();
        for (staff, (written, clef)) in self.written.iter().zip(&clefs).enumerate() {
            let same = last.clefs.get(staff) == Some(clef);
            if same || (written.tab && !first) {
                continue;
            }
            let number = (staff + 1).to_string();
            let attributes = [("number", number.as_str())];
            let attributes = if self.written.len() > 1 {
                &attributes[..]
            } else {
                &[]
            };
            xml.inside("clef", attributes, |xml| {
                let (sign, line) = match clef.clef {
                    _ if written.tab => ("TAB", 5),
                    _ if drums => ("percussion", 0),
                    Clef::Treble => ("G", 2),
                    Clef::Bass => ("F", 4),
                    Clef::Alto => ("C", 3),
                    Clef::Tenor => ("C", 4),
                    Clef::Neutral => ("percussion", 0),
                };
                xml.text("sign", sign);
                if line > 0 {
                    xml.text("line", line);
                }
                let octaves = clef.octaves(octave_up);
                if octaves != 0 && !written.tab && sign != "percussion" {
                    xml.text("clef-octave-change", octaves);
                }
            });
        }
        if first {
            self.write_strings(xml);
        }
        for (staff, written) in self.written.iter().enumerate() {
            if first && written.slash {
                let number = (staff + 1).to_string();
                let several = self.written.len() > 1;
                let attributes = several.then_some(("number", number.as_str()));
                let attributes: Vec<_> = attributes.into_iter().collect();
                xml.inside("measure-style", &attributes, |xml| {
                    xml.empty("slash", &[("type", "start"), ("use-stems", "yes")]);
                });
            }
        }
        for (staff, (&before, &now)) in last.similes.iter().zip(&similes).enumerate() {
            crate::similes::write(xml, self.staff_number(staff).map(|_| staff), before, now);
        }
        xml.end();
        (last.key, last.time, last.clefs) = (key, time, clefs);
        last.similes = similes;
    }

    /// The tuning and the capo of the staves that have strings.
    fn write_strings(&self, xml: &mut Xml) {
        if self.track.instrument.kind != InstrumentKind::Fretted {
            return;
        }
        for (staff, written) in self.written.iter().enumerate() {
            let tuning = &written.staff.tuning;
            if tuning.is_empty() {
                continue;
            }
            let number = (staff + 1).to_string();
            let attributes = [("number", number.as_str())];
            let attributes = if self.written.len() > 1 {
                &attributes[..]
            } else {
                &[]
            };
            xml.start("staff-details", attributes);
            if written.tab {
                xml.text("staff-lines", tuning.len());
            }
            for (line, &open) in tuning.iter().enumerate() {
                let spelled = model::spell(open, KeySignature::default());
                let (step, octave) = step_name(spelled.diatonic);
                xml.inside(
                    "staff-tuning",
                    &[("line", &(line + 1).to_string())],
                    |xml| {
                        xml.text("tuning-step", step);
                        if spelled.alter != 0 {
                            xml.text("tuning-alter", spelled.alter);
                        }
                        xml.text("tuning-octave", octave);
                    },
                );
            }
            if written.staff.capo_fret > 0 {
                xml.text("capo", written.staff.capo_fret);
            }
            xml.end();
        }
    }

    /// What the bar has that belongs to all parts.
    fn write_song(&self, xml: &mut Xml, index: usize, last: &mut Last) {
        let Some(bar) = self.score.master_bars.get(index) else {
            return;
        };
        for section in self.score.sections.iter().filter(|s| s.first_bar == index) {
            directions::section(xml, section);
        }
        directions::targets(xml, bar);
        for change in self.score.tempo_changes.iter().filter(|c| c.bar == index) {
            directions::tempo(xml, change, self.units(change.offset));
        }
        let section = self.score.section_at(index);
        let swing = directions::swing_of(bar, section.and_then(|s| s.groove.as_ref()));
        if swing != last.swing {
            directions::swing(xml, swing);
            last.swing = swing;
        }
    }

    // ---- Notes ------------------------------------------------------------------------------

    fn voice_number(staff: usize, slot: usize) -> usize {
        staff * 4 + slot + 1
    }

    /// Where a mark of a voice belongs. Marks of the only voice are for the staff.
    fn place(&self, staff: usize, slot: usize) -> Place {
        let source = self.written.get(staff).map_or(0, |w| w.source);
        let of_staff = self.measures.get(source);
        let several = of_staff.is_some_and(|measures| {
            let others = measures.iter().flat_map(|m| m.voices.iter().skip(1));
            others.into_iter().any(|v| !v.is_empty())
        });
        Place {
            voice: several.then_some(Self::voice_number(staff, slot)),
            staff: self.staff_number(staff),
        }
    }

    fn write_forward(&self, xml: &mut Xml, (staff, slot): (usize, usize), duration: i64) {
        xml.inside("forward", &[], |xml| {
            xml.text("duration", duration);
            xml.text("voice", Self::voice_number(staff, slot));
            if let Some(number) = self.staff_number(staff) {
                xml.text("staff", number);
            }
        });
    }

    fn write_bar_rest(
        &self,
        xml: &mut Xml,
        staff: usize,
        duration: i64,
        fermata: Option<FermataKind>,
    ) {
        xml.inside("note", &[], |xml| {
            xml.empty("rest", &[("measure", "yes")]);
            xml.text("duration", duration);
            xml.text("voice", Self::voice_number(staff, 0));
            if let Some(number) = self.staff_number(staff) {
                xml.text("staff", number);
            }
            if fermata.is_some() {
                xml.inside("notations", &[], |xml| write_fermata(xml, fermata));
            }
        });
    }

    fn write_voice(
        &self,
        xml: &mut Xml,
        (staff, slot): (usize, usize),
        pieces: &[Piece],
        bar: &MasterBar,
        state: &mut VoiceState,
        cursor: &mut i64,
    ) {
        let (Some(written), Some(links)) = (
            self.written.get(staff),
            self.written
                .get(staff)
                .and_then(|w| self.links.get(w.source)),
        ) else {
            return;
        };
        let units = |time: Rational| self.units(time);
        let context = StaffContext {
            tuning: &written.staff.tuning,
            capo: written.staff.capo_fret,
            drums: &self.track.instrument.drum_pieces,
            links,
            fingers: self.track.instrument.has_pedal(),
            // With the tab below, the numbers would be there twice.
            strings: written.tab
                || !(written.slash && written.copy || self.written.iter().any(|w| w.tab && w.copy)),
            staff: self.staff_number(staff),
            part: self.index + 1,
            units: &units,
        };
        let place = self.place(staff, slot);
        let brackets = brackets(pieces);
        // A grace note without a note is nothing.
        let real = |piece: &Piece| piece.beat.grace.is_none() || !piece.beat.is_rest();
        for (piece, brackets) in pieces.iter().zip(brackets).filter(|(p, _)| real(p)) {
            let at = units(piece.at);
            if at > *cursor {
                self.write_forward(xml, (staff, slot), at - *cursor);
                *cursor = at;
            }
            if piece.first && !written.copy {
                self.write_marks(xml, piece, written, (slot, place), state);
            }
            let syllables = if piece.first && !written.copy {
                syllables(piece, state)
            } else {
                Vec::new()
            };
            let slurred = state.slur;
            if piece.first && piece.beat.grace.is_none() {
                state.slur = piece.beat.marks.legato;
            }
            let beat = BeatContext {
                slur: (slurred, state.slur, slot),
                voice: Self::voice_number(staff, slot),
                key: bar.key_signature,
                brackets: &brackets,
                fermata: (piece.first && piece.beat.grace.is_none())
                    .then(|| fermata_at(bar, piece.at))
                    .flatten(),
                syllables: &syllables,
            };
            write_beat(xml, piece, &context, &beat);
            *cursor += units(piece.length);
        }
    }

    /// What stands above and below a beat.
    fn write_marks(
        &self,
        xml: &mut Xml,
        piece: &Piece,
        written: &Written,
        (slot, place): (usize, Place),
        state: &mut VoiceState,
    ) {
        let beat = piece.beat;
        let chord = beat.chord.and_then(|id: Id| {
            let mut chords = written.staff.chords.iter();
            chords.find(|c| c.id == id)
        });
        if let Some(chord) = chord {
            crate::harmony::write(xml, chord, place.staff);
        }
        if !beat.text.trim().is_empty() {
            directions::words(xml, beat.text.trim(), place);
        }
        // The strings of a tab need no sign.
        if beat.marks.octave != state.octave && !written.tab {
            if state.octave.is_some() {
                octaves::write(xml, None, slot + 1, place);
            }
            if beat.marks.octave.is_some() {
                octaves::write(xml, beat.marks.octave, slot + 1, place);
            }
            state.octave = beat.marks.octave;
        }
        if beat.marks.hairpin != state.hairpin && beat.grace.is_none() {
            if state.hairpin.is_some() {
                directions::wedge(xml, None, slot + 1, place);
            }
            if beat.marks.hairpin.is_some() {
                directions::wedge(xml, beat.marks.hairpin, slot + 1, place);
            }
            state.hairpin = beat.marks.hairpin;
        }
        if beat.notes.is_empty() {
            return;
        }
        if state.dynamic.replace(beat.dynamic) != Some(beat.dynamic) {
            directions::dynamics(xml, beat.dynamic, place);
        }
        let muted = beat.notes.iter().any(|n| n.effects.palm_mute);
        if muted && !state.palm_mute {
            directions::words(xml, crate::PALM_MUTE, place);
        }
        state.palm_mute = muted;
    }
}

/// What the attributes said last.
#[derive(Default)]
struct Last {
    key: Option<KeySignature>,
    time: Option<(TimeSignature, bool)>,
    clefs: Vec<BarClef>,
    similes: Vec<Option<usize>>,
    swing: Swing,
}

fn syllables(piece: &Piece, state: &mut VoiceState) -> Vec<Syllable> {
    let mut found = Vec::new();
    for (line, text) in piece.beat.lyrics.iter().enumerate() {
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let text = if text == "_" {
            None
        } else {
            let before = state.inside_word.get(&line).copied().unwrap_or(false);
            let word = text.trim_end_matches('-').trim_end();
            let after = text.ends_with('-') && !word.is_empty();
            state.inside_word.insert(line, after);
            let syllabic = match (before, after) {
                (false, false) => "single",
                (false, true) => "begin",
                (true, true) => "middle",
                (true, false) => "end",
            };
            let text = if after { word } else { text };
            Some((text.to_string(), syllabic))
        };
        found.push(Syllable { line, text });
    }
    found
}

/// The brackets that begin and end at each piece of a voice.
fn brackets(pieces: &[Piece]) -> Vec<Vec<Bracket>> {
    let mut found = vec![Vec::new(); pieces.len()];
    let real: Vec<usize> = (0..pieces.len())
        .filter(|&i| pieces.get(i).is_some_and(|p| p.beat.grace.is_none()))
        .collect();
    let written = |&index: &usize| {
        let value = pieces.get(index).and_then(|p| p.value);
        let plain = value.map(|v| model::Duration { tuplet: None, ..v });
        let length = plain.map_or(Rational::ZERO, model::Duration::length);
        (value.and_then(|v| v.tuplet), length)
    };
    let beats: Vec<_> = real.iter().map(written).collect();
    // A bracket begins after the one around it, and ends before it.
    let (inside, outside): (Vec<_>, Vec<_>) =
        tuplet_groups(&beats).into_iter().partition(|g| g.inside);
    let all = || outside.iter().chain(&inside);
    let ends = inside.iter().chain(&outside).map(|g| (g, false));
    for (group, start) in all().map(|g| (g, true)).chain(ends) {
        let at = if start {
            group.beats.start
        } else {
            group.beats.end - 1
        };
        if let Some(brackets) = real.get(at).and_then(|&i| found.get_mut(i)) {
            brackets.push(Bracket {
                ratio: group.ratio,
                number: if group.inside { 2 } else { 1 },
                start,
            });
        }
    }
    found
}
