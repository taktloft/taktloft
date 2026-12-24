// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The GPIF document: the song's texts, its tempo, the tracks and the bars all of them share.

use std::fmt::Display;

use model::{DirectionJump, DirectionTarget, Fermata, MasterBar, Score, TempoChange, TripletFeel};
use timing::Rational;

use super::fit::{DEFAULT_FERMATA_LENGTH, Fitted, TEMPO_UNITS, position};
use super::music::Music;
use super::track::write_track;
use super::xml::Xml;

/// A place where a value changes, as the file has it for all kinds of values.
pub(super) struct Automation<'a> {
    pub kind: &'a str,
    pub linear: bool,
    pub bar: usize,
    pub position: f64,
    pub visible: bool,
}

pub(super) fn automation(xml: &mut Xml, it: &Automation, value: impl FnOnce(&mut Xml)) {
    xml.node("Automation", &[], |xml| {
        xml.leaf("Type", it.kind);
        xml.leaf("Linear", it.linear);
        xml.leaf("Bar", it.bar);
        xml.leaf("Position", it.position);
        xml.leaf("Visible", it.visible);
        value(xml);
    });
}

/// Numbers with spaces between them.
pub(super) fn list<T: ToString>(items: impl IntoIterator<Item = T>) -> String {
    let items: Vec<String> = items.into_iter().map(|i| i.to_string()).collect();
    items.join(" ")
}

pub(super) fn write(fitted: &Fitted, progress: &mut dyn FnMut(f64) -> bool) -> Option<String> {
    let score = &fitted.score;
    let mut xml = Xml::new();
    xml.start("GPIF", &[]);
    xml.leaf("GPVersion", "8.1.3");
    let revision: [(&str, &dyn Display); 2] = [("required", &12024), ("recommended", &13000)];
    xml.leaf_with("GPRevision", &revision, 13007);
    xml.node("Encoding", &[], |xml| {
        xml.leaf("EncodingDescription", "GP8")
    });
    write_meta(&mut xml, score);
    write_master_track(&mut xml, score);
    xml.node("AudioTracks", &[], |_| {});
    xml.start("Tracks", &[]);
    for (index, track) in score.tracks.iter().enumerate() {
        write_track(&mut xml, fitted, track, index);
    }
    xml.end();
    let staves = score.tracks.iter().map(|t| t.staves.len()).sum::<usize>();
    write_master_bars(&mut xml, score, staves);
    let mut music = Music::new(score);
    let count = score.tracks.len().max(1) as f64;
    for (index, track) in score.tracks.iter().enumerate() {
        if !progress(index as f64 / count) {
            return None;
        }
        for staff in &track.staves {
            music.add(track, staff, fitted.stringed.get(&staff.id));
        }
    }
    music.write(&mut xml);
    Some(xml.finish())
}

fn write_meta(xml: &mut Xml, score: &Score) {
    let meta = &score.meta;
    xml.node("Score", &[], |xml| {
        for (name, text) in [
            ("Title", &meta.title),
            ("SubTitle", &meta.subtitle),
            ("Artist", &meta.artist),
            ("Album", &meta.album),
            ("Words", &meta.words),
            ("Music", &meta.music),
        ] {
            xml.text(name, text);
        }
        // Guitar Pro prints this one if words and music are by the same person.
        let same = !meta.words.is_empty() && meta.words == meta.music;
        xml.text("WordsAndMusic", if same { &meta.words } else { "" });
        for (name, text) in [
            ("Copyright", &meta.copyright),
            ("Tabber", &meta.tabber),
            ("Instructions", &meta.instructions),
            ("Notices", &meta.notices),
        ] {
            xml.text(name, text);
        }
        for name in [
            "FirstPageHeader",
            "FirstPageFooter",
            "PageHeader",
            "PageFooter",
        ] {
            xml.text(name, "");
        }
        xml.leaf("ScoreSystemsDefaultLayout", 4);
        let systems = score.master_bars.len().div_ceil(4);
        xml.leaf("ScoreSystemsLayout", list(vec![4; systems]));
        xml.leaf("ScoreZoomPolicy", "Value");
        xml.leaf("ScoreZoom", 1);
        let mut voices = score.bars().flat_map(|bar| &bar.voices);
        let several = voices.any(|voice| voice.slot > 0);
        xml.leaf("MultiVoice", if several { "1>" } else { "0>" });
    });
}

fn write_master_track(xml: &mut Xml, score: &Score) {
    xml.node("MasterTrack", &[], |xml| {
        if score.is_pickup(0) {
            xml.empty("Anacrusis", &[]);
        }
        xml.leaf("Tracks", list(0..score.tracks.len()));
        xml.node("Automations", &[], |xml| {
            for change in &score.tempo_changes {
                write_tempo(xml, score, change);
            }
        });
        xml.node("RSE", &[], |xml| {
            xml.node("Master", &[], |xml| {
                xml.node("Effect", &[("id", &"I01_VolumeAndPan")], |xml| {
                    xml.leaf("Parameters", "0.76 0.5");
                });
            });
        });
    });
}

fn write_tempo(xml: &mut Xml, score: &Score, change: &TempoChange) {
    if change.bar >= score.master_bars.len() {
        return;
    }
    let place = Automation {
        kind: "Tempo",
        linear: change.ramp_to_next,
        bar: change.bar,
        position: position(change.offset, score.bar_length(change.bar)),
        visible: true,
    };
    let own = (change.beat_unit.num(), change.beat_unit.den());
    let code = TEMPO_UNITS.iter().position(|&unit| unit == own);
    automation(xml, &place, |xml| {
        if !change.text.is_empty() {
            xml.text("Text", &change.text);
        }
        let code = code.map_or(2, |index| index + 1);
        xml.leaf("Value", format!("{} {code}", change.beats_per_minute));
    });
}

fn write_master_bars(xml: &mut Xml, score: &Score, staves: usize) {
    xml.start("MasterBars", &[]);
    let count = score.master_bars.len();
    for (index, bar) in score.master_bars.iter().enumerate() {
        xml.start("MasterBar", &[]);
        let key = bar.key_signature;
        xml.node("Key", &[], |xml| {
            xml.leaf("AccidentalCount", key.accidentals);
            xml.leaf("Mode", if key.minor { "Minor" } else { "Major" });
            let flats = key.accidentals < 0;
            xml.leaf("TransposeAs", if flats { "Flats" } else { "Sharps" });
        });
        let time = bar.time_signature;
        xml.leaf("Time", format!("{}/{}", time.numerator, time.denominator));
        write_repeats(xml, bar);
        if let Some(section) = score.sections.iter().find(|s| s.first_bar == index) {
            xml.node("Section", &[], |xml| {
                xml.text("Letter", &section.letter);
                xml.text("Text", &section.name);
            });
        }
        if bar.free_time {
            xml.empty("FreeTime", &[]);
        }
        if bar.double_bar {
            xml.empty("DoubleBar", &[]);
        }
        if let Some(feel) = feel_name(bar.triplet_feel) {
            xml.leaf("TripletFeel", feel);
        }
        if !bar.fermatas.is_empty() {
            xml.node("Fermatas", &[], |xml| {
                for fermata in &bar.fermatas {
                    write_fermata(xml, fermata);
                }
            });
        }
        // The bars are numbered staff by staff.
        xml.leaf("Bars", list((0..staves).map(|staff| staff * count + index)));
        xml.end();
    }
    xml.end();
}

fn write_fermata(xml: &mut Xml, fermata: &Fermata) {
    let quarters = fermata.offset * Rational::integer(4);
    let length = fermata.gp_length.unwrap_or(DEFAULT_FERMATA_LENGTH);
    xml.node("Fermata", &[], |xml| {
        xml.leaf("Type", format!("{:?}", fermata.kind));
        xml.leaf("Offset", format!("{}/{}", quarters.num(), quarters.den()));
        xml.leaf("Length", f64::from(length) / 100.0);
    });
}

fn write_repeats(xml: &mut Xml, bar: &MasterBar) {
    if bar.repeat_start || bar.repeat_end.is_some() {
        let (end, count) = (bar.repeat_end.is_some(), bar.repeat_end.unwrap_or(0));
        xml.empty(
            "Repeat",
            &[
                ("start", &bar.repeat_start),
                ("end", &end),
                ("count", &count),
            ],
        );
    }
    if bar.alternate_endings != 0 {
        let endings = (1..=32).filter(|n| bar.alternate_endings >> (n - 1) & 1 == 1);
        xml.leaf("AlternateEndings", list(endings));
    }
    if !bar.targets.is_empty() || !bar.jumps.is_empty() {
        xml.node("Directions", &[], |xml| {
            for &target in &bar.targets {
                xml.leaf("Target", target_name(target));
            }
            for &jump in &bar.jumps {
                xml.leaf("Jump", jump_name(jump));
            }
        });
    }
}

fn feel_name(feel: TripletFeel) -> Option<&'static str> {
    Some(match feel {
        TripletFeel::None => return None,
        TripletFeel::Triplet8th => "Triplet8th",
        TripletFeel::Triplet16th => "Triplet16th",
        TripletFeel::Dotted8th => "Dotted8th",
        TripletFeel::Dotted16th => "Dotted16th",
        TripletFeel::Scottish8th => "Scottish8th",
        TripletFeel::Scottish16th => "Scottish16th",
    })
}

fn target_name(target: DirectionTarget) -> &'static str {
    match target {
        DirectionTarget::Coda => "Coda",
        DirectionTarget::DoubleCoda => "DoubleCoda",
        DirectionTarget::Segno => "Segno",
        DirectionTarget::SegnoSegno => "SegnoSegno",
        DirectionTarget::Fine => "Fine",
    }
}

fn jump_name(jump: DirectionJump) -> &'static str {
    match jump {
        DirectionJump::DaCapo => "DaCapo",
        DirectionJump::DaCapoAlCoda => "DaCapoAlCoda",
        DirectionJump::DaCapoAlDoubleCoda => "DaCapoAlDoubleCoda",
        DirectionJump::DaCapoAlFine => "DaCapoAlFine",
        DirectionJump::DalSegno => "DaSegno",
        DirectionJump::DalSegnoAlCoda => "DaSegnoAlCoda",
        DirectionJump::DalSegnoAlDoubleCoda => "DaSegnoAlDoubleCoda",
        DirectionJump::DalSegnoAlFine => "DaSegnoAlFine",
        DirectionJump::DalSegnoSegno => "DaSegnoSegno",
        DirectionJump::DalSegnoSegnoAlCoda => "DaSegnoSegnoAlCoda",
        DirectionJump::DalSegnoSegnoAlDoubleCoda => "DaSegnoSegnoAlDoubleCoda",
        DirectionJump::DalSegnoSegnoAlFine => "DaSegnoSegnoAlFine",
        DirectionJump::DaCoda => "DaCoda",
        DirectionJump::DaDoubleCoda => "DaDoubleCoda",
    }
}
