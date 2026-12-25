// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The curves of single techniques in detail: on tied and very short notes, and several at once.

mod common;

use common::{beat, bend, compile, compile_bars, compile_on, full_bend, fx, note};
use model::slide::{IN_FROM_ABOVE, LEGATO, OUT_DOWN, OUT_UP, SHIFT};
use model::{BeatMarks, Fade, IdGen, InstrumentKind, NoteEffects, NoteValue, Vibrato};
use playback::{NoteCurve, Part};

fn sliding(slide_flags: u8) -> NoteEffects {
    NoteEffects {
        slide_flags,
        ..fx()
    }
}

/// The notes of string 0, one after the other: value, fret, effects. A quarter is half a second.
fn line(notes: &[(NoteValue, u8, NoteEffects)]) -> Part {
    let mut ids = IdGen::default();
    let beats = notes.iter().map(|(value, fret, effects)| {
        let played = note(&mut ids, 0, *fret, effects.clone());
        beat(&mut ids, *value, BeatMarks::default(), vec![played])
    });
    let beats = beats.collect();
    compile(beats)
}

fn curve(part: &Part, n: usize) -> &NoteCurve {
    &part.curves[part.notes[n].curve.unwrap() as usize]
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

#[test]
fn a_bend_on_a_tied_note_begins_with_that_note() {
    let mut ids = IdGen::default();
    let plain = note(&mut ids, 0, 5, fx());
    let mut tied = note(&mut ids, 0, 5, fx());
    tied.tied = true;
    // Bent from the start, back at the end.
    tied.effects.bend = Some(bend([
        (0.0, 100.0),
        (50.0, 100.0),
        (50.0, 100.0),
        (100.0, 0.0),
    ]));
    let part = compile(vec![
        beat(
            &mut ids,
            NoteValue::Quarter,
            BeatMarks::default(),
            vec![plain],
        ),
        beat(
            &mut ids,
            NoteValue::Quarter,
            BeatMarks::default(),
            vec![tied],
        ),
    ]);
    assert_eq!(part.notes.len(), 1);
    let bent = curve(&part, 0);
    close(bent.pitch_at(0.0), 0.0);
    close(bent.pitch_at(0.499), 0.0);
    close(bent.pitch_at(0.501), 2.0);
    close(bent.pitch_at(0.75), 2.0);
    close(bent.pitch_at(0.875), 1.0);
    close(bent.pitch_at(1.0), 0.0);
}

#[test]
fn slides_from_above_and_out_upwards() {
    let part = line(&[
        (NoteValue::Sixteenth, 5, sliding(IN_FROM_ABOVE)),
        (NoteValue::Quarter, 5, sliding(OUT_UP)),
    ]);
    // A sixteenth lasts an eighth of a second: the slide has half of it.
    let into = curve(&part, 0);
    close(into.pitch_at(0.0), 3.0);
    close(into.pitch_at(0.03125), 1.5);
    close(into.pitch_at(0.0625), 0.0);
    // The last 40 % of the quarter.
    let out = curve(&part, 1);
    close(out.pitch_at(0.3), 0.0);
    close(out.pitch_at(0.4), 2.5);
    close(out.pitch_at(0.5), 5.0);
}

#[test]
fn a_glide_from_a_short_note_takes_half_of_it() {
    let part = line(&[
        (NoteValue::Sixteenth, 5, sliding(LEGATO)),
        (NoteValue::Sixteenth, 7, sliding(LEGATO)),
        (NoteValue::Sixteenth, 9, fx()),
    ]);
    assert_eq!(part.notes.len(), 1);
    let glides = curve(&part, 0);
    for (at, semitones) in [
        (0.0625, 0.0),
        (0.09375, 1.0),
        (0.125, 2.0),
        (0.1875, 2.0),
        (0.21875, 3.0),
        (0.25, 4.0),
    ] {
        close(glides.pitch_at(at), semitones);
    }
}

#[test]
fn only_a_slide_leads_to_the_next_note() {
    let shaken = NoteEffects {
        vibrato: Some(Vibrato::Slight),
        ..fx()
    };
    let part = line(&[
        (NoteValue::Quarter, 5, shaken),
        (NoteValue::Quarter, 9, fx()),
        (NoteValue::Quarter, 5, sliding(SHIFT)),
        (NoteValue::Quarter, 7, fx()),
    ]);
    assert_eq!(part.notes.len(), 4);
    assert!(curve(&part, 0).pitch.is_empty());
    close(curve(&part, 2).pitch_at(0.5), 2.0);
}

#[test]
fn bend_and_whammy_bar_add_up_and_fades_multiply() {
    let mut ids = IdGen::default();
    let mut bent = note(&mut ids, 0, 5, fx());
    bent.effects.bend = Some(full_bend());
    let dive = bend([(0.0, 0.0), (50.0, -50.0), (50.0, -50.0), (100.0, -150.0)]);
    let marks = BeatMarks {
        whammy: Some(dive),
        ..BeatMarks::default()
    };
    let bent = beat(&mut ids, NoteValue::Quarter, marks, vec![bent]);
    let leaving = note(&mut ids, 0, 5, sliding(OUT_DOWN));
    let marks = BeatMarks {
        fade: Some(Fade::In),
        ..BeatMarks::default()
    };
    let leaving = beat(&mut ids, NoteValue::Quarter, marks, vec![leaving]);
    let part = compile(vec![bent, leaving]);
    let both = curve(&part, 0);
    // Nothing comes before the note itself.
    assert_eq!(both.pitch.first(), Some(&(0.0, 0.0)));
    close(both.pitch_at(0.25), 1.0);
    close(both.pitch_at(0.5), -1.0);
    // The slide out fades to a quarter over the last 0.2 s, while the beat fades in.
    let volume = curve(&part, 1);
    close(volume.volume_at(0.3), 0.6);
    close(volume.volume_at(0.5), 0.25);
}

#[test]
fn a_trill_with_its_own_note_is_one_note() {
    let trill = |fret| NoteEffects {
        trill: Some(fret),
        ..fx()
    };
    let part = line(&[
        (NoteValue::Quarter, 5, trill(5)),
        (NoteValue::Quarter, 5, trill(7)),
    ]);
    assert_eq!(part.notes.len(), 1 + 4);
    let dead = NoteEffects {
        dead: true,
        ..trill(7)
    };
    assert_eq!(line(&[(NoteValue::Quarter, 5, dead)]).notes.len(), 1);
}

#[test]
fn a_ringing_note_stops_at_the_next_one_on_its_string_or_key() {
    let ring = NoteEffects {
        let_ring: true,
        ..fx()
    };
    let mut ids = IdGen::default();
    // String 1 open and string 0 at fret 5 are the same key.
    let first = note(&mut ids, 0, 5, ring.clone());
    let unison = note(&mut ids, 1, 0, fx());
    let last = note(&mut ids, 0, 7, fx());
    let beats = [first, unison, last]
        .into_iter()
        .map(|n| beat(&mut ids, NoteValue::Quarter, BeatMarks::default(), vec![n]));
    let part = compile_bars(vec![beats.collect()]);
    close(part.notes[0].length, 1.0);
    let mut ids = IdGen::default();
    let key = |midi, effects: &NoteEffects, ids: &mut IdGen| {
        let mut n = note(ids, 0, 0, effects.clone());
        n.pitch = model::NotePitch::Pitched { midi };
        beat(ids, NoteValue::Quarter, BeatMarks::default(), vec![n])
    };
    let beats = vec![
        key(60, &ring, &mut ids),
        key(62, &fx(), &mut ids),
        key(60, &fx(), &mut ids),
    ];
    let part = compile_on(InstrumentKind::Pitched, Vec::new(), vec![beats]);
    close(part.notes[0].length, 1.0);
}
