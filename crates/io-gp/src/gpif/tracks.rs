// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading tracks, staff properties, chords and drum pieces.

use super::drums;
use super::track_sound::{ChannelStrip, read_channel_strip, read_gp6_sound, read_sound};
use super::xml::{
    bad_number, child_named, child_text, elements, gpif_id, id_list, missing, parse, parse_attr,
    text,
};
use super::{Importer, Result, StaffProperties};
use crate::sound;
use model::{
    ChannelMix, Chord, ChordDiagram, DrumPiece, Finger, GpSound, Id, Instrument, InstrumentKind,
    Staff, Track,
};
use roxmltree::Node;
use std::collections::HashMap;

/// Puts the tracks in the order of the master track's list. Tracks the list doesn't mention
/// keep their file order after the listed ones.
pub(super) fn order_tracks(
    mut tracks: Vec<(i64, Track)>,
    order: &[i64],
) -> Result<Vec<(i64, Track)>> {
    let mut ordered = Vec::with_capacity(tracks.len());
    for &id in order {
        if id < 0 {
            continue;
        }
        let index = tracks
            .iter()
            .position(|(gpif, _)| *gpif == id)
            .ok_or_else(|| missing("master track", -1, "track", id))?;
        ordered.push(tracks.remove(index));
    }
    ordered.append(&mut tracks);
    Ok(ordered)
}

/// How the path of a sound begins that is only a General MIDI program.
pub(crate) const GENERAL_MIDI: &str = "Midi/";

/// The barres of a diagram: the frets that one finger holds on more than one string.
pub(crate) fn barres(frets: &[Option<u8>], fingers: &[Option<Finger>]) -> Vec<u8> {
    let mut barres = Vec::new();
    let mut seen = Vec::new();
    for (&fret, &finger) in frets.iter().zip(fingers) {
        let (Some(fret @ 1..), Some(finger)) = (fret, finger) else {
            continue;
        };
        if !seen.contains(&(finger, fret)) {
            seen.push((finger, fret));
        } else if !barres.contains(&fret) {
            barres.push(fret);
        }
    }
    barres
}

/// A chord of a `ChordCollection` (name only) or a `DiagramCollection` (name and fretboard).
/// Frets are given relative to `baseFret`, string 0 being the lowest; a string without an
/// entry is not played. Two positions of one finger on the same fret are a barre.
fn read_chord_item(item: Node) -> Result<Chord> {
    let mut chord = Chord {
        id: Id {
            origin: 0,
            counter: 0,
        },
        name: item.attribute("name").unwrap_or_default().to_string(),
        diagram: ChordDiagram::default(),
        show_diagram: false,
    };
    let Some(diagram) = child_named(item, "Diagram") else {
        return Ok(chord);
    };
    let strings: usize = parse_attr(diagram, "stringCount")?.unwrap_or(6);
    let base: u8 = parse_attr(diagram, "baseFret")?.unwrap_or(0);
    let absolute = |fret: u32| -> u8 {
        if fret == 0 {
            0
        } else {
            u8::try_from(u32::from(base).saturating_add(fret)).unwrap_or(u8::MAX)
        }
    };
    let strings = strings.min(16);
    let mut frets = vec![None; strings];
    for fret in elements(diagram).filter(|f| f.has_tag_name("Fret")) {
        let string: usize = parse_attr(fret, "string")?.unwrap_or(usize::MAX);
        let value: u32 = parse_attr(fret, "fret")?.unwrap_or(0);
        if let Some(slot) = frets.get_mut(string) {
            *slot = Some(absolute(value));
        }
    }
    let mut fingers = vec![None; strings];
    if let Some(fingering) = child_named(diagram, "Fingering") {
        for position in elements(fingering).filter(|p| p.has_tag_name("Position")) {
            let finger = match position.attribute("finger") {
                Some("Thumb") => Finger::Thumb,
                Some("Index") => Finger::Index,
                Some("Middle") => Finger::Middle,
                Some("Ring") => Finger::Ring,
                Some("Pinky") => Finger::Pinky,
                _ => continue,
            };
            let string: usize = parse_attr(position, "string")?.unwrap_or(usize::MAX);
            if let Some(slot) = fingers.get_mut(string) {
                *slot = Some(finger);
            }
        }
    }
    let barres = barres(&frets, &fingers);
    if fingers.iter().all(Option::is_none) {
        fingers.clear();
    }
    chord.diagram = ChordDiagram {
        first_fret: base.saturating_add(1),
        frets,
        fingers,
        barres,
    };
    let shown = diagram
        .children()
        .filter(|p| p.has_tag_name("Property"))
        .find(|p| p.attribute("name") == Some("ShowDiagram"))
        .is_none_or(|p| p.attribute("value") == Some("true"));
    chord.show_diagram = shown && chord.diagram.has_shape();
    Ok(chord)
}

/// The drum pieces of a kit: all articulations of all elements, in file order. Notes refer to
/// them by index (`<InstrumentArticulation>`).
fn read_drum_pieces(elements_node: Node) -> Result<Vec<DrumPiece>> {
    let mut pieces = Vec::new();
    for element in elements(elements_node) {
        let Some(articulations) = child_named(element, "Articulations") else {
            continue;
        };
        for articulation in elements(articulations) {
            pieces.push(DrumPiece {
                name: child_text(articulation, "Name")
                    .unwrap_or_default()
                    .to_string(),
                staff_line: parse(child_text(articulation, "StaffLine").unwrap_or("0"))?,
                midi_note: parse(child_text(articulation, "OutputMidiNumber").unwrap_or("0"))?,
            });
        }
    }
    Ok(pieces)
}

impl Importer {
    pub(super) fn read_track(&mut self, node: Node) -> Result<Track> {
        let mut track = Track {
            drum_lanes: None,
            notation: Default::default(),
            humanize: Default::default(),
            id: self.ids.next_id(),
            name: String::new(),
            short_name: String::new(),
            color: [128, 128, 128],
            instrument: Instrument {
                kind: InstrumentKind::Pitched,
                gp_type: String::new(),
                midi_program: 0,
                midi_bank: 0,
                drum_pieces: Vec::new(),
                pickup: None,
                gp_sound: GpSound::default(),
            },
            staves: Vec::new(),
        };
        // Older files keep tuning and capo on the track instead of the staff.
        let mut track_tuning = Vec::new();
        let mut track_capo = 0;
        let mut track_chords = Vec::new();
        let mut percussion = false;
        let mut mixer = ChannelStrip::default();
        let mut mixer_state = None;
        let mut lyric_lines = Vec::new();
        // Semitones between written and sounding pitch, from <Transpose> and <PartSounding>.
        let mut transpositions = Vec::new();
        for child in elements(node) {
            match child.tag_name().name() {
                "Lyrics" => {
                    // Five lines, each with its text and the bar it starts in (0-based).
                    for (line, node) in elements(child)
                        .filter(|l| l.has_tag_name("Line"))
                        .take(model::MAX_LYRIC_LINES)
                        .enumerate()
                    {
                        let text = child_text(node, "Text").unwrap_or_default();
                        let start = child_text(node, "Offset")
                            .and_then(|offset| offset.trim().parse().ok())
                            .unwrap_or(0);
                        if !text.trim().is_empty() {
                            lyric_lines.push((line, start, text.to_string()));
                        }
                    }
                }
                "Name" => track.name = text(child).to_string(),
                "ShortName" => track.short_name = text(child).to_string(),
                "Color" => {
                    let rgb = id_list(text(child))?;
                    if let [r, g, b] = rgb[..] {
                        track.color = [r as u8, g as u8, b as u8];
                    }
                }
                "InstrumentSet" => {
                    track.instrument.gp_type =
                        child_text(child, "Type").unwrap_or_default().to_string();
                    if let Some(set) = child_named(child, "Elements") {
                        track.instrument.drum_pieces = read_drum_pieces(set)?;
                    }
                }
                // Guitar Pro 6: the instrument by name, and its General MIDI sound.
                "Instrument" => {
                    track.instrument.gp_type =
                        child.attribute("ref").unwrap_or_default().to_string();
                }
                "GeneralMidi" => {
                    percussion = child.attribute("table") == Some("Percussion");
                    if let Some(program) = child_text(child, "Program") {
                        track.instrument.midi_program = parse(program)?;
                    }
                }
                // Guitar Pro 7 and 8: the track's sounds (several when it changes sound
                // during the song; the first is the one it starts with).
                "Sounds" => {
                    let mut sounds = elements(child).filter(|s| s.has_tag_name("Sound"));
                    if let Some(sound) = sounds.next() {
                        if let Some(program) =
                            child_named(sound, "MIDI").and_then(|midi| child_text(midi, "Program"))
                        {
                            track.instrument.midi_program = parse(program)?;
                        }
                        // Taktloft writes the SoundFont's bank with a sound of General MIDI
                        // (export/track.rs); what the number means in others isn't known (#487).
                        let general = child_text(sound, "Path")
                            .is_some_and(|path| path.starts_with(GENERAL_MIDI));
                        if let Some(bank) = child_named(sound, "MIDI")
                            .and_then(|midi| child_text(midi, "MSB"))
                            .filter(|_| general)
                        {
                            track.instrument.midi_bank = parse::<u8>(bank)?.min(127);
                        }
                        track.instrument.gp_sound = read_sound(sound);
                    }
                    if sounds.next().is_some() {
                        self.skip("Track/Sounds (sound changes)".to_string());
                    }
                }
                // Guitar Pro 6 keeps the sound here; Guitar Pro 7 only its mixer settings.
                "RSE" => {
                    if let Some(sound) = read_gp6_sound(child)? {
                        track.instrument.gp_sound = sound;
                    }
                    if let Some(strip) = child_named(child, "ChannelStrip") {
                        mixer = read_channel_strip(strip);
                    }
                }
                "Properties" => {
                    let props = self.read_staff_properties(child)?;
                    (track_tuning, track_capo, track_chords) =
                        (props.tuning, props.capo, props.chords);
                }
                "Staves" => {
                    for staff in elements(child).filter(|s| s.has_tag_name("Staff")) {
                        let props = match child_named(staff, "Properties") {
                            Some(properties) => self.read_staff_properties(properties)?,
                            None => StaffProperties::default(),
                        };
                        let id = self.ids.next_id();
                        let (chords, numbers) = self.chords_with_ids(props.chords);
                        self.chord_maps.insert(id, numbers);
                        track.staves.push(Staff {
                            id,
                            tuning: props.tuning,
                            capo_fret: props.capo,
                            bars: Vec::new(),
                            regions: Vec::new(),
                            chords,
                        });
                    }
                }
                // The sounds the track switches to during the song. The sound at the start is
                // the first of <Sounds>, read above.
                "Automations" => {
                    for automation in elements(child).filter(|a| a.has_tag_name("Automation")) {
                        let kind = child_text(automation, "Type").unwrap_or_default();
                        let at_start = child_text(automation, "Bar").unwrap_or("0").trim() == "0"
                            && child_text(automation, "Position").unwrap_or("0").trim() == "0";
                        match kind {
                            "Sound" if at_start => {}
                            "Sound" => self.skip("Track/Sounds (sound changes)".to_string()),
                            other => self.skip(format!("Track/Automation {other}")),
                        }
                    }
                }
                "Transpose" => {
                    let number =
                        |tag| -> Result<i32> { parse(child_text(child, tag).unwrap_or("0")) };
                    transpositions.push(number("Chromatic")? + 12 * number("Octave")?);
                }
                "PartSounding" => {
                    let pitch = child_text(child, "TranspositionPitch").unwrap_or("0");
                    transpositions.push(parse(pitch)?);
                }
                // Playing style, palm-mute amount and accentuation for Guitar Pro's sound
                // engine (S5, #227): only reported when they differ from the default.
                "PlayingStyle" | "PalmMute" | "AutoAccentuation" => {
                    let value = text(child).trim();
                    if !matches!(value, "" | "Default" | "0") {
                        self.skip(format!("Track/{}", child.tag_name().name()));
                    }
                }
                "PlaybackState" => match text(child) {
                    "Mute" => mixer_state = Some((true, false)),
                    "Solo" => mixer_state = Some((false, true)),
                    _ => {}
                },
                // Guitar Pro's own layout, sound engine and MIDI routing.
                "MIDISettings"
                | "SystemsDefautLayout"
                | "SystemsLayout"
                | "IconId"
                | "AudioEngineState"
                | "ForcedSound"
                | "MidiConnection"
                | "UseOneChannelPerString" => {}
                other => self.skip(format!("Track/{other}")),
            }
        }
        if track.staves.is_empty() {
            track.staves.push(Staff {
                id: self.ids.next_id(),
                tuning: Vec::new(),
                capo_fret: 0,
                bars: Vec::new(),
                regions: Vec::new(),
                chords: Vec::new(),
            });
        }
        if !lyric_lines.is_empty() {
            self.track_lyrics.insert(track.staves[0].id, lyric_lines);
        }
        for staff in &mut track.staves {
            if staff.tuning.is_empty() && !track_tuning.is_empty() {
                staff.tuning = track_tuning.clone();
                staff.capo_fret = track_capo;
            }
            // Chords kept on the track belong to every staff that has none of its own.
            if staff.chords.is_empty() && !track_chords.is_empty() {
                let (chords, numbers) = self.chords_with_ids(track_chords.clone());
                staff.chords = chords;
                self.chord_maps.insert(staff.id, numbers);
            }
        }
        track.instrument.kind = if track.instrument.gp_type == "drumKit" || percussion {
            InstrumentKind::Drums
        } else if track.staves.iter().any(|s| !s.tuning.is_empty()) {
            InstrumentKind::Fretted
        } else {
            InstrumentKind::Pitched
        };
        // Guitars and basses sound an octave below their written notes, which the layout
        // already assumes; any other transposition is a transposing instrument (N13, #212).
        let expected = if track.instrument.written_octave_up() {
            -12
        } else {
            0
        };
        if transpositions.iter().any(|&t| t != expected) {
            self.skip("Track/Transpose (transposing instrument)".to_string());
        }
        track.instrument.gp_sound.mixer_volume = mixer.volume;
        track.instrument.gp_sound.mixer_pan = mixer.pan;
        if let Some((mute, solo)) = mixer_state {
            let channel = ChannelMix {
                volume_db: mixer.volume.map_or(0.0, model::db_from_gp_fader),
                pan: mixer.pan.unwrap_or(0.0),
                mute,
                solo,
            };
            self.channels.push((Some(track.id), channel));
        }
        self.strips.insert(track.id, mixer);
        let general = track.instrument.gp_sound.category.starts_with(GENERAL_MIDI);
        if track.instrument.kind == InstrumentKind::Drums && general {
            // The kit is the program; the bank is always the drums'.
            track.instrument.midi_bank = std::mem::take(&mut track.instrument.midi_program);
        }
        if track.instrument.kind != InstrumentKind::Drums {
            track.instrument.drum_pieces.clear();
        } else if percussion && track.instrument.drum_pieces.is_empty() {
            // Guitar Pro 6 keeps no kit in the file.
            track.instrument.drum_pieces = drums::kit();
        }
        if track.instrument.kind == InstrumentKind::Fretted {
            let bass = (32..=39).contains(&track.instrument.midi_program)
                || track.instrument.gp_type.to_lowercase().contains("bass");
            track.instrument.pickup = sound::pickup(&track.instrument.gp_sound, bass);
        }
        Ok(track)
    }

    /// Reads tuning and capo from a `<Properties>` element of a staff (or an older track).
    fn read_staff_properties(&mut self, properties: Node) -> Result<StaffProperties> {
        let mut tuning = Vec::new();
        let mut capo = 0;
        let mut chords = Vec::new();
        for property in elements(properties) {
            if !property.has_tag_name("Property") {
                // <Name> holds the staff's name ("Standard" or empty), which Guitar Pro
                // doesn't show anywhere; anything else is reported.
                if !property.has_tag_name("Name") {
                    self.skip(format!("Staff/{}", property.tag_name().name()));
                }
                continue;
            }
            match property.attribute("name").unwrap_or_default() {
                "Tuning" => {
                    // Drum kits carry a dummy tuning marked <Flat/>... and all zeros.
                    let pitches = id_list(child_text(property, "Pitches").unwrap_or_default())?;
                    // An instrument that isn't stringed: Taktloft writes its notes with strings
                    // for Guitar Pro (export/tracks.rs), which has no others.
                    let stringed = child_text(property, "Instrument") != Some("Undefined");
                    if stringed && pitches.iter().any(|&p| p != 0) {
                        tuning = pitches
                            .into_iter()
                            .map(|p| u8::try_from(p).map_err(|_| bad_number(&p.to_string())))
                            .collect::<Result<_>>()?;
                    }
                }
                "CapoFret" => capo = parse(child_text(property, "Fret").unwrap_or("0"))?,
                // The chords of the staff: names only, or with a diagram. Both lists number
                // their items; a beat refers to a number of either.
                "ChordCollection" | "DiagramCollection" => {
                    if let Some(items) = child_named(property, "Items") {
                        for item in elements(items).filter(|i| i.has_tag_name("Item")) {
                            let number = gpif_id(item)?;
                            let chord = read_chord_item(item)?;
                            chords.retain(|(known, _): &(i64, Chord)| *known != number);
                            chords.push((number, chord));
                        }
                    }
                }
                "PartialCapoFret" => {
                    if child_text(property, "Fret").is_some_and(|f| f != "0") {
                        self.skip("Staff/Property PartialCapoFret".to_string());
                    }
                }
                // Guitar Pro's chord editor state, fret count of the fretboard view, and the
                // partial capo strings (only meaningful with a partial capo).
                "ChordWorkingSet"
                | "DiagramWorkingSet"
                | "FretCount"
                | "PartialCapoStringFlags"
                | "TuningFlat" => {}
                other => self.skip(format!("Staff/Property {other}")),
            }
        }
        Ok(StaffProperties {
            tuning,
            capo,
            chords,
        })
    }

    /// Gives chords read from a file their IDs; also returns the file's numbers → IDs.
    fn chords_with_ids(&mut self, chords: Vec<(i64, Chord)>) -> (Vec<Chord>, HashMap<i64, Id>) {
        let mut numbers = HashMap::new();
        let mut out = Vec::with_capacity(chords.len());
        for (number, mut chord) in chords {
            chord.id = self.ids.next_id();
            numbers.insert(number, chord.id);
            out.push(chord);
        }
        out.sort_by_key(|chord| chord.id);
        (out, numbers)
    }
}
