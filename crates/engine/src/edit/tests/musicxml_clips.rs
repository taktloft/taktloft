// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a copy puts on the clipboard for notation programs, and pasting what they put there.

use super::copy_paste::copy;
use super::*;
use model::{Staff, Track};

/// Onset, length, keys and ties of a beat.
type Sounding = (Rational, Rational, Vec<(i32, bool)>);
type Notes = Vec<Vec<Sounding>>;

/// Copies the selection: the clip's notes and those of its MusicXML, per staff.
fn copied(engine: &mut Engine, wanted: &Selection) -> (Notes, Notes, String) {
    let json = copy(engine, wanted);
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    let xml = json["musicxml"].as_str().unwrap().to_string();
    let song = Engine::from_bytes(xml.as_bytes()).unwrap().0;
    let back = song.document().score();
    let mut there = Notes::new();
    for (track, staff) in back
        .tracks
        .iter()
        .flat_map(|t| t.staves.iter().map(move |s| (t, s)))
    {
        let starts = back.master_bar_starts();
        let mut notes = Vec::new();
        for (bar, start) in staff.bars.iter().zip(starts) {
            for voice in &bar.voices {
                let mut at = start;
                for beat in &voice.beats {
                    notes.push((at, beat));
                    at += beat.bar_fill();
                }
            }
        }
        there.push(sounding(notes, track, staff));
    }
    let clip = engine.clipboard.as_ref().unwrap();
    let score = engine.document().score();
    let here = clip.staves.iter().zip(&wanted.staves).map(|(found, &id)| {
        let (track, staff) = crate::edit::cursor::staff_of(score, id).unwrap();
        let beats = found.voices.iter().flatten();
        sounding(beats.map(|(at, beat)| (*at, beat)).collect(), track, staff)
    });
    (here.collect(), there, xml)
}

/// The notes with their MIDI keys: the same drum can have another number in another kit.
fn sounding(beats: Vec<(Rational, &Beat)>, track: &Track, staff: &Staff) -> Vec<Sounding> {
    let key = |pitch| match pitch {
        NotePitch::Drum { piece } => {
            i32::from(track.instrument.drum_pieces[usize::from(piece)].midi_note)
        }
        pitch => fingering::midi_of(&staff.tuning, staff.capo_fret, pitch).unwrap(),
    };
    let notes = |b: &Beat| b.notes.iter().map(|n| (key(n.pitch), n.tied)).collect();
    let beats = beats.into_iter().filter(|(_, b)| !b.is_rest());
    let mut found: Vec<Sounding> = beats.map(|(at, b)| (at, b.bar_fill(), notes(b))).collect();
    found.sort_by_key(|(at, length, _)| (*at, *length));
    found
}

#[test]
fn a_copy_is_also_musicxml() {
    let mut engine = engine();
    // Whole bars of three tracks, and beats two to four of a bar.
    let bars = selection(&engine, &[0, 2, 3], 4, 7, 15);
    let (here, there, _) = copied(&mut engine, &bars);
    assert_eq!(here.len(), 3);
    assert!(here.iter().all(|staff| !staff.is_empty()));
    assert_eq!(here, there);
    let beats = |engine: &Engine| {
        let staff = &engine.document().score().tracks[2].staves[0];
        let beats = &staff.bars[1].voices[0].beats;
        (beats[1].id, beats[3].id)
    };
    let (from, to) = beats(&engine);
    let part = Selection {
        start_beat: Some(from),
        end_beat: Some(to),
        whole_bars: false,
        ..selection(&engine, &[2], 1, 1, 15)
    };
    let (here, there, _) = copied(&mut engine, &part);
    assert_eq!(here[0].len(), 3);
    assert_eq!(here[0][0].0, Rational::ZERO);
    assert_eq!(here, there);
}

/// Writing MusicXML would hold up the copy of a large selection (#758).
#[test]
fn only_a_copy_of_up_to_a_thousand_beats_is_also_musicxml() {
    use crate::edit::clipboard::musicxml::{MOST_BEATS, write};
    let mut engine = engine();
    let wanted = selection(&engine, &[2, 3], 4, 4, 15);
    copy(&mut engine, &wanted);
    let mut clip = engine.clipboard.take().unwrap();
    let beats = |clip: &crate::edit::Clip| -> usize {
        let voices = clip.staves.iter().flat_map(|s| &s.voices);
        voices.map(Vec::len).sum()
    };
    let beat = clip.staves[0].voices[0][0].clone();
    while beats(&clip) < MOST_BEATS {
        clip.staves[0].voices[0].push(beat.clone());
    }
    let score = engine.document().score();
    assert!(write(score, &wanted, &clip).is_some());
    clip.staves[1].voices[0].push(beat);
    assert!(write(score, &wanted, &clip).is_none());
}

/// Bars of a single track are cut at the song's bar lines, as in a file: tied notes, and the
/// same sound.
#[test]
fn bars_of_one_track_are_cut_with_ties() {
    let mut engine = engine();
    let score = engine.document().score();
    let (track, region) = score
        .tracks
        .iter()
        .enumerate()
        .find_map(|(k, t)| t.staves[0].regions.first().map(|r| (k, r)))
        .unwrap();
    let first = score.master_bar_index(region.first_bar).unwrap();
    let last = score.master_bar_index(region.last_bar).unwrap();
    let wanted = Selection {
        start_bar: region.bars[0].id,
        end_bar: region.bars.last().unwrap().id,
        ..selection(&engine, &[track], first, last, 15)
    };
    let (here, there, _) = copied(&mut engine, &wanted);
    let starts = |notes: &Notes| -> Vec<Rational> {
        let of = notes[0]
            .iter()
            .filter(|(_, _, n)| n.iter().any(|(_, tied)| !tied));
        of.map(|(at, ..)| *at).collect()
    };
    let total = |notes: &Notes| -> Rational { notes[0].iter().map(|(_, length, _)| *length).sum() };
    assert_eq!(starts(&here), starts(&there));
    assert_eq!(total(&here), total(&there));
}

#[test]
fn musicxml_from_the_clipboard_is_pasted_at_the_cursor() {
    let mut engine = engine();
    let bars = selection(&engine, &[2, 3], 4, 4, 15);
    let (here, _, xml) = copied(&mut engine, &bars);
    engine.clipboard = None;
    let at = cursor(&engine, 2, 9, 0, Some(0), 0);
    let mut paste = EditCommand::new(EditCode::Paste, at);
    paste.text = Some(xml);
    let outcome = run(&mut engine, &paste);
    assert!(outcome.problems.is_empty(), "{:?}", outcome.problems);
    for (track, here) in [2, 3].into_iter().zip(here) {
        let track = &engine.document().score().tracks[track];
        let staff = &track.staves[0];
        let mut found = Vec::new();
        for voice in &staff.bars[9].voices {
            let mut onset = Rational::ZERO;
            for beat in &voice.beats {
                found.push((onset, beat));
                onset += beat.bar_fill();
            }
        }
        assert_eq!(sounding(found, track, staff), here);
    }
    // Other XML and damaged files are not.
    for text in ["<a/>", "<score-partwise>"] {
        paste.text = Some(text.to_string());
        let outcome = run(&mut engine, &paste);
        assert_eq!(outcome.problems[0].0, Problem::ClipboardEmpty);
    }
}

/// A sound that the track's kit doesn't have is left out, and that is said.
#[test]
fn drum_notes_without_a_sound_in_the_kit_are_counted() {
    let hit = |id: &str| {
        format!(
            "<note><unpitched/><duration>1</duration><instrument id=\"{id}\"/><voice>1</voice>\
             <type>quarter</type></note>"
        )
    };
    let instrument = |id: &str, note: u8| {
        (
            format!("<score-instrument id=\"{id}\"><instrument-name/></score-instrument>"),
            format!(
                "<midi-instrument id=\"{id}\"><midi-channel>10</midi-channel>\
                 <midi-unpitched>{}</midi-unpitched></midi-instrument>",
                note + 1
            ),
        )
    };
    // A snare, and a sound outside General MIDI.
    let (snare, other) = (instrument("a", 38), instrument("b", 110));
    let xml = format!(
        "<score-partwise><part-list><score-part id=\"P\"><part-name>Drums</part-name>{}{}{}{}\
         </score-part></part-list><part id=\"P\"><measure><attributes><divisions>1</divisions>\
         <clef><sign>percussion</sign></clef></attributes>{}{}{}</measure></part>\
         </score-partwise>",
        snare.0,
        other.0,
        snare.1,
        other.1,
        hit("a"),
        hit("b"),
        hit("b"),
    );
    let mut engine = engine();
    let drums = engine
        .document()
        .score()
        .tracks
        .iter()
        .position(|t| t.instrument.kind == model::InstrumentKind::Drums)
        .unwrap();
    let mut paste = EditCommand::new(EditCode::Paste, cursor(&engine, drums, 9, 0, Some(0), 0));
    paste.text = Some(xml);
    let two = [(Problem::DrumsDropped, "2".to_string())];
    assert_eq!(run(&mut engine, &paste).problems, two);
    // Two snares and two cowbells, from the test checklist.
    let path = "/../../docs/testing/m05/files/paste-drums.musicxml";
    let file = std::fs::read_to_string(env!("CARGO_MANIFEST_DIR").to_string() + path);
    paste.cursor = cursor(&engine, drums, 10, 0, Some(0), 0);
    paste.text = Some(file.unwrap());
    assert_eq!(run(&mut engine, &paste).problems, two);
}
