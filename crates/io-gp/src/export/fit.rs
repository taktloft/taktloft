// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A song as a Guitar Pro file can hold it: what the format has no place for is changed or left
//! out here, and noted. The writer then writes everything it is given, so that a file read again
//! gives the song this makes.

use std::collections::{BTreeSet, HashMap};

use model::{
    ChannelMix, Chord, ChordDiagram, DrumPiece, ExportIssue, Finger, GpSound, Groove, Id,
    Instrument, InstrumentKind, Meta, Notation, Pickup, Score, SwingGrid, TempoChange, Track,
    TripletFeel,
};
use timing::Rational;

use super::strings::{Stringed, onto_strings};
use super::xml::clean;
use super::{beats, instruments, mix, regions};
use crate::gpif::master_bars::offset_of;
use crate::gpif::track_sound::ChannelStrip;
use crate::gpif::tracks::{GENERAL_MIDI, barres};
use crate::sound;

/// The song to write.
pub(super) struct Fitted {
    pub score: Score,
    /// Per track: where its fader and pan start, and what changes later.
    pub strips: HashMap<Id, ChannelStrip>,
    /// The staves without strings, as they are written.
    pub stringed: HashMap<Id, Stringed>,
    pub issues: BTreeSet<ExportIssue>,
}

/// Notes the kinds of content that are changed or left out.
#[derive(Default)]
pub(super) struct Issues(pub BTreeSet<ExportIssue>);

impl Issues {
    pub fn add(&mut self, issue: ExportIssue, is: bool) {
        if is {
            self.0.insert(issue);
        }
    }
}

/// A text the reader trims.
fn trimmed(text: &str) -> String {
    clean(text).trim().to_string()
}

/// The tempo units a file can hold, with their codes.
pub(super) const TEMPO_UNITS: [(i64, i64); 5] = [(1, 8), (1, 4), (3, 8), (1, 2), (3, 4)];

pub(super) fn fit(mut score: Score, tracks: Option<&[usize]>) -> Fitted {
    let mut issues = Issues::default();
    if let Some(wanted) = tracks {
        let mut index = 0;
        score.tracks.retain(|_| {
            index += 1;
            wanted.contains(&(index - 1))
        });
    }
    score.meta = fit_meta(&score.meta);
    score.stylesheet = Default::default();
    fit_sections(&mut score, &mut issues);
    fit_tempo(&mut score);
    let mut cut = Vec::new();
    for track in &score.tracks {
        let of = |staff| regions::bars(&score, staff, &mut issues);
        cut.push(track.staves.iter().map(of).collect::<Vec<_>>());
    }
    let mut stringed = HashMap::new();
    for (track, cut) in score.tracks.iter_mut().zip(cut) {
        for (staff, bars) in track.staves.iter_mut().zip(cut) {
            staff.bars = bars;
            staff.regions.clear();
        }
        fit_track(track, &mut stringed, &mut issues);
    }
    let strips = mix::fit(&mut score, &mut issues);
    let lengths = score.bar_lengths();
    let bars = score.master_bars.iter_mut().zip(lengths);
    for (index, (bar, length)) in bars.enumerate() {
        bar.pickup &= index == 0;
        bar.fermatas.retain(|f| f.offset < length);
        for fermata in &mut bar.fermatas {
            fermata.gp_length.get_or_insert(DEFAULT_FERMATA_LENGTH);
        }
        bar.repeat_end = bar.repeat_end.map(|count| count.max(1));
    }
    Fitted {
        score,
        strips,
        stringed,
        issues: issues.0,
    }
}

/// The length of a fermata that didn't come from Guitar Pro, in percent: the middle.
pub(super) const DEFAULT_FERMATA_LENGTH: u8 = 50;

fn fit_meta(meta: &Meta) -> Meta {
    Meta {
        title: trimmed(&meta.title),
        subtitle: trimmed(&meta.subtitle),
        artist: trimmed(&meta.artist),
        album: trimmed(&meta.album),
        words: trimmed(&meta.words),
        music: trimmed(&meta.music),
        copyright: trimmed(&meta.copyright),
        tabber: trimmed(&meta.tabber),
        instructions: trimmed(&meta.instructions),
        notices: trimmed(&meta.notices),
    }
}

/// The triplet feel a section's groove is, if it is one: a swing without a template.
fn feel_of(groove: &Groove) -> Option<TripletFeel> {
    let (triplet, dotted) = match groove.grid {
        SwingGrid::Eighth => (TripletFeel::Triplet8th, TripletFeel::Dotted8th),
        SwingGrid::Sixteenth => (TripletFeel::Triplet16th, TripletFeel::Dotted16th),
    };
    match groove.swing {
        s if s == Groove::straight() => Some(TripletFeel::None),
        s if s == Groove::triplet() => Some(triplet),
        s if s == Groove::dotted() => Some(dotted),
        _ => None,
    }
}

/// Sections begin on a bar of their own; their grooves become the triplet feel of their bars.
fn fit_sections(score: &mut Score, issues: &mut Issues) {
    let count = score.master_bars.len();
    score.sections.retain(|s| s.first_bar < count);
    score.sections.sort_by_key(|s| s.first_bar);
    score.sections.dedup_by_key(|s| s.first_bar);
    let ends: Vec<usize> = score.sections.iter().map(|s| s.first_bar).collect();
    let ends = ends.into_iter().skip(1).chain([count]);
    for (section, end) in score.sections.iter_mut().zip(ends) {
        section.letter = trimmed(&section.letter);
        section.name = trimmed(&section.name);
        let Some(groove) = section.groove.take() else {
            continue;
        };
        let feel = feel_of(&groove);
        issues.add(
            ExportIssue::Grooves,
            feel.is_none() || groove.template.is_some_and(|_| groove.amount > 0),
        );
        for bar in score
            .master_bars
            .iter_mut()
            .take(end)
            .skip(section.first_bar)
        {
            bar.triplet_feel = feel.unwrap_or(TripletFeel::None);
        }
    }
}

/// Tempos in the units a file has, at places it can name; and one at the start, where Guitar Pro
/// needs one and Taktloft plays 120 without it.
fn fit_tempo(score: &mut Score) {
    let bars = &score.master_bars;
    let lengths = score.bar_lengths();
    score.tempo_changes.retain(|c| c.bar < bars.len());
    for change in &mut score.tempo_changes {
        if let Some(&length) = lengths.get(change.bar) {
            change.offset = place(change.offset, length);
        }
        let unit = TEMPO_UNITS
            .map(|(n, d)| Rational::new(n, d))
            .into_iter()
            .find(|&unit| unit == change.beat_unit);
        if unit.is_none() {
            change.beat_unit = Rational::new(1, 4);
            change.beats_per_minute = change.quarters_per_minute;
        }
        change.quarters_per_minute = change.beats_per_minute * change.beat_unit.to_f64() * 4.0;
        change.text = trimmed(&change.text);
    }
    score.tempo_changes.sort_by_key(|c| (c.bar, c.offset));
    let first = score.tempo_changes.first();
    if first.is_none_or(|c| (c.bar, c.offset) != (0, Rational::ZERO)) && !bars.is_empty() {
        let start = TempoChange {
            id: NEW,
            bar: 0,
            offset: Rational::ZERO,
            quarters_per_minute: 120.0,
            beats_per_minute: 120.0,
            beat_unit: Rational::new(1, 4),
            ramp_to_next: false,
            text: String::new(),
        };
        score.tempo_changes.insert(0, start);
    }
}

/// The ID of what is made here: nothing refers to it.
pub(super) const NEW: Id = Id {
    origin: 0,
    counter: 0,
};

/// A place in a bar as a file can say it.
fn place(offset: Rational, bar_length: Rational) -> Rational {
    offset_of(position(offset, bar_length), bar_length)
}

/// An offset as a share of the bar.
pub(super) fn position(offset: Rational, bar_length: Rational) -> f64 {
    (offset.to_f64() / bar_length.to_f64()).clamp(0.0, 1.0)
}

fn fit_track(track: &mut Track, stringed: &mut HashMap<Id, Stringed>, issues: &mut Issues) {
    track.name = trimmed(&track.name);
    track.short_name = trimmed(&track.short_name);
    track.drum_lanes = None;
    track.humanize = Default::default();
    if track.staves.is_empty() {
        track.staves.push(model::Staff {
            id: NEW,
            tuning: Vec::new(),
            capo_fret: 0,
            bars: Vec::new(),
            regions: Vec::new(),
            chords: Vec::new(),
        });
    }
    let kind = track.instrument.kind;
    fit_instrument(track, issues);
    if kind != InstrumentKind::Fretted {
        track.notation = Notation::STANDARD_ONLY;
    } else if !track.notation.standard && !track.notation.tab {
        track.notation.standard = true;
    }
    let pieces = track.instrument.drum_pieces.len();
    for staff in &mut track.staves {
        match kind {
            InstrumentKind::Fretted if staff.tuning.iter().all(|&open| open == 0) => {
                staff.tuning = model::instruments::GUITAR.to_vec();
            }
            InstrumentKind::Fretted => {}
            InstrumentKind::Drums | InstrumentKind::Pitched => {
                staff.tuning.clear();
                staff.capo_fret = 0;
            }
        }
        let strings = staff.tuning.len();
        // The file has a list of names before the one of diagrams.
        staff.chords.sort_by_key(|c| !c.diagram.frets.is_empty());
        for chord in &mut staff.chords {
            fit_chord(chord, issues);
        }
        beats::fit(
            staff,
            &beats::Player {
                kind,
                strings,
                pieces,
            },
            issues,
        );
        if kind == InstrumentKind::Pitched {
            let written = onto_strings(staff);
            issues.add(ExportIssue::UnplayableNotes, written.lost);
            stringed.insert(staff.id, written);
        }
    }
}

fn fit_instrument(track: &mut Track, issues: &mut Issues) {
    let instrument = &mut track.instrument;
    instrument.midi_program = instrument.midi_program.min(127);
    instrument.midi_bank = instrument.midi_bank.min(127);
    instrument.gp_type = instruments::gp_type(instrument).to_string();
    if instrument.kind == InstrumentKind::Drums {
        if instrument.drum_pieces.is_empty() {
            instrument.drum_pieces = model::drums::import_kit();
        }
        for DrumPiece { name, .. } in &mut instrument.drum_pieces {
            *name = trimmed(name);
        }
    } else {
        instrument.drum_pieces.clear();
    }
    let bass = (32..=39).contains(&instrument.midi_program)
        || instrument.gp_type.to_lowercase().contains("bass");
    let guitar = electric_guitar(instrument, bass);
    let sound = &mut instrument.gp_sound;
    sound.soundbank = trimmed(&sound.soundbank);
    if sound.soundbank.is_empty()
        && let Some(guitar) = guitar
    {
        *sound = GpSound {
            name: instruments::name(instrument.midi_program).to_string(),
            mixer_volume: sound.mixer_volume,
            mixer_pan: sound.mixer_pan,
            ..guitar
        };
    } else if sound.soundbank.is_empty() {
        if instrument.kind == InstrumentKind::Drums {
            // The program is the kit's, which is in the place of the bank here.
            instrument.midi_program = 0;
        }
        // One of the General MIDI sounds, which Guitar Pro names by where it lists them.
        *sound = GpSound {
            name: instruments::name(instrument.midi_program).to_string(),
            category: format!("{GENERAL_MIDI}{}", instrument.midi_program),
            mixer_volume: sound.mixer_volume,
            mixer_pan: sound.mixer_pan,
            ..GpSound::default()
        };
    }
    if !sound.category.starts_with(GENERAL_MIDI) {
        // The file has a place for a bank, but it is Guitar Pro's.
        issues.add(ExportIssue::Sounds, instrument.midi_bank != 0);
        instrument.midi_bank = 0;
    }
    sound.name = trimmed(&sound.name);
    sound.category = trimmed(&sound.category);
    sound.pickup_setting = sound.pickup_setting.filter(|&s| s <= sound::MAX_SETTING);
    for effect in &mut sound.effects {
        *effect = clean(effect);
    }
    let fretted = instrument.kind == InstrumentKind::Fretted;
    let own = instrument.pickup;
    instrument.pickup = fretted
        .then(|| sound::pickup(&instrument.gp_sound, bass))
        .flatten();
    issues.add(
        ExportIssue::Sounds,
        fretted && own.is_some() && own != instrument.pickup,
    );
}

/// The sound to name for an electric guitar without one of its own. A nylon guitar can have an
/// electric one's program, and only a General MIDI sound can have a bank.
fn electric_guitar(instrument: &Instrument, bass: bool) -> Option<GpSound> {
    let kind = instrument.gp_type.to_lowercase();
    let acoustic = kind.contains("nylon") || kind.contains("classical");
    let fretted = instrument.kind == InstrumentKind::Fretted;
    if !fretted || bass || acoustic || instrument.midi_bank != 0 {
        return None;
    }
    let pickup = instrument.pickup.unwrap_or(Pickup::BridgeHumbucker);
    sound::electric_guitar(instrument.midi_program, pickup)
}

/// A diagram counts its frets from the one before its first, so none can be below that; and a
/// barre is a finger that holds more than one string.
fn fit_chord(chord: &mut Chord, issues: &mut Issues) {
    chord.name = clean(&chord.name);
    let old = std::mem::take(&mut chord.diagram);
    let mut frets = old.frets.clone();
    frets.truncate(16);
    if frets.is_empty() {
        // Only a name.
        chord.show_diagram = false;
        return;
    }
    let lowest = frets.iter().flatten().copied().filter(|&f| f > 0).min();
    let first = old.first_fret.max(1).min(lowest.unwrap_or(u8::MAX));
    let mut fingers: Vec<Option<Finger>> = old.fingers.clone();
    fingers.resize(frets.len(), None);
    for (finger, fret) in fingers.iter_mut().zip(&frets) {
        *finger = finger.filter(|_| fret.is_some());
    }
    for &barre in old.barres.iter().filter(|&&b| b > 0) {
        if barres(&frets, &fingers).contains(&barre) {
            // A finger has it already.
            continue;
        }
        let on_it = || frets.iter().map(move |&fret| fret == Some(barre));
        let free = fingers.iter().zip(on_it());
        if free.filter(|&(finger, on)| on && finger.is_none()).count() < 2 {
            continue;
        }
        for (finger, on) in fingers.iter_mut().zip(on_it()) {
            if on && finger.is_none() {
                *finger = Some(Finger::Index);
            }
        }
    }
    if fingers.iter().all(Option::is_none) {
        fingers.clear();
    }
    let mut wanted = old.barres;
    wanted.sort_unstable();
    let barres = barres(&frets, &fingers);
    let mut held = barres.clone();
    held.sort_unstable();
    issues.add(
        ExportIssue::ChordDiagrams,
        wanted != held || first != old.first_fret.max(1),
    );
    chord.diagram = ChordDiagram {
        first_fret: first,
        frets,
        fingers,
        barres,
    };
    chord.show_diagram &= chord.diagram.has_shape();
}

/// The mixer as the file keeps it: the start of each track is in its sound, only a muted or solo
/// track has a channel.
pub(super) fn channels(score: &mut Score, issues: &mut Issues) -> HashMap<Id, ChannelMix> {
    let mixer = std::mem::take(&mut score.mixer);
    let written =
        |track: Option<Id>| track.is_none_or(|id| score.tracks.iter().any(|t| t.id == id));
    let chains = mixer
        .chains
        .iter()
        .any(|(t, chain)| written(*t) && !chain.is_empty());
    let sounds = mixer.sounds.iter().any(|(t, _)| written(Some(*t)));
    issues.add(ExportIssue::Sounds, chains || sounds);
    let master = mixer.channel(None);
    issues.add(
        ExportIssue::MasterVolume,
        master.is_some_and(|m| m.volume_db != 0.0),
    );
    let own = |(track, mix): (Option<Id>, ChannelMix)| track.map(|track| (track, mix));
    mixer.channels.into_iter().filter_map(own).collect()
}
