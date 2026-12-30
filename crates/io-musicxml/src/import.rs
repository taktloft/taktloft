// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From a MusicXML document to a score: the parts, which staves belong together, and what
//! plays them.

use std::collections::HashMap;

use fingering::tuning_for;
use model::{
    Clef, GpSound, IdGen, ImportIssue, ImportReport, Instrument, InstrumentKind, Meta, Notation,
    Score, Track, instruments,
};
use timing::Rational;

use crate::drums::Kit;
use crate::export::FIELDS;
use crate::part::{self, PartData, Sound, Strings};
use crate::song::{Bars, Song, signature};
use crate::staves::{Lane, StaffPlan, build};
use crate::xml::{Node, child, children, content, number, text};
use crate::{Import, Result, damaged, file};

/// More than this is not a song.
const MAX_PARTS: usize = 256;
const MAX_MEASURES: usize = 20_000;
/// Bars of all staves together.
const MAX_BARS: usize = 1_000_000;

/// Imports a MusicXML file from its bytes, plain or compressed.
pub fn import(file: &[u8]) -> Result<Import> {
    import_text(&file::text(file)?)
}

/// Imports a MusicXML document, for example from the clipboard.
pub fn import_text(text: &str) -> Result<Import> {
    let document = file::parse(text)?;
    let root = document.root_element();
    let parts = parts(root)?;
    if parts.len() > MAX_PARTS {
        return Err(damaged("it has too many parts"));
    }
    let count = parts.iter().map(|(_, m)| m.len()).max().unwrap_or(0);
    if count == 0 {
        return Err(damaged("it has no measures"));
    }
    if count > MAX_MEASURES {
        return Err(damaged("it has too many measures"));
    }
    let mut report = ImportReport::default();
    let mut ids = IdGen::default();
    let ours = is_ours(root);
    let mut song = Song::new(count, ours);
    let mut staves = 0;
    let mut read = Vec::with_capacity(parts.len());
    for (id, measures) in &parts {
        let mut data = part::read(measures, &mut song, &mut report)?;
        staves += data.strings.len();
        if staves.saturating_mul(count) > MAX_BARS {
            return Err(damaged("it has too many bars"));
        }
        // A part that ends early is silent.
        let last = data.measures.last();
        let silent = part::PartMeasure {
            clefs: last.map(|m| m.clefs.clone()).unwrap_or_default(),
            octaves: last.map_or(0, |m| m.octaves),
            ..Default::default()
        };
        data.measures.resize(count, silent);
        read.push((*id, data));
    }
    let bars = song.bars(&mut ids);
    let list = child(root, "part-list");
    let mut tracks = Vec::with_capacity(read.len());
    for (id, data) in read {
        let info = list
            .and_then(|list| children(list, "score-part").find(|p| p.attribute("id") == Some(id)));
        let info = Info::read(info);
        tracks.push(track(
            info,
            data,
            tracks.len(),
            &bars,
            ours,
            &mut ids,
            &mut report,
        ));
    }
    let mut score = Score {
        meta: song_info(root),
        master_bars: bars.master,
        sections: bars.sections,
        tempo_changes: bars.tempo,
        tracks,
        ..Score::default()
    };
    let length = bars.lengths.first().copied().unwrap_or(Rational::ZERO);
    if score.is_pickup(0) && score.bar_length(0) != length {
        // Nothing in it says how long it is (it is silent): the time signature does.
        if let Some(first) = score.master_bars.first_mut()
            && let Some(own) = signature(length, first.time_signature)
        {
            first.time_signature = own;
        }
    }
    Ok(Import { score, report })
}

/// The parts with their measures, whichever way round the file has them.
fn parts<'a>(root: Node<'a>) -> Result<Vec<(&'a str, Vec<Node<'a>>)>> {
    let id = |part: Node<'a>| part.attribute("id").unwrap_or_default();
    match root.tag_name().name() {
        "score-partwise" => Ok(children(root, "part")
            .map(|part| (id(part), children(part, "measure").collect()))
            .collect()),
        "score-timewise" => {
            let mut found: Vec<(&str, Vec<Node>)> = Vec::new();
            let mut places: HashMap<&str, usize> = HashMap::new();
            for (index, measure) in children(root, "measure").enumerate() {
                for part in children(measure, "part") {
                    let place = *places.entry(id(part)).or_insert(found.len());
                    if place == found.len() {
                        found.push((id(part), Vec::new()));
                    }
                    if let Some((_, measures)) = found.get_mut(place)
                        && measures.len() == index
                    {
                        measures.push(part);
                    }
                }
            }
            Ok(found)
        }
        _ => Err(crate::Error::NotMusicXml),
    }
}

/// Whether Taktloft wrote the file: some of what it says is then more exact than the format.
fn is_ours(root: Node) -> bool {
    let encoding = child(root, "identification").and_then(|i| child(i, "encoding"));
    encoding.is_some_and(|e| children(e, "software").any(|s| content(s) == "Taktloft"))
}

fn song_info(root: Node) -> Meta {
    let mut song = Meta {
        title: child(root, "work")
            .map_or("", |w| text(w, "work-title"))
            .to_string(),
        ..Meta::default()
    };
    let movement = text(root, "movement-title");
    if song.title.is_empty() {
        song.title = movement.to_string();
    } else if movement != song.title {
        song.subtitle = movement.to_string();
    }
    let Some(identification) = child(root, "identification") else {
        return song;
    };
    for creator in children(identification, "creator") {
        let field = match creator.attribute("type") {
            Some("lyricist" | "poet") => &mut song.words,
            Some("artist" | "performer") => &mut song.artist,
            Some("transcriber" | "arranger") => &mut song.tabber,
            _ => &mut song.music,
        };
        if !field.is_empty() {
            field.push_str(", ");
        }
        field.push_str(content(creator));
    }
    let rights: Vec<&str> = children(identification, "rights").map(content).collect();
    song.copyright = rights.join(" ").trim().to_string();
    if let Some(fields) = child(identification, "miscellaneous") {
        for field in children(fields, "miscellaneous-field") {
            let value = content(field).to_string();
            let place = FIELDS
                .iter()
                .position(|f| Some(*f) == field.attribute("name"));
            match place {
                Some(0) => song.subtitle = value,
                Some(1) => song.album = value,
                Some(2) => song.instructions = value,
                Some(3) => song.notices = value,
                _ => {}
            }
        }
    }
    song
}

// ---- The instruments ------------------------------------------------------------------------

/// What the part list says about a part.
#[derive(Default)]
struct Info {
    name: String,
    short: String,
    program: Option<u8>,
    bank: u8,
    volume: Option<f32>,
    pan: Option<f32>,
    drums: bool,
    /// The MIDI notes of drum sounds by their `id`, and their names.
    sounds: HashMap<String, u8>,
    names: HashMap<String, String>,
}

/// A program for the sounds and names that say what an instrument is.
fn program_of(name: &str) -> Option<u8> {
    let name = name.to_lowercase();
    let known = [
        ("bass guitar", 33),
        ("electric bass", 33),
        ("e-bass", 33),
        ("pluck.bass", 33),
        ("ukulele", 24),
        ("guitar.electric", 27),
        ("electric guitar", 27),
        ("e-gitarre", 27),
        ("distort", 30),
        ("overdrive", 29),
        ("nylon", 24),
        ("classical guitar", 24),
        ("guitar", 25),
        ("gitarre", 25),
        ("banjo", 105),
        ("contrabass", 43),
        ("double bass", 43),
        ("violin", 40),
        ("viola", 41),
        ("cello", 42),
        ("flute", 73),
        ("clarinet", 71),
        ("trumpet", 56),
        ("trombone", 57),
        ("saxophone", 65),
        ("voice", 52),
        ("vocal", 52),
        ("soprano", 52),
        ("tenor", 52),
        ("choir", 52),
        ("organ", 19),
        ("strings", 48),
    ];
    known
        .iter()
        .find(|(word, _)| name.contains(word))
        .map(|(_, program)| *program)
}

impl Info {
    fn read(part: Option<Node>) -> Info {
        let Some(part) = part else {
            return Info::default();
        };
        let mut info = Info {
            name: model::one_line(text(part, "part-name")),
            short: model::one_line(text(part, "part-abbreviation")),
            ..Info::default()
        };
        let mut guess = None;
        for instrument in children(part, "score-instrument") {
            let id = instrument.attribute("id").unwrap_or_default().to_string();
            let name = text(instrument, "instrument-name");
            let guessed = program_of(text(instrument, "instrument-sound"));
            guess = guess.or(guessed).or_else(|| program_of(name));
            info.names.insert(id, name.to_string());
        }
        guess = guess.or_else(|| program_of(&info.name));
        for midi in children(part, "midi-instrument") {
            let one_less = |name| number::<u16>(midi, name).map(|n| n.saturating_sub(1).min(127));
            info.drums |= number::<u8>(midi, "midi-channel") == Some(10);
            info.program = info.program.or(one_less("midi-program").map(|p| p as u8));
            if let Some(bank) = one_less("midi-bank") {
                info.bank = bank as u8;
            }
            let of = |name| number::<f32>(midi, name).filter(|v| v.is_finite());
            info.volume = info
                .volume
                .or(of("volume").map(|v| v.clamp(0.0, 100.0) / 100.0));
            // Behind the listener is still to one side.
            let side = |pan: f32| {
                if pan.abs() > 90.0 {
                    pan.signum() * (180.0 - pan.abs())
                } else {
                    pan
                }
            };
            info.pan = info
                .pan
                .or(of("pan").map(|p| (side(p.clamp(-180.0, 180.0)) / 90.0).clamp(-1.0, 1.0)));
            if let (Some(id), Some(note)) = (midi.attribute("id"), one_less("midi-unpitched")) {
                info.sounds.insert(id.to_string(), note as u8);
            }
        }
        info.program = info.program.or(guess);
        info
    }
}

fn track(
    info: Info,
    mut data: PartData,
    index: usize,
    bars: &Bars,
    ours: bool,
    ids: &mut IdGen,
    report: &mut ImportReport,
) -> Track {
    let sounds = || {
        let events = data
            .measures
            .iter()
            .flat_map(|m| m.voices.values().flatten());
        events.flat_map(|e| &e.notes).map(|n| &n.sound)
    };
    let unpitched = sounds().any(|s| matches!(s, Sound::Drum { .. }));
    let pitched = sounds().any(|s| matches!(s, Sound::Pitch(_)));
    let percussion = !pitched
        && data
            .measures
            .iter()
            .any(|m| m.clefs.iter().any(|(c, _)| *c == Clef::Neutral));
    let drums = unpitched || percussion || (info.drums && !pitched);
    let pitches = || {
        sounds().filter_map(|s| match s {
            Sound::Pitch(midi) => Some((*midi).clamp(0, 127) as u8),
            Sound::Drum { .. } => None,
        })
    };
    let (lowest, highest) = (pitches().min().unwrap_or(60), pitches().max().unwrap_or(60));
    let has_tab = data.strings.iter().any(|s| s.tab);
    let places = data
        .measures
        .iter()
        .flat_map(|m| m.voices.values().flatten())
        .flat_map(|e| &e.notes)
        .any(|n| n.marks.place.is_some());
    let has_tuning = data.strings.iter().any(|s| !s.tuning.is_empty());
    let low = lowest < 36 && highest < 72;
    let stringed = has_tab || places || has_tuning;
    let program = info.program.unwrap_or(match () {
        _ if drums => 0,
        _ if stringed && low => 33,
        _ if stringed => 25,
        _ => 0,
    });
    let (lanes, slash_staff) = lanes(&mut data);
    let usual = tuning_for(program, lowest, highest);
    let fretted = !drums && (stringed || (lanes.len() == 1 && usual.is_some() && !ours));
    let kind = match () {
        _ if drums => InstrumentKind::Drums,
        _ if fretted => InstrumentKind::Fretted,
        _ => InstrumentKind::Pitched,
    };
    let standard = lanes.iter().any(|l| l.standard);
    let slashes = lanes.iter().any(|l| l.slashes);
    let mut notation = match () {
        // Slashes instead of the notes, not above them.
        _ if slashes && (!has_tab || drums) => Notation {
            standard: false,
            tab: false,
            slash: true,
        },
        _ if !fretted => Notation::default(),
        _ if has_tab && !standard => Notation::TAB_ONLY,
        // Whoever gives the tuning but no tab wants none.
        _ if !has_tab && has_tuning => Notation::STANDARD_ONLY,
        _ => Notation::default(),
    };
    notation.slash |= slash_staff || slashes;
    let entry = instruments::entries().nth(program.into());
    let entry = entry
        .filter(|_| !drums)
        .unwrap_or_else(instruments::Entry::drum_kit);
    let id = ids.next_id();
    let instrument = Instrument {
        kind,
        gp_type: entry.gp_type().to_string(),
        midi_program: if drums { 0 } else { program },
        midi_bank: if drums { program } else { info.bank },
        drum_pieces: Vec::new(),
        pickup: None,
        gp_sound: GpSound {
            mixer_volume: info.volume,
            mixer_pan: info.pan,
            ..GpSound::default()
        },
    };
    let plan = StaffPlan {
        kind,
        octave_up: instrument.written_octave_up(),
        usual: usual.unwrap_or_else(|| {
            let bass = low || (32..=39).contains(&program);
            if bass {
                instruments::BASS.to_vec()
            } else {
                instruments::GUITAR.to_vec()
            }
        }),
        bass: (32..=39).contains(&program),
        ours,
    };
    let mut kit = Kit::new(info.sounds, info.names);
    let mut staves = build(&data, &lanes, &plan, bars, &mut kit, ids, report);
    let mut moves: Vec<(usize, Rational, bool)> = Vec::new();
    for (index, measure) in data.measures.iter_mut().enumerate() {
        measure.pedal.sort_by_key(|(at, _)| *at);
        moves.extend(measure.pedal.iter().map(|&(at, down)| (index, at, down)));
    }
    if instrument.has_pedal() {
        let lost = model::write_pedal(&mut staves, &bars.lengths, moves);
        report.add_many(ImportIssue::Pedal, lost);
    } else {
        report.add_many(ImportIssue::Pedal, moves.len());
        // Those of a guitarist's left hand mean something else.
        let bars = staves.iter_mut().flat_map(|staff| &mut staff.bars);
        let beats = bars
            .flat_map(|bar| &mut bar.voices)
            .flat_map(|v| &mut v.beats);
        for note in beats.flat_map(|beat| &mut beat.notes) {
            let fingers = usize::from(note.effects.finger.take().is_some());
            report.add_many(ImportIssue::Fingering, fingers);
        }
    }
    let colors = instruments::TRACK_COLORS;
    Track {
        id,
        name: if info.name.is_empty() {
            format!("Track {}", index + 1)
        } else {
            info.name
        },
        short_name: info.short,
        color: colors
            .get(index % colors.len())
            .copied()
            .unwrap_or_default(),
        instrument: Instrument {
            drum_pieces: if drums { kit.pieces } else { Vec::new() },
            ..instrument
        },
        staves,
        drum_lanes: None,
        notation,
        humanize: Default::default(),
    }
}

/// Which staves of the file are a staff of the track: a tab staff with the notes of the staff
/// above it is that staff's tab. Also whether the track has a staff of slashes besides: one with
/// the notes of the staff below it.
fn lanes(data: &mut PartData) -> (Vec<Lane>, bool) {
    let mut lanes: Vec<Lane> = Vec::new();
    let mut slash_staff = false;
    let strings: Vec<Strings> = data.strings.clone();
    for (index, strings) in strings.iter().enumerate() {
        let slashes = crate::staves::all_slashes(data, index);
        if slashes
            && index + 1 < data.strings.len()
            && !crate::staves::all_slashes(data, index + 1)
            && crate::staves::same_notes(data, index + 1, index)
        {
            slash_staff = true;
            continue;
        }
        if strings.tab
            && let Some(above) = lanes.last_mut()
            && above.tab.is_none()
            && above.standard
            && crate::staves::same_notes(data, above.staff, index)
        {
            above.tab = Some(index);
            continue;
        }
        lanes.push(Lane {
            staff: index,
            tab: None,
            standard: !strings.tab,
            slashes,
        });
    }
    (lanes, slash_staff)
}
