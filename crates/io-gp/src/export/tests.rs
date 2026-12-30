// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Songs written as `.gp` files and read again.

use std::collections::HashMap;
use std::path::Path;

use model::{AutomationTarget, Id, InstrumentKind, Notation, Score, Slap};
use proptest::prelude::*;

use super::beats::one_middle;
use super::fit::fit;
use crate::import;

fn write(score: &Score) -> Vec<u8> {
    super::export(score.clone(), None, &mut |_| true)
        .unwrap()
        .unwrap()
}

fn again(score: &Score) -> crate::Import {
    import(&write(score)).unwrap()
}

/// The score with its objects numbered in order, to compare it with another.
fn numbered(mut score: Score) -> Score {
    let mut known: HashMap<Id, Id> = HashMap::new();
    let mut count = 0;
    let mut number = |id: &mut Id| {
        count += 1;
        let new = Id {
            origin: 7,
            counter: count,
        };
        known.insert(*id, new);
        *id = new;
    };
    score.master_bars.iter_mut().for_each(|b| number(&mut b.id));
    score.sections.iter_mut().for_each(|s| number(&mut s.id));
    score
        .tempo_changes
        .iter_mut()
        .for_each(|t| number(&mut t.id));
    for track in &mut score.tracks {
        number(&mut track.id);
        for staff in &mut track.staves {
            number(&mut staff.id);
            staff.chords.iter_mut().for_each(|c| number(&mut c.id));
            let voices = staff.bars.iter_mut().flat_map(|b| &mut b.voices);
            for beat in voices.flat_map(|v| &mut v.beats) {
                number(&mut beat.id);
                beat.notes.iter_mut().for_each(|n| number(&mut n.id));
            }
        }
    }
    for staff in score.tracks.iter_mut().flat_map(|t| &mut t.staves) {
        let voices = staff.bars.iter_mut().flat_map(|b| &mut b.voices);
        for beat in voices.flat_map(|v| &mut v.beats) {
            beat.chord = beat.chord.map(|id| known[&id]);
        }
    }
    for lane in &mut score.automation {
        lane.target = match lane.target {
            AutomationTarget::MasterVolume => AutomationTarget::MasterVolume,
            AutomationTarget::TrackVolume(id) => AutomationTarget::TrackVolume(known[&id]),
            AutomationTarget::TrackPan(id) => AutomationTarget::TrackPan(known[&id]),
            AutomationTarget::DrumVolume(id, key) => AutomationTarget::DrumVolume(known[&id], key),
        };
    }
    for (track, _) in &mut score.mixer.channels {
        *track = track.map(|id| known[&id]);
    }
    for (index, lane) in score.automation.iter_mut().enumerate() {
        let id = |counter| Id { origin: 8, counter };
        lane.id = id(index as u32);
        lane.points.iter_mut().for_each(|p| p.id = id(0));
    }
    score
}

/// Fails with the first lines that differ.
fn assert_same(what: &str, a: &Score, b: &Score) {
    if a == b {
        return;
    }
    let (a, b) = (format!("{a:#?}"), format!("{b:#?}"));
    let (a, b): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
    let at = a.iter().zip(&b).position(|(a, b)| a != b);
    let at = at.unwrap_or(a.len().min(b.len()));
    let part = |lines: &[&str]| lines[at.saturating_sub(12)..(at + 4).min(lines.len())].join("\n");
    panic!("{what} differs:\n{}\n--- and ---\n{}", part(&a), part(&b));
}

/// Every Guitar Pro file of the tests.
fn fixtures() -> Vec<(String, Score)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/alphatab");
    let mut found = Vec::new();
    for format in ["gp", "gpx", "gp5", "gp4", "gp3"] {
        let mut files: Vec<_> = std::fs::read_dir(dir.join(format))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|e| e == format))
            .collect();
        files.sort();
        for path in files {
            let import = import(&std::fs::read(&path).unwrap()).unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            found.push((name, import.score));
        }
    }
    assert!(found.len() > 100, "{} files", found.len());
    found
}

/// What the formats before Guitar Pro 7 say differently, or not at all: which instrument it is,
/// the sound where only a General MIDI program says it, and that drums have no tab.
fn as_guitar_pro_7(score: &mut Score) {
    let fitted = fit(score.clone(), None).score;
    for (track, fitted) in score.tracks.iter_mut().zip(fitted.tracks) {
        let (own, new) = (&mut track.instrument, fitted.instrument);
        own.gp_type = new.gp_type;
        if own.gp_sound.soundbank.is_empty() {
            own.gp_sound = new.gp_sound;
            own.pickup = new.pickup;
        }
        own.gp_sound.mixer_volume.get_or_insert(0.8);
        own.gp_sound.mixer_pan.get_or_insert(0.0);
        if own.kind != InstrumentKind::Fretted {
            track.notation = Notation::STANDARD_ONLY;
        }
        let voices = track.staves.iter_mut().flat_map(|s| &mut s.bars);
        for beat in voices
            .flat_map(|b| &mut b.voices)
            .flat_map(|v| &mut v.beats)
        {
            // Guitar Pro 7 marks the notes that are tapped, not the beat.
            if beat.marks.slap.take_if(|s| *s == Slap::Tap).is_some() {
                beat.notes.iter_mut().for_each(|n| n.effects.tapped = true);
            }
            // The same curves, with one height in the middle.
            let bends = beat
                .notes
                .iter_mut()
                .filter_map(|n| n.effects.bend.as_mut());
            for bend in bends.chain(&mut beat.marks.whammy) {
                *bend = one_middle(bend).0;
            }
        }
    }
}

/// Values that went through decibels and back, compared by what can be heard.
fn round_lanes(score: &mut Score) {
    for point in score.automation.iter_mut().flat_map(|l| &mut l.points) {
        point.value = (point.value * 100.0).round() / 100.0 + 0.0;
    }
}

#[test]
fn guitar_pro_files_come_back_the_same() {
    for (name, mut score) in fixtures() {
        as_guitar_pro_7(&mut score);
        let issues = super::issues(&score, None);
        let mut back = again(&score).score;
        round_lanes(&mut score);
        round_lanes(&mut back);
        assert_same(&name, &numbered(score), &numbered(back));
        assert!(issues.is_empty(), "{name}: {issues:?}");
    }
}

proptest! {
    /// The file holds all of what the song was made into.
    #[test]
    fn any_song_comes_back_as_it_was_written(score in testgen::score()) {
        let mut written = numbered(fit(score.clone(), None).score);
        let back = again(&score);
        assert_same("the song", &written, &numbered(back.score));
        let odd: Vec<_> = back.info.not_imported.iter().chain(&back.info.warnings).collect();
        prop_assert!(odd.is_empty(), "{odd:?}");
        // Written once more, nothing is left to change.
        prop_assert_eq!(super::issues(&written, None), Default::default());
        let mut second = numbered(fit(written.clone(), None).score);
        round_lanes(&mut written);
        round_lanes(&mut second);
        assert_same("the second time", &written, &second);
    }
}

#[test]
fn a_stopped_export_has_no_file() {
    let score = fixtures().remove(0).1;
    for stop in 0..4 {
        let mut asked = 0;
        let file = super::export(score.clone(), None, &mut |share| {
            assert!((0.0..=1.0).contains(&share));
            asked += 1;
            asked <= stop
        });
        assert!(file.unwrap().is_none(), "{stop}");
        assert_eq!(asked, stop + 1);
    }
}

/// A fermata at the end of a bar whose meter was changed isn't in the bar.
#[test]
fn only_fermatas_inside_their_bar_are_written() {
    use model::{Fermata, FermataKind};
    use timing::Rational;
    let mut score = fixtures().swap_remove(0).1;
    let length = score.bar_length(0);
    let inside = length * Rational::new(3, 4);
    let at = |offset| Fermata::new(offset, FermataKind::Long);
    score.master_bars[0].fermatas = vec![at(inside), at(length)];
    let written = fit(score, None).score;
    let places: Vec<_> = written.master_bars[0]
        .fermatas
        .iter()
        .map(|f| f.offset)
        .collect();
    assert_eq!(places, [inside]);
}
