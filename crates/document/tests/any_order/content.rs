// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the notes and meter regions need that a step brings back: strings, chords, the note a
//! tie continues, the bars a region covers (#865).

use super::*;

/// How many later steps go with each of these, the oldest first. Undoing each of them alone
/// leaves the store and the read model as they should be.
fn also(steps: &[Make]) -> Vec<usize> {
    let mut document = document();
    for step in steps {
        let op = step(document.score());
        document.apply(op).unwrap();
    }
    let edited = document.score().clone();
    let steps = document.steps(true, steps.len());
    for step in &steps {
        assert!(document.undo_step(step.id).unwrap());
        assert_read_model_is_current(&document);
        assert!(document.redo().unwrap());
        assert_eq!(document.score(), &edited);
    }
    steps.iter().rev().map(|step| step.also).collect()
}

fn wide_region(score: &Score, first: usize, last: usize) -> Op {
    let bars = score.master_bars[first..=last].iter();
    Op::AddMeterRegion {
        staff: staff_id(score, 0),
        first_bar: bar_id(score, first),
        last_bar: bar_id(score, last),
        time_signatures: bars.map(|b| b.time_signature).collect(),
    }
}

fn insert_bar(score: &Score, before: usize) -> Op {
    Op::InsertMasterBar {
        before: Some(bar_id(score, before)),
        time_signature: signature(4, 4),
    }
}

/// What a deleted bar, staff or region brings back has to fit the song as it is then.
#[test]
fn what_comes_back_goes_with_what_its_notes_need() {
    let delete: Make = |s| delete_bar(s, 0);
    assert_eq!(also(&[delete, |s| tuning(s, 7)]), [1, 0], "strings");
    assert_eq!(also(&[delete, |s| tuning(s, 6)]), [0, 0], "same strings");
    assert_eq!(also(&[delete, |s| kit(s, 1)]), [1, 0], "drum pieces");
    let remove_chord: Make = |s| Op::RemoveChord {
        staff: staff_id(s, 0),
        chord: s.tracks[0].staves[0].chords[0].id,
    };
    assert_eq!(
        also(&[beat_chord, delete, remove_chord]),
        [2, 1, 0],
        "chord"
    );
    let other_kind: Make = |s| {
        let mut instrument = s.tracks[0].instrument.clone();
        instrument.kind = InstrumentKind::Pitched;
        property(s, 0, TrackProperty::Instrument(instrument))
    };
    let add_staff: Make = |s| Op::AddStaff {
        track: guitar(s),
        staff: new_staff(),
    };
    let remove_staff: Make = |s| Op::RemoveStaff {
        track: guitar(s),
        staff: staff_id(s, 0),
    };
    assert_eq!(
        also(&[add_staff, remove_staff, other_kind]),
        [2, 1, 0],
        "staff"
    );
    let beat_in_region: Make = |s| {
        let mut voice = voice_ref(s, 0, 1, 0);
        voice.bar = s.tracks[0].staves[0].regions[0].bars[0].id;
        Op::InsertBeats {
            voice,
            before: None,
            beats: beats(s, 0, 0, 0)[..1].to_vec(),
        }
    };
    let remove_region: Make = |s| Op::RemoveMeterRegion {
        staff: staff_id(s, 0),
        region: s.tracks[0].staves[0].regions[0].id,
    };
    let steps: [Make; 4] = [
        |s| region(s, 1),
        beat_in_region,
        remove_region,
        |s| tuning(s, 7),
    ];
    assert_eq!(also(&steps), [3, 2, 1, 0], "region");
}

/// A meter region is as long as the bars it covers.
#[test]
fn regions_go_with_the_bars_they_cover() {
    let later: Make = |s| wide_region(s, 1, 3);
    assert_eq!(also(&[|s| insert_bar(s, 2), later]), [1, 0]);
    assert_eq!(
        also(&[|s| delete_bar(s, 2), |s| wide_region(s, 1, 2)]),
        [1, 0]
    );
    assert_eq!(also(&[|s| meter(s, 2), later]), [1, 0]);
    assert_eq!(also(&[|s| meter(s, 5), later]), [0, 0]);
    let pickup: Make = |s| {
        let mut properties = s.master_bars[0].properties();
        properties.pickup = true;
        Op::SetMasterBarProperties {
            bar: bar_id(s, 0),
            properties,
        }
    };
    assert_eq!(also(&[pickup, |s| region(s, 0)]), [1, 0]);
    assert_eq!(also(&[double_bar, |s| region(s, 0)]), [0, 0]);
    let remove: Make = |s| Op::RemoveMeterRegion {
        staff: staff_id(s, 0),
        region: s.tracks[0].staves[0].regions[0].id,
    };
    assert_eq!(also(&[later, remove, |s| insert_bar(s, 2)]), [2, 1, 0]);
    let track: Make = |s| Op::RemoveTrack { track: guitar(s) };
    assert_eq!(also(&[later, track, |s| insert_bar(s, 2)]), [2, 1, 0]);
    assert_eq!(also(&[track, |s| insert_bar(s, 2)]), [0, 0]);
    let steps: [Make; 4] = [later, remove, track, |s| insert_bar(s, 2)];
    assert_eq!(also(&steps), [3, 2, 0, 0], "a track that had one");
}

/// A beat with a note on string 0, tied.
fn tied_beat(score: &Score) -> Vec<model::Beat> {
    let mut beats = beats(score, 0, 0, 0)[..1].to_vec();
    beats[0].notes[0].tied = true;
    beats
}

/// A tie continues the note before it on the same string.
#[test]
fn a_tie_goes_with_the_note_it_continues() {
    let tie: Make = |s| Op::SetTie {
        note: note(s, 0, 1),
        tied: true,
    };
    assert_eq!(also(&[|s| add_note(s, 1), tie]), [1, 0]);
    assert_eq!(also(&[|s| add_note(s, 4), tie]), [0, 0], "another string");
    let untie: Make = |s| Op::SetTie {
        note: note(s, 0, 1),
        tied: false,
    };
    assert_eq!(also(&[|s| add_note(s, 1), untie]), [0, 0]);
    // The last beat of the bar.
    let last: Make = |s| Op::AddNote {
        beat: beat_ref(s, 0, 0, 0, 3),
        pitch: fret(0, 1),
    };
    let next_bar: Make = |s| Op::SetTie {
        note: note(s, 1, 0),
        tied: true,
    };
    assert_eq!(also(&[last, next_bar]), [1, 0], "over the bar line");
    let append: Make = |s| Op::InsertBeats {
        voice: voice_ref(s, 0, 0, 0),
        before: None,
        beats: tied_beat(s),
    };
    assert_eq!(also(&[last, append]), [1, 0], "a new beat");
    let between: Make = |s| Op::InsertBeats {
        voice: voice_ref(s, 0, 0, 0),
        before: Some(beat_ref(s, 0, 0, 0, 1).beat),
        beats: tied_beat(s),
    };
    assert_eq!(also(&[last, between]), [0, 0], "behind another beat");
    assert_eq!(also(&[|s| pitch(s, 7), between]), [1, 0]);
    let paste: Make = |s| Op::SetVoice {
        voice: voice_ref(s, 0, 1, 0),
        beats: tied_beat(s),
    };
    assert_eq!(also(&[last, paste]), [1, 0], "pasted at the start of a bar");
}

/// Another tuning that keeps the pitches finds new frets for the notes there are. Notes deleted
/// before would come back with the old ones.
#[test]
fn deleted_notes_go_with_a_new_fingering() {
    let removals: [Make; 5] = [
        |s| delete_bar(s, 1),
        |s| delete_beat(s, 1),
        |s| Op::RemoveNote {
            note: note(s, 0, 1),
        },
        |s| Op::ClearNotes {
            beat: beat_ref(s, 0, 0, 0, 1),
        },
        |s| Op::SetVoice {
            voice: voice_ref(s, 0, 1, 0),
            beats: Vec::new(),
        },
    ];
    let capo = |s: &Score| Op::SetCapo {
        staff: staff_id(s, 0),
        fret: 5,
    };
    for remove in removals {
        for (tune, fingered, also) in [
            (tuning(&fixture(), 6), true, 1),
            (capo(&fixture()), true, 1),
            (tuning(&fixture(), 6), false, 0),
        ] {
            let mut document = document();
            let op = remove(document.score());
            document.apply(op).unwrap();
            let mut ops = vec![tune];
            ops.extend(fingered.then(|| pitch(document.score(), 9)));
            document.apply_group(ops).unwrap();
            assert_eq!(document.steps(true, 2)[1].also, also);
        }
    }
}

/// A tied note that was deleted would come back to the note it continued.
#[test]
fn a_deleted_tie_goes_with_the_note_it_continued() {
    // The first note of bar 1 continues the one on its string at the end of bar 0.
    let last: Make = |s| Op::AddNote {
        beat: beat_ref(s, 0, 0, 0, 3),
        pitch: fret(0, 1),
    };
    let tie: Make = |s| Op::SetTie {
        note: note(s, 1, 0),
        tied: true,
    };
    let no_source: Make = |s| {
        let at = beat_ref(s, 0, 0, 0, 3);
        let beat = &beats(s, 0, 0, 0)[3];
        let note = beat.notes.iter().find(|n| n.pitch == fret(0, 1)).unwrap();
        Op::RemoveNote {
            note: document::NoteRef {
                beat: at,
                note: note.id,
            },
        }
    };
    let removals: [Make; 5] = [
        |s| Op::RemoveNote {
            note: note(s, 1, 0),
        },
        |s| Op::ClearNotes {
            beat: beat_ref(s, 0, 1, 0, 0),
        },
        |s| delete_beat_of(s, 1, 0),
        |s| delete_bar(s, 1),
        |s| Op::SetVoice {
            voice: voice_ref(s, 0, 1, 0),
            beats: Vec::new(),
        },
    ];
    for (n, remove) in removals.into_iter().enumerate() {
        let steps = [last, tie, remove, no_source];
        assert_eq!(also(&steps), [3, 2, 1, 0], "removal {n}");
        // Without the tie the two have nothing to do with each other.
        assert_eq!(also(&[last, remove, no_source]), [1, 0, 0], "removal {n}");
    }
    // A note beside the tied one goes alone.
    let beside: Make = |s| Op::AddNote {
        beat: beat_ref(s, 0, 1, 0, 0),
        pitch: fret(5, 1),
    };
    let not_beside: Make = |s| {
        let notes = &beats(s, 0, 1, 0)[0].notes;
        let note = notes.iter().find(|n| n.pitch == fret(5, 1)).unwrap();
        Op::RemoveNote {
            note: document::NoteRef {
                beat: beat_ref(s, 0, 1, 0, 0),
                note: note.id,
            },
        }
    };
    let steps: [Make; 5] = [last, tie, beside, not_beside, no_source];
    assert_eq!(also(&steps), [2, 1, 1, 0, 0]);
}

#[test]
fn a_removed_region_goes_with_the_note_its_tie_continued() {
    let last: Make = |s| add_note_at(s, 3, 0);
    let tied_region: Make = |s| {
        let mut voice = voice_ref(s, 0, 1, 0);
        voice.bar = s.tracks[0].staves[0].regions[0].bars[0].id;
        Op::SetVoice {
            voice,
            beats: tied_beat(s),
        }
    };
    let remove: Make = |s| Op::RemoveMeterRegion {
        staff: staff_id(s, 0),
        region: s.tracks[0].staves[0].regions[0].id,
    };
    let clear: Make = |s| Op::ClearNotes {
        beat: beat_ref(s, 0, 0, 0, 3),
    };
    let steps: [Make; 5] = [last, |s| region(s, 1), tied_region, remove, clear];
    assert_eq!(also(&steps)[3], 1);
}

fn add_note_at(score: &Score, beat: usize, string: u8) -> Op {
    Op::AddNote {
        beat: beat_ref(score, 0, 0, 0, beat),
        pitch: fret(string, 1),
    }
}

fn delete_beat_of(score: &Score, bar: usize, beat: usize) -> Op {
    Op::DeleteBeat {
        beat: beat_ref(score, 0, bar, 0, beat),
    }
}

#[test]
fn a_tie_in_a_region_goes_with_the_note_it_continues() {
    fn voice(score: &Score) -> document::VoiceRef {
        let mut voice = voice_ref(score, 0, 1, 0);
        voice.bar = score.tracks[0].staves[0].regions[0].bars[0].id;
        voice
    }
    let fill: Make = |s| Op::SetVoice {
        voice: voice(s),
        beats: beats(s, 0, 0, 0).to_vec(),
    };
    // The second beat has a note on string 1; the first gets one.
    fn beat(score: &Score, index: usize) -> &model::Beat {
        let region = &score.tracks[0].staves[0].regions[0];
        &region.bars[0].bar.voices[0].beats[index]
    }
    let source: Make = |s| Op::AddNote {
        beat: document::BeatRef {
            voice: voice(s),
            beat: beat(s, 0).id,
        },
        pitch: fret(1, 3),
    };
    let tie: Make = |s| Op::SetTie {
        note: document::NoteRef {
            beat: document::BeatRef {
                voice: voice(s),
                beat: beat(s, 1).id,
            },
            note: beat(s, 1).notes[0].id,
        },
        tied: true,
    };
    let steps: [Make; 4] = [|s| region(s, 1), fill, source, tie];
    assert_eq!(also(&steps), [3, 2, 1, 0]);
}
