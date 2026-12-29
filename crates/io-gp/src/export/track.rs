// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A track without its notes: name, instrument, sound, mixer, lyrics, tuning and chords.

use std::fmt::Display;

use model::{Chord, DrumPiece, Finger, Instrument, InstrumentKind, MAX_LYRIC_LINES, Staff, Track};

use super::fit::Fitted;
use super::song::{Automation, automation, list};
use super::xml::Xml;
use super::{drums, instruments};
use crate::gpif::track_sound::{ChannelStrip, StripPoint};
use crate::gpif::tracks::GENERAL_MIDI;

pub(super) fn write_track(xml: &mut Xml, fitted: &Fitted, track: &Track, index: usize) {
    let instrument = &track.instrument;
    xml.start("Track", &[("id", &index)]);
    xml.text("Name", &track.name);
    xml.text("ShortName", &track.short_name);
    xml.leaf("Color", list(track.color));
    xml.leaf("SystemsDefautLayout", 4);
    let systems = fitted.score.master_bars.len().div_ceil(4);
    xml.leaf("SystemsLayout", list(vec![4; systems]));
    xml.leaf("PalmMute", 0);
    xml.leaf("AutoAccentuation", 0);
    xml.leaf("PlayingStyle", "Default");
    xml.empty("UseOneChannelPerString", &[]);
    let (set, icon) = instruments::set_and_icon(instrument);
    xml.leaf("IconId", icon);
    write_instrument_set(xml, instrument, &set);
    xml.node("Transpose", &[], |xml| {
        xml.leaf("Chromatic", 0);
        xml.leaf(
            "Octave",
            if instrument.written_octave_up() {
                -1
            } else {
                0
            },
        );
    });
    if let Some(strip) = fitted.strips.get(&track.id) {
        xml.node("RSE", &[], |xml| write_strip(xml, strip));
    }
    xml.leaf("ForcedSound", -1);
    let sound = &instrument.gp_sound;
    xml.node("Sounds", &[], |xml| write_sound(xml, instrument));
    // Two channels for a track; the tenth and the one before it are for drums.
    let drums = instrument.kind == InstrumentKind::Drums;
    let (port, pair) = (index / 7, index % 7);
    let first = if drums {
        9
    } else {
        2 * pair + 2 * usize::from(pair > 3)
    };
    xml.node("MidiConnection", &[], |xml| {
        xml.leaf("Port", if drums { 0 } else { port });
        xml.leaf("PrimaryChannel", first);
        xml.leaf("SecondaryChannel", if drums { 9 } else { first + 1 });
        xml.leaf("ForeOneChannelPerString", false);
    });
    let channel = fitted.score.mixer.channel(Some(track.id));
    let state = match channel {
        Some(channel) if channel.mute => "Mute",
        // Only tracks that are muted or solo have one here.
        Some(_) => "Solo",
        None => "Default",
    };
    xml.leaf("PlaybackState", state);
    let engine = if sound.soundbank.is_empty() {
        "MIDI"
    } else {
        "RSE"
    };
    xml.leaf("AudioEngineState", engine);
    write_lyrics(xml, track);
    xml.node("Staves", &[], |xml| {
        for staff in &track.staves {
            let stringed = fitted.stringed.get(&staff.id);
            let tuning = stringed.map_or(&staff.tuning, |s| &s.tuning);
            write_staff(xml, track, staff, tuning);
        }
    });
    xml.node("Automations", &[], |xml| {
        let start = Automation {
            kind: "Sound",
            linear: false,
            bar: 0,
            position: 0.0,
            visible: true,
        };
        automation(xml, &start, |xml| {
            let value = format!("{};{};{ROLE}", sound.category, sound.name);
            xml.text("Value", &value);
        });
    });
    xml.end();
}

/// Whose sound it is: the song's, not one of the program's own.
const ROLE: &str = "User";

fn write_instrument_set(xml: &mut Xml, instrument: &Instrument, name: &str) {
    xml.node("InstrumentSet", &[], |xml| {
        xml.leaf("Name", name);
        xml.leaf("Type", &instrument.gp_type);
        xml.leaf("LineCount", 5);
        xml.node("Elements", &[], |xml| {
            if instrument.kind == InstrumentKind::Drums {
                write_kit(xml, &instrument.drum_pieces);
                return;
            }
            xml.node("Element", &[], |xml| {
                xml.leaf("Name", "Pitched");
                xml.leaf("Type", "pitched");
                xml.leaf("SoundbankName", "");
                xml.node("Articulations", &[], |xml| {
                    xml.node("Articulation", &[], |xml| {
                        xml.leaf("Name", "");
                        xml.leaf("StaffLine", 0);
                        let heads = "noteheadBlack noteheadHalf noteheadWhole";
                        xml.leaf("Noteheads", heads);
                        xml.leaf("TechniquePlacement", "outside");
                        xml.leaf("TechniqueSymbol", "");
                        xml.leaf("InputMidiNumbers", "");
                        xml.leaf("OutputRSESound", "");
                        xml.leaf("OutputMidiNumber", 0);
                    });
                });
            });
        });
    });
}

/// The pieces in their order, which the notes count them by; pieces of one drum that follow
/// each other are together.
fn write_kit(xml: &mut Xml, pieces: &[DrumPiece]) {
    let mut open = None;
    for piece in pieces {
        let (element, articulation) = drums::find(piece);
        if open != Some(element.name) {
            if open.is_some() {
                xml.end();
                xml.end();
            }
            xml.start("Element", &[]);
            xml.leaf("Name", element.name);
            xml.leaf("Type", element.kind);
            xml.leaf("SoundbankName", element.soundbank);
            xml.start("Articulations", &[]);
            open = Some(element.name);
        }
        xml.node("Articulation", &[], |xml| {
            xml.text("Name", &piece.name);
            xml.leaf("StaffLine", piece.staff_line);
            xml.leaf("Noteheads", articulation.heads());
            xml.leaf("TechniquePlacement", articulation.placement());
            xml.leaf("TechniqueSymbol", articulation.symbol());
            xml.leaf("InputMidiNumbers", articulation.input());
            xml.leaf("OutputRSESound", articulation.sound());
            xml.leaf("OutputMidiNumber", piece.midi_note);
        });
    }
    if open.is_some() {
        xml.end();
        xml.end();
    }
}

fn write_strip(xml: &mut Xml, strip: &ChannelStrip) {
    let volume = strip.volume.unwrap_or(0.8);
    let pan = (strip.pan.unwrap_or(0.0) + 1.0) / 2.0;
    xml.node("ChannelStrip", &[("version", &"E56")], |xml| {
        let settings =
            format!("0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5 0.5 0 0.5 {pan} {volume} 0.5 0.5 0.5");
        xml.leaf("Parameters", settings);
        xml.node("Automations", &[], |xml| {
            let mut lane = |kind, value, linear, changes: &[StripPoint]| {
                let start = StripPoint {
                    bar: 0,
                    position: 0.0,
                    value,
                    linear,
                };
                for point in std::iter::once(&start).chain(changes) {
                    let place = Automation {
                        kind,
                        linear: point.linear,
                        bar: point.bar,
                        position: point.position,
                        visible: false,
                    };
                    automation(xml, &place, |xml| xml.leaf("Value", point.value));
                }
            };
            lane("DSPParam_11", pan, strip.pan_linear, &strip.pan_changes);
            lane(
                "DSPParam_12",
                volume,
                strip.volume_linear,
                &strip.volume_changes,
            );
        });
    });
}

fn write_sound(xml: &mut Xml, instrument: &Instrument) {
    let sound = &instrument.gp_sound;
    let drums = instrument.kind == InstrumentKind::Drums;
    xml.node("Sound", &[], |xml| {
        xml.text("Name", &sound.name);
        xml.text("Label", &sound.name);
        xml.text("Path", &sound.category);
        xml.leaf("Role", ROLE);
        xml.node("MIDI", &[], |xml| {
            // A drum track's bank is always the drums', its kit is the program.
            let general = sound.category.starts_with(GENERAL_MIDI);
            let (bank, program) = if drums && general {
                (0, instrument.midi_bank)
            } else {
                (instrument.midi_bank, instrument.midi_program)
            };
            xml.leaf("LSB", 0);
            xml.leaf("MSB", bank);
            xml.leaf("Program", program);
        });
        if sound.soundbank.is_empty() {
            return;
        }
        xml.node("RSE", &[], |xml| {
            xml.text("SoundbankPatch", &sound.soundbank);
            if let Some(setting) = sound.pickup_setting {
                xml.node("Pickups", &[], |xml| {
                    xml.leaf("OverloudPosition", setting);
                    xml.leaf("Volumes", "1 1");
                    xml.leaf("Tones", "1 1");
                });
            }
            xml.node("EffectChain", &[], |xml| {
                for effect in &sound.effects {
                    xml.node("Effect", &[("id", effect)], |xml| {
                        xml.leaf("Parameters", instruments::effect_settings(effect));
                    });
                }
            });
        });
    });
}

/// The syllables of each line as one text, as they are typed in Guitar Pro. The beats have them
/// too ("dispatched"), and they are what counts.
fn write_lyrics(xml: &mut Xml, track: &Track) {
    let mut lines = vec![String::new(); MAX_LYRIC_LINES];
    let bars = track.staves.iter().take(1).flat_map(|staff| &staff.bars);
    let voices = bars.filter_map(|bar| bar.voices.first());
    for beat in voices.flat_map(|v| &v.beats).filter(|b| b.is_sung()) {
        for (line, text) in lines.iter_mut().enumerate() {
            let syllable = model::lyric_line(&beat.lyrics, line);
            text.push_str(&syllable.replace(' ', "+"));
            if !syllable.ends_with('-') {
                text.push(' ');
            }
        }
    }
    xml.node("Lyrics", &[("dispatched", &true)], |xml| {
        for line in lines {
            xml.node("Line", &[], |xml| {
                xml.text("Text", line.trim_end());
                xml.leaf("Offset", 0);
            });
        }
    });
}

/// What Guitar Pro calls an instrument with this many strings.
pub(super) fn tuning_name(instrument: &Instrument, strings: usize) -> &'static str {
    match (instrument.kind, strings) {
        // No strings: how the import knows the tracks whose strings are made up.
        (InstrumentKind::Drums | InstrumentKind::Pitched, _) => "Undefined",
        (_, 0..=3) => "Shamisen",
        (_, 4 | 5) if instrument.midi_program == 105 => "Banjo",
        (_, 4 | 5) => "Bass",
        _ => "Guitar",
    }
}

fn write_staff(xml: &mut Xml, track: &Track, staff: &Staff, tuning: &[u8]) {
    let drums = track.instrument.kind == InstrumentKind::Drums;
    let tuning = if drums { &[0; 6][..] } else { tuning };
    xml.start("Staff", &[]);
    xml.start("Properties", &[]);
    xml.property("CapoFret", "Fret", staff.capo_fret);
    xml.property("FretCount", "Number", 24);
    xml.property("PartialCapoFret", "Fret", 0);
    xml.property("PartialCapoStringFlags", "Bitset", "0".repeat(tuning.len()));
    xml.node("Property", &[("name", &"Tuning")], |xml| {
        xml.leaf("Pitches", list(tuning));
        xml.empty("Flat", &[]);
        xml.leaf("Instrument", tuning_name(&track.instrument, tuning.len()));
        xml.text("Label", "");
        xml.leaf("LabelVisible", false);
    });
    // The beats name a chord by its number, whichever list it is in.
    let all = || staff.chords.iter().enumerate();
    let named = all().filter(|(_, c)| c.diagram.frets.is_empty()).collect();
    let drawn = all().filter(|(_, c)| !c.diagram.frets.is_empty()).collect();
    for (name, chords) in [
        ("ChordCollection", named),
        ("ChordWorkingSet", Vec::new()),
        ("DiagramCollection", drawn),
        ("DiagramWorkingSet", Vec::new()),
    ] {
        xml.node("Property", &[("name", &name)], |xml| {
            xml.node("Items", &[], |xml| {
                for (index, chord) in chords {
                    write_chord(xml, chord, index);
                }
            });
        });
    }
    xml.end();
    xml.end();
}

fn finger_name(finger: Finger) -> &'static str {
    match finger {
        Finger::Thumb => "Thumb",
        Finger::Index => "Index",
        Finger::Middle => "Middle",
        Finger::Ring => "Ring",
        Finger::Pinky => "Pinky",
    }
}

fn write_chord(xml: &mut Xml, chord: &Chord, index: usize) {
    let diagram = &chord.diagram;
    xml.start("Item", &[("id", &index), ("name", &chord.name)]);
    if !diagram.frets.is_empty() {
        write_diagram(xml, chord);
    }
    xml.node("Chord", &[], |xml| {
        for name in ["KeyNote", "BassNote"] {
            xml.empty(name, &[("step", &"C"), ("accidental", &"Natural")]);
        }
    });
    xml.end();
}

fn write_diagram(xml: &mut Xml, chord: &Chord) {
    let diagram = &chord.diagram;
    let count = diagram.frets.len();
    let base = diagram.first_fret.saturating_sub(1);
    let on_diagram = |fret: u8| {
        if fret == 0 {
            0
        } else {
            fret.saturating_sub(base)
        }
    };
    let frets = diagram.frets.iter().enumerate();
    let frets: Vec<(usize, u8)> = frets
        .filter_map(|(string, fret)| fret.map(|fret| (string, on_diagram(fret))))
        .collect();
    let rows = frets
        .iter()
        .map(|&(_, fret)| fret)
        .max()
        .unwrap_or(0)
        .max(5);
    let states = vec!["1"; usize::from(rows)].join(" ");
    let shape: [(&str, &dyn Display); 4] = [
        ("stringCount", &count),
        ("fretCount", &rows),
        ("baseFret", &base),
        ("barsStates", &states),
    ];
    xml.start("Diagram", &shape);
    for (string, fret) in &frets {
        xml.empty("Fret", &[("string", string), ("fret", fret)]);
    }
    xml.node("Fingering", &[], |xml| {
        for (string, fret) in &frets {
            let finger = diagram.fingers.get(*string).copied().flatten();
            let finger = finger.map_or("None", finger_name);
            xml.empty(
                "Position",
                &[("finger", &finger), ("fret", fret), ("string", string)],
            );
        }
    });
    let shown = chord.show_diagram;
    let fingering = shown && diagram.has_fingering();
    for (name, value) in [
        ("ShowName", true),
        ("ShowDiagram", shown),
        ("ShowFingering", fingering),
    ] {
        xml.empty(
            "Property",
            &[("name", &name), ("type", &"bool"), ("value", &value)],
        );
    }
    xml.end();
}
