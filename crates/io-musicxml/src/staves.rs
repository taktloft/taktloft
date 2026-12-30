// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From the notes of a part to the bars of its staves: voices that fill their bars, note
//! values, strings and frets, and the marks on their beats.

use std::collections::{BTreeSet, HashMap};

use fingering::{MAX_FRET, midi_of};
use model::{
    Bar, BarClef, Beat, BeatMarks, Chord, Clef, Duration, Dynamic, Hairpin, IdGen, ImportIssue,
    ImportReport, InstrumentKind, MAX_LYRIC_LINES, Note, NotePitch, NoteValue, OctaveSign, Staff,
    Tuplet, Voice,
};
use timing::Rational;

use crate::directions::DYNAMICS;
use crate::drums::Kit;
use crate::notes::percent;
use crate::octaves;
use crate::part::{Event, Heard, Mark, MarkKind, PartData, Sound, accent};
use crate::song::Bars;
use crate::strings;

/// A staff of the track: a staff of the file and, if it has one, its tab.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lane {
    pub staff: usize,
    pub tab: Option<usize>,
    /// It isn't a tab staff itself.
    pub standard: bool,
    /// All of it is slashes: the track shows a slash staff instead of its notes.
    pub slashes: bool,
}

pub(crate) struct StaffPlan {
    pub kind: InstrumentKind,
    /// The tuning the instrument usually has.
    pub usual: Vec<u8>,
    pub bass: bool,
    /// [`model::Instrument::written_octave_up`].
    pub octave_up: bool,
    /// Taktloft wrote the file: its marks belong to the voices they name.
    pub ours: bool,
}

/// Voices of a staff.
pub(crate) const SLOTS: usize = 4;

/// The onsets and pitches of a staff in a measure.
fn onsets(data: &PartData, measure: usize, staff: usize) -> BTreeSet<(Rational, bool, i32)> {
    let voices = data.measures.get(measure).map(|m| &m.voices);
    let of_staff = voices
        .into_iter()
        .flatten()
        .filter(|((s, _), _)| *s == staff);
    let notes = of_staff.flat_map(|(_, events)| events).flat_map(|event| {
        event.notes.iter().filter_map(|note| match note.sound {
            Sound::Pitch(midi) => Some((event.at, event.grace.is_some(), midi)),
            Sound::Drum { .. } => None,
        })
    });
    notes.collect()
}

/// Whether a staff is slashes from the first measure to the last.
pub(crate) fn all_slashes(data: &PartData, staff: usize) -> bool {
    data.measures.iter().all(|m| m.slashes.contains(&staff))
}

/// Whether a tab staff (or one of slashes) has the same notes as another staff, but for a few.
pub(crate) fn same_notes(data: &PartData, staff: usize, tab: usize) -> bool {
    let (mut same, mut other) = (0, 0);
    for measure in 0..data.measures.len() {
        let (a, b) = (onsets(data, measure, staff), onsets(data, measure, tab));
        same += a.intersection(&b).count();
        other += a.symmetric_difference(&b).count();
    }
    other * 20 <= same
}

/// Takes over what only the tab says: strings and frets, and marks. `tab` are its events in this
/// measure, those most likely to be of this voice first.
fn join_tab(events: &mut [Event], tab: &[&Event]) {
    let pitches = |event: &Event| -> Vec<i32> {
        let notes = event.notes.iter().filter_map(|n| match n.sound {
            Sound::Pitch(midi) => Some(midi),
            Sound::Drum { .. } => None,
        });
        let mut notes: Vec<i32> = notes.collect();
        notes.sort_unstable();
        notes
    };
    let mut used = vec![false; tab.len()];
    for event in events.iter_mut().filter(|e| !e.notes.is_empty()) {
        let there =
            |other: &Event| other.at == event.at && other.grace.is_some() == event.grace.is_some();
        // The same chord, or else any of its notes at that time.
        let own = pitches(event);
        let mut free = tab.iter().zip(&mut used);
        let same = free.find(|(t, used)| !**used && there(t) && pitches(t) == own);
        let mut found: Vec<&Heard> = match same {
            Some((tab, used)) => {
                *used = true;
                tab.notes.iter().collect()
            }
            None => {
                let all = tab.iter().filter(|t| there(t));
                all.flat_map(|t| &t.notes).collect()
            }
        };
        for note in &mut event.notes {
            let Some(place) = found.iter().position(|t| t.sound == note.sound) else {
                continue;
            };
            let tab = found.remove(place);
            let (own, other) = (&mut note.marks, &tab.marks);
            own.place = other.place.or(own.place);
            own.stroke = own.stroke.or(other.stroke);
            own.tremolo = own.tremolo.max(other.tremolo);
            own.fade = own.fade.or(other.fade);
            own.slap = own.slap.or(other.slap);
            own.whammy = own.whammy.or(other.whammy);
            own.trill = own.trill.or(other.trill);
            own.bar_vibrato = own.bar_vibrato.max(other.bar_vibrato);
            own.rasgueado = own.rasgueado.or(other.rasgueado);
            let (own, other) = (&mut own.effects, &other.effects);
            own.finger = own.finger.or(other.finger);
            own.palm_mute |= other.palm_mute;
            own.let_ring |= other.let_ring;
            own.dead |= other.dead;
            own.ghost |= other.ghost;
            own.vibrato = own.vibrato.max(other.vibrato);
            own.accent_flags |= other.accent_flags;
            own.hammer_pull |= other.hammer_pull;
            own.tapped |= other.tapped;
            own.slide_flags |= other.slide_flags;
            own.bend = own.bend.or(other.bend);
            own.harmonic = own.harmonic.take().or_else(|| other.harmonic.clone());
        }
    }
}

/// The order of voices: by their number, if their names are numbers.
fn by_number(name: &str) -> (u32, String) {
    (name.parse().unwrap_or(u32::MAX), name.to_string())
}

/// Which of a staff's voices the names of its voices are.
fn slots(data: &PartData, staff: usize, ours: bool) -> HashMap<String, usize> {
    let mut names: Vec<&String> = Vec::new();
    let all = data.measures.iter().flat_map(|m| m.voices.iter());
    for ((s, name), events) in all {
        let sounds = events.iter().any(|e| !e.notes.is_empty());
        if *s == staff && (sounds || ours) && !names.contains(&name) && names.len() < 64 {
            names.push(name);
        }
    }
    // Voices 1 to 4 of the first staff, 5 to 8 of the second and so on, as many programs
    // number them; otherwise by their order.
    let direct = |name: &str| -> Option<usize> {
        let number = name.parse::<usize>().ok()?.checked_sub(staff * SLOTS + 1)?;
        (number < SLOTS).then_some(number)
    };
    if names.iter().all(|n| direct(n).is_some()) {
        let found = names
            .iter()
            .filter_map(|n| Some((n.to_string(), direct(n)?)));
        let mut found: HashMap<String, usize> = found.collect();
        // One voice is the first.
        if let Some(slot) = found
            .values_mut()
            .next()
            .filter(|_| names.len() == 1 && !ours)
        {
            *slot = 0;
        }
        return found;
    }
    names.sort_by_key(|n| by_number(n));
    names
        .iter()
        .enumerate()
        .map(|(slot, name)| (name.to_string(), slot))
        .collect()
}

pub(crate) fn build(
    data: &PartData,
    lanes: &[Lane],
    plan: &StaffPlan,
    bars: &Bars,
    kit: &mut Kit,
    ids: &mut IdGen,
    report: &mut ImportReport,
) -> Vec<Staff> {
    // Dynamics below one staff of a piano are for both hands.
    let mut found = Vec::with_capacity(lanes.len());
    let has_dynamics = |staff: usize| {
        let mut marks = data.measures.iter().flat_map(|m| &m.marks);
        marks.any(|m| m.staff == staff && matches!(m.kind, MarkKind::Dynamic(_)))
    };
    let speaker = lanes.iter().map(|l| l.staff).find(|&s| has_dynamics(s));
    for lane in lanes {
        let dynamics = if has_dynamics(lane.staff) || lane.tab.is_some_and(has_dynamics) {
            None
        } else {
            speaker
        };
        found.push(Builder::new(data, *lane, plan, kit, ids, report).staff(bars, dynamics));
    }
    found
}

/// A beat on its way into a voice, with the time it has in the file.
struct Placed {
    at: Rational,
    /// [`Event::order`].
    order: usize,
    beat: Beat,
}

struct Builder<'a> {
    data: &'a PartData,
    lane: Lane,
    plan: &'a StaffPlan,
    kit: &'a mut Kit,
    ids: &'a mut IdGen,
    report: &'a mut ImportReport,
    tuning: Vec<u8>,
    capo: u8,
    chords: Vec<Chord>,
    lines: Vec<String>,
    slots: HashMap<String, usize>,
    // What goes on from bar to bar, per voice:
    running: [Running; SLOTS],
}

impl<'a> Builder<'a> {
    fn new(
        data: &'a PartData,
        lane: Lane,
        plan: &'a StaffPlan,
        kit: &'a mut Kit,
        ids: &'a mut IdGen,
        report: &'a mut ImportReport,
    ) -> Builder<'a> {
        let (tuning, capo) = if plan.kind == InstrumentKind::Fretted {
            strings::tuning(data, lane, plan)
        } else {
            (Vec::new(), 0)
        };
        Builder {
            data,
            lane,
            plan,
            kit,
            ids,
            report,
            tuning,
            capo,
            chords: Vec::new(),
            lines: Vec::new(),
            slots: slots(data, lane.staff, plan.ours),
            running: Default::default(),
        }
    }

    fn staff(mut self, bars: &Bars, dynamics: Option<usize>) -> Staff {
        let mut found = Vec::with_capacity(self.data.measures.len());
        let places = self.data.measures.iter().zip(&bars.lengths);
        for (measure, &length) in places {
            let clef: BarClef = match self.plan.kind {
                InstrumentKind::Drums => Clef::Neutral.into(),
                // A tab staff doesn't say what the notes would have.
                _ if !self.lane.standard && self.plan.bass => Clef::Bass.into(),
                _ if !self.lane.standard => Clef::Treble.into(),
                _ => {
                    let found = measure.clefs.get(self.lane.staff).copied();
                    octaves::clef(found.unwrap_or_default(), measure.octaves, self.plan)
                }
            };
            let own = |mark: &&Mark| {
                mark.staff == self.lane.staff
                    || Some(mark.staff) == self.lane.tab
                    || (Some(mark.staff) == dynamics && matches!(mark.kind, MarkKind::Dynamic(_)))
            };
            let mut marks: Vec<&Mark> = measure.marks.iter().filter(own).collect();
            marks.sort_by_key(|m| m.at);
            let mut voices: [Vec<Placed>; SLOTS] = Default::default();
            for ((staff, name), events) in &measure.voices {
                if *staff != self.lane.staff {
                    continue;
                }
                let sounds: usize = events.iter().map(|e| e.notes.len()).sum();
                let slot = self.slots.get(name).copied();
                match slot.and_then(|slot| voices.get_mut(slot)) {
                    Some(voice) => {
                        let mut events = events.clone();
                        if measure.slashes.contains(staff) && !self.lane.slashes {
                            for note in events.iter_mut().flat_map(|e| &mut e.notes) {
                                note.marks.slashed = true;
                            }
                        }
                        if let Some(tab) = self.lane.tab {
                            let of = |wanted| {
                                let all = measure.voices.iter();
                                let of_staff = all.filter(|((s, _), _)| *s == wanted);
                                let mut found: Vec<_> =
                                    of_staff.map(|((_, n), e)| (n, e)).collect();
                                found.sort_by_key(|(n, _)| by_number(n));
                                found
                            };
                            // The voices of both staves come in the same order.
                            let rank = of(*staff).iter().position(|(n, _)| *n == name);
                            let mut voices: Vec<_> = of(tab).into_iter().enumerate().collect();
                            voices.sort_by_key(|(index, _)| Some(*index) != rank);
                            let tab: Vec<&Event> =
                                voices.iter().flat_map(|(_, (_, e))| *e).collect();
                            join_tab(&mut events, &tab);
                        }
                        *voice = self.voice(&events, length);
                    }
                    _ => self.report.add_many(ImportIssue::Notes, sounds),
                }
            }
            self.marks(&mut voices, &marks, length);
            let mut bar = Bar {
                simile: None,
                clef_octave: clef.octave,
                clef: clef.clef,
                voices: Vec::new(),
            };
            for (slot, voice) in voices.into_iter().enumerate() {
                let beats: Vec<Beat> = voice.into_iter().map(|p| p.beat).collect();
                let says = |b: &Beat| {
                    let words = !b.text.is_empty() || !b.lyrics.is_empty();
                    !b.is_rest() || b.chord.is_some() || words || b.marks.golpe.is_some()
                };
                if beats.iter().any(says) {
                    bar.voices.push(Voice {
                        slot: slot as u8,
                        beats,
                    });
                }
            }
            let sign = |staff: usize| measure.similes.get(staff).copied().flatten();
            let sign = sign(self.lane.staff).or(self.lane.tab.and_then(sign));
            if sign.is_some_and(|sign| !bar.take_simile(sign)) {
                self.report.add(ImportIssue::SimileMarks);
            }
            found.push(bar);
        }
        let fretted = self.plan.kind == InstrumentKind::Fretted;
        strings::finish(&mut found, &self.tuning, self.capo, fretted, self.report);
        Staff {
            id: self.ids.next_id(),
            tuning: self.tuning,
            capo_fret: self.capo,
            bars: found,
            regions: Vec::new(),
            chords: self.chords,
        }
    }

    fn beat(&mut self, duration: Duration) -> Beat {
        Beat {
            id: self.ids.next_id(),
            duration,
            grace: None,
            dynamic: Dynamic::default(),
            stroke: None,
            marks: BeatMarks::default(),
            chord: None,
            lyrics: Vec::new(),
            text: String::new(),
            notes: Vec::new(),
        }
    }

    // ---- The rhythm -------------------------------------------------------------------------

    /// The beats of a voice in a bar of `length`.
    /// Programs round note values their divisions can't say; the note values are right then, so
    /// `now` counts those, and `drift` says how far it is ahead of the file.
    fn voice(&mut self, events: &[Event], length: Rational) -> Vec<Placed> {
        let mut found: Vec<Placed> = Vec::new();
        let mut now = Rational::ZERO;
        let mut drift = Rational::ZERO;
        let mut events: Vec<&Event> = events.iter().collect();
        events.sort_by_key(|e| e.at);
        let mut tuplet = None;
        for event in events {
            let mut at = event.at + drift;
            if at.den() > 1_000_000_000 || now.den() > 1_000_000_000 {
                self.report.add_many(ImportIssue::Notes, event.notes.len());
                continue;
            }
            let own = event.written.and_then(|w| w.tuplet);
            if at > now {
                let gap = at - now;
                match rests(gap, [None, tuplet, own]) {
                    Some(values) => {
                        for value in values {
                            let beat = self.beat(value);
                            found.push(Placed {
                                at: now - drift,
                                order: 0,
                                beat,
                            });
                            now += value.length();
                        }
                    }
                    // Too odd for rests: the note comes early.
                    None => {
                        if gap >= event.unit {
                            self.report.add(ImportIssue::Rhythm);
                        }
                        drift = drift - gap;
                        at = now;
                    }
                }
            }
            if at < now {
                if now - at < event.unit {
                    drift += now - at;
                } else {
                    // Two at once in one voice.
                    self.report.add_many(ImportIssue::Notes, event.notes.len());
                    continue;
                }
            }
            if event.grace.is_some() {
                if event.notes.is_empty() {
                    continue;
                }
                let value = event.written.unwrap_or(plain(NoteValue::Eighth));
                let beat = self.sounding_beat(event, value, true);
                found.push(Placed {
                    at: event.at,
                    order: event.order,
                    beat,
                });
                continue;
            }
            let (values, exact) = values(event);
            if !exact {
                self.report.add(ImportIssue::Rhythm);
            }
            let mut place = event.at;
            for (index, value) in values.iter().enumerate() {
                let beat = if event.notes.is_empty() {
                    let mut rest = self.beat(*value);
                    rest.marks.legato = event.legato;
                    if index == 0 {
                        self.lyrics(&mut rest, &event.lyrics);
                        rest.marks.golpe = event.golpe;
                    }
                    rest
                } else {
                    self.sounding_beat(event, *value, index == 0)
                };
                found.push(Placed {
                    at: place,
                    order: event.order,
                    beat,
                });
                place += value.length();
                now += value.length();
                drift += value.length();
            }
            drift = drift - event.length;
            tuplet = own;
        }
        if now < length
            && now.den() <= 1_000_000_000
            && let Some(values) = rests(length - now, [None, tuplet, None])
        {
            for value in values {
                let beat = self.beat(value);
                found.push(Placed {
                    at: now - drift,
                    order: 0,
                    beat,
                });
                now += value.length();
            }
        }
        found
    }

    /// The beat of an event, or of a later part of it.
    fn sounding_beat(&mut self, event: &Event, value: Duration, first: bool) -> Beat {
        let mut beat = self.beat(value);
        beat.grace = event.grace;
        beat.marks.legato = event.legato;
        beat.marks.golpe = event.golpe.filter(|_| first);
        for heard in &event.notes {
            let pitch = match &heard.sound {
                Sound::Pitch(midi) => {
                    let mut midi = *midi;
                    if !(0..=127).contains(&midi) {
                        self.report.add(ImportIssue::Pitches);
                        midi = midi.rem_euclid(12) + if midi < 0 { 0 } else { 108 };
                    }
                    self.pitch(
                        midi as u8,
                        heard.marks.place,
                        heard.marks.effects.harmonic.is_some(),
                    )
                }
                Sound::Drum { id, step, cross } => {
                    let (piece, sure) = self.kit.piece(id.as_deref(), *step, *cross);
                    if !sure {
                        self.report.add(ImportIssue::DrumSounds);
                    }
                    NotePitch::Drum { piece }
                }
            };
            let taken = |n: &Note| match (n.pitch, pitch) {
                (NotePitch::Fretted { string: a, .. }, NotePitch::Fretted { string: b, .. }) => {
                    a == b
                }
                (a, b) => a == b,
            };
            let mut pitch = pitch;
            if beat.notes.iter().any(taken) {
                // Two notes on one string: the fingering finds another one.
                match (pitch, &heard.sound) {
                    (NotePitch::Fretted { .. }, Sound::Pitch(midi)) => {
                        pitch = NotePitch::Pitched {
                            midi: (*midi).clamp(0, 127) as u8,
                        };
                    }
                    _ => continue,
                }
            }
            if beat.notes.len() >= 255 {
                self.report.add(ImportIssue::Notes);
                continue;
            }
            let marks = &heard.marks;
            beat.marks.slashed |= marks.slashed;
            beat.marks.bar_vibrato = beat.marks.bar_vibrato.max(marks.bar_vibrato);
            let mut effects = marks.effects.clone();
            if !first {
                // The rest of a note that needs several note values.
                effects = model::NoteEffects {
                    palm_mute: effects.palm_mute,
                    let_ring: effects.let_ring,
                    dead: effects.dead,
                    vibrato: effects.vibrato,
                    ..Default::default()
                };
            } else {
                let base = match pitch {
                    NotePitch::Fretted { fret, .. } => Some(fret),
                    NotePitch::Pitched { midi } => Some(midi),
                    NotePitch::Drum { .. } => None,
                };
                effects.trill = marks.trill.zip(base).map(|(up, base)| base + up);
                beat.stroke = beat.stroke.or(marks.stroke);
                beat.marks.tremolo_picking = beat.marks.tremolo_picking.max(marks.tremolo);
                beat.marks.fade = beat.marks.fade.or(marks.fade);
                beat.marks.slap = beat.marks.slap.or(marks.slap);
                beat.marks.whammy = beat.marks.whammy.or(marks.whammy);
                beat.marks.rasgueado = beat.marks.rasgueado.or(marks.rasgueado);
            }
            if effects.bend.is_some() && event.grace.is_some() {
                effects.bend = None;
                self.report.add(ImportIssue::GraceBends);
            }
            effects.dynamic = heard.percent.and_then(own_dynamic);
            beat.notes.push(Note {
                id: self.ids.next_id(),
                pitch,
                tied: heard.tied || !first,
                effects,
            });
        }
        if first {
            self.lyrics(&mut beat, &event.lyrics);
        }
        beat
    }

    /// String and fret if the file says them, else the pitch; strings come later.
    fn pitch(&mut self, midi: u8, place: Option<(u8, u8)>, harmonic: bool) -> NotePitch {
        let found = place
            .filter(|_| !self.tuning.is_empty())
            .and_then(|(string, fret)| {
                let string = self.tuning.len().checked_sub(usize::from(string))?;
                (string < self.tuning.len() && fret <= MAX_FRET).then_some(NotePitch::Fretted {
                    string: string as u8,
                    fret,
                })
            });
        let Some(pitch) = found else {
            return NotePitch::Pitched { midi };
        };
        // Harmonics are written as they sound or as they are played.
        if midi_of(&self.tuning, self.capo, pitch) != Some(midi.into()) && !harmonic {
            self.report.add(ImportIssue::Pitches);
        }
        pitch
    }

    fn lyrics(&mut self, beat: &mut Beat, lyrics: &[(String, String)]) {
        for (name, text) in lyrics {
            let line = match self.lines.iter().position(|l| l == name) {
                Some(line) => line,
                None if self.lines.len() < MAX_LYRIC_LINES => {
                    // Numbers are places, if they are small.
                    let wanted = name
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=MAX_LYRIC_LINES).contains(n));
                    let lines = wanted.unwrap_or(self.lines.len() + 1);
                    while self.lines.len() + 1 < lines {
                        self.lines.push((self.lines.len() + 1).to_string());
                    }
                    self.lines.push(name.clone());
                    self.lines.len() - 1
                }
                None => {
                    self.report.add(ImportIssue::Lyrics);
                    continue;
                }
            };
            if beat.lyrics.len() <= line {
                beat.lyrics.resize(line + 1, String::new());
            }
            if let Some(slot) = beat.lyrics.get_mut(line) {
                slot.clone_from(text);
            }
        }
    }

    // ---- Marks ------------------------------------------------------------------------------

    /// Puts the marks of a measure on the beats of its voices.
    fn marks(&mut self, voices: &mut [Vec<Placed>; SLOTS], marks: &[&Mark], length: Rational) {
        let slot_of = |mark: &Mark| -> Option<usize> {
            let name = mark.voice.as_ref().filter(|_| self.plan.ours)?;
            self.slots.get(name).copied()
        };
        let targets: Vec<Option<usize>> = marks.iter().map(|m| slot_of(m)).collect();
        for (mark, slot) in marks.iter().zip(&targets) {
            match &mark.kind {
                MarkKind::Text(text) => {
                    let beat = self.beat_at(voices, *slot, (mark.at, mark.order), false, length);
                    match beat {
                        Some(beat) if beat.text.is_empty() => beat.text.clone_from(text),
                        // The tab says it again.
                        Some(beat) if beat.text.split(", ").any(|t| t == text) => {}
                        Some(beat) => beat.text = format!("{}, {text}", beat.text),
                        None => {}
                    }
                }
                MarkKind::Chord {
                    name,
                    diagram,
                    shown,
                } => {
                    let same = |c: &&Chord| c.name == *name && c.diagram == *diagram;
                    let id = match self.chords.iter().find(same) {
                        Some(chord) => chord.id,
                        None => {
                            let id = self.ids.next_id();
                            self.chords.push(Chord {
                                id,
                                name: name.clone(),
                                diagram: diagram.clone(),
                                show_diagram: *shown,
                            });
                            id
                        }
                    };
                    if let Some(beat) =
                        self.beat_at(voices, *slot, (mark.at, mark.order), true, length)
                    {
                        beat.chord = Some(id);
                    }
                }
                _ => {}
            }
        }
        let running = self.running.iter_mut().zip(voices.iter_mut());
        for (slot, (running, voice)) in running.enumerate() {
            let own = marks.iter().zip(&targets);
            let own = own.filter(|(_, target)| target.is_none_or(|t| t == slot));
            let mut own = own.map(|(mark, _)| *mark).peekable();
            for placed in voice {
                let mut accented = false;
                while let Some(mark) = own.next_if(|m| placed.follows(m)) {
                    accented |= matches!(mark.kind, MarkKind::Accent);
                    running.apply(mark);
                }
                let beat = &mut placed.beat;
                if accented {
                    accent(beat);
                }
                // Grace notes stand under the sign as well.
                beat.marks.octave = running.octave.as_ref().map(|(sign, _)| *sign);
                if beat.grace.is_none() {
                    beat.marks.hairpin = running.hairpin.as_ref().map(|(hairpin, _)| *hairpin);
                }
                if !beat.notes.is_empty() {
                    beat.dynamic = running.dynamic;
                    for note in &mut beat.notes {
                        let own = &mut note.effects.dynamic;
                        *own = own.filter(|d| *d != running.dynamic);
                    }
                }
            }
            for mark in own {
                running.apply(mark);
            }
        }
    }

    /// The beat at a time of the measure: of the voice `slot`, or of any. A chord may need one
    /// where none begins: the beat that is there is cut then.
    fn beat_at<'v>(
        &mut self,
        voices: &'v mut [Vec<Placed>; SLOTS],
        slot: Option<usize>,
        (at, order): (Rational, usize),
        cut: bool,
        length: Rational,
    ) -> Option<&'v mut Beat> {
        let slots: Vec<usize> = match slot {
            Some(slot) => vec![slot],
            None => (0..SLOTS).collect(),
        };
        // Of those that begin now, the first one after the mark in the file. Without one it is
        // for a note that lasts, not for a grace note.
        let begin = slots.iter().flat_map(|&slot| {
            let voice = voices.get(slot).map_or(&[][..], Vec::as_slice);
            let placed = voice.iter().enumerate().filter(|(_, p)| p.at == at);
            placed
                .filter(move |(_, p)| p.beat.grace.is_none() || p.order > order)
                .map(move |(index, p)| (p.order <= order, p.order, slot, index))
        });
        let exact = begin.min().map(|(.., slot, index)| (slot, index));
        if let Some((slot, index)) = exact {
            return voices.get_mut(slot)?.get_mut(index).map(|p| &mut p.beat);
        }
        let used = slots
            .iter()
            .copied()
            .find(|&s| voices.get(s).is_some_and(|v| !v.is_empty()));
        let slot = used.or(slot).unwrap_or(0);
        if voices.get(slot)?.is_empty() {
            // Silence with something written over it.
            let silence = self.voice(&[], length);
            *voices.get_mut(slot)? = silence;
        }
        let voice = voices.get_mut(slot)?;
        let index = voice.partition_point(|p| p.at <= at).saturating_sub(1);
        let begun = voice.get(index)?;
        if cut && begun.at < at && begun.beat.grace.is_none() {
            let tuplet = begun.beat.duration.tuplet;
            let whole = begun.beat.duration.length();
            let part = at - begun.at;
            let halves = (part < whole)
                .then(|| {
                    Some((
                        rests(part, [None, tuplet, None])?,
                        rests(whole - part, [None, tuplet, None])?,
                    ))
                })
                .flatten();
            if let Some((before, after)) = halves {
                let index = self.cut(voice, index, &before, &after);
                return voices.get_mut(slot)?.get_mut(index).map(|p| &mut p.beat);
            }
        }
        // The nearest one.
        let index = match voice.get(index + 1) {
            Some(next) if next.at - at < at - begun.at => index + 1,
            _ => index,
        };
        voices.get_mut(slot)?.get_mut(index).map(|p| &mut p.beat)
    }

    /// Cuts a beat into these note values, tied. Answers where the first one of `after` is.
    fn cut(
        &mut self,
        voice: &mut Vec<Placed>,
        index: usize,
        before: &[Duration],
        after: &[Duration],
    ) -> usize {
        let Some(whole) = voice.get(index) else {
            return index;
        };
        let mut at = whole.at;
        let mut pieces = Vec::new();
        for (piece, value) in before.iter().chain(after).enumerate() {
            let mut beat = whole.beat.clone();
            beat.duration = *value;
            if piece > 0 {
                let rest = self.beat(*value);
                // What goes on over all of the beat.
                let marks = BeatMarks {
                    legato: beat.marks.legato,
                    slashed: beat.marks.slashed,
                    bar_vibrato: beat.marks.bar_vibrato,
                    ..BeatMarks::default()
                };
                beat = Beat {
                    notes: beat.notes,
                    marks,
                    ..rest
                };
                for note in &mut beat.notes {
                    note.id = self.ids.next_id();
                    note.tied = true;
                    note.effects = model::NoteEffects {
                        palm_mute: note.effects.palm_mute,
                        let_ring: note.effects.let_ring,
                        dead: note.effects.dead,
                        vibrato: note.effects.vibrato,
                        ..Default::default()
                    };
                }
            }
            pieces.push(Placed {
                at,
                order: whole.order,
                beat,
            });
            at += value.length();
        }
        voice.splice(index..=index, pieces);
        index + before.len()
    }
}

impl Placed {
    /// Whether a mark before or at this beat counts for it.
    fn follows(&self, mark: &Mark) -> bool {
        mark.at < self.at
            || (mark.at == self.at && (self.beat.grace.is_none() || mark.order < self.order))
    }
}

/// What goes on from beat to beat in a voice.
#[derive(Default)]
struct Running {
    dynamic: Dynamic,
    /// With its number.
    hairpin: Option<(Hairpin, String)>,
    octave: Option<(OctaveSign, String)>,
}

impl Running {
    fn apply(&mut self, mark: &Mark) {
        match &mark.kind {
            MarkKind::Dynamic(dynamic) => self.dynamic = *dynamic,
            MarkKind::Wedge(Some(hairpin), number) => {
                self.hairpin = Some((*hairpin, number.clone()));
            }
            MarkKind::Octave(Some(sign), number) => {
                self.octave = Some((*sign, number.clone()));
            }
            MarkKind::Octave(None, number)
                if self.octave.as_ref().is_some_and(|(_, n)| n == number) =>
            {
                self.octave = None;
            }
            MarkKind::Wedge(None, number)
                if self.hairpin.as_ref().is_some_and(|(_, n)| n == number) =>
            {
                self.hairpin = None;
            }
            _ => {}
        }
    }
}

fn plain(value: NoteValue) -> Duration {
    Duration {
        value,
        dots: 0,
        tuplet: None,
    }
}

/// The tuplets a length may be written with, if nothing says which.
const TUPLETS: [(u8, u8); 6] = [(3, 2), (5, 4), (6, 4), (7, 4), (9, 8), (7, 8)];

/// Note values that fill a length: with one of these tuplets, or any usual one.
fn rests(length: Rational, likely: [Option<Tuplet>; 3]) -> Option<Vec<Duration>> {
    let usual = TUPLETS
        .iter()
        .map(|&(actual, normal)| Some(Tuplet::new(actual, normal)));
    let mut all = likely.into_iter().chain(usual);
    all.find_map(|tuplet| Duration::decompose(length, tuplet))
}

/// The note values of an event, and whether they are what the file says.
fn values(event: &Event) -> (Vec<Duration>, bool) {
    if let Some(written) = event.written {
        let off = written.length() - event.length;
        let off = off.max(Rational::ZERO - off);
        // Off by less than a division: the file can't say it better.
        if off < event.unit || event.length.is_zero() {
            return (vec![written], true);
        }
    }
    let tuplet = event.written.and_then(|w| w.tuplet);
    if let Some(values) = rests(event.length, [tuplet, None, None]) {
        return (values, true);
    }
    match event.written {
        Some(written) => (vec![written], false),
        None => {
            // Not longer than it is, or the voice wouldn't fit its bar (#770); a length that is
            // short of one by rounding counts as whole.
            let sixtyfourths = (event.length.to_f64() * 64.0 + 0.05).floor().max(1.0) as i64;
            let near = Duration::decompose(Rational::new(sixtyfourths, 64), None);
            (near.unwrap_or(vec![plain(NoteValue::Quarter)]), false)
        }
    }
}

/// The dynamic a note's own velocity stands for: only what Taktloft writes, because other
/// programs write how a player would vary it.
fn own_dynamic(found: f32) -> Option<Dynamic> {
    let same = |d: &Dynamic| (percent(*d) - found).abs() < 0.02;
    DYNAMICS.iter().map(|(dynamic, _)| *dynamic).find(same)
}
