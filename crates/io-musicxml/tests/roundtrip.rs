// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Songs written as MusicXML and read again: what the format holds comes back.

use std::fmt::Write;

use io_musicxml::Staves;
use model::{
    Bar, Beat, Bend, Clef, DirectionTarget, DrumPiece, Duration, Harmonic, InstrumentKind,
    NotePitch, Score, Slap, Staff, StrokeKind, Track, Tuplet, one_line, slide,
};
use proptest::prelude::*;
use timing::Rational;

fn write(score: &Score) -> String {
    io_musicxml::export(score.clone(), None, Staves::Shown, &mut |_| true).unwrap()
}

fn read(xml: &str) -> Score {
    io_musicxml::import_text(xml).unwrap().score
}

/// Values that make up a length, with triplets if they are needed.
fn fill(length: Rational) -> Option<Vec<Duration>> {
    let triplet = Tuplet::new(3, 2);
    let of = |tuplet| Duration::decompose(length, tuplet);
    of(None).or_else(|| of(Some(triplet)))
}

/// Makes every voice as long as its bar, and takes away what no notation program could write.
fn tidy(score: &mut Score) {
    for section in &mut score.sections {
        // A swing of its own may need a section to begin, so it is not what this compares.
        section.groove = None;
    }
    let mut lengths = score.bar_lengths();
    if score.is_pickup(0) {
        // A pickup bar whose voices agree on a length that notes can have.
        let units = (lengths[0] * Rational::integer(32)).to_f64().floor() as i64;
        lengths[0] = Rational::new(units.max(1), 32);
    }
    for track in &mut score.tracks {
        let kind = track.instrument.kind;
        // Two pieces that are the same in everything are one.
        for (index, piece) in track.instrument.drum_pieces.iter_mut().enumerate() {
            piece.name = format!("{} {index}", piece.name.trim());
        }
        for staff in &mut track.staves {
            for (bar, &length) in staff.bars.iter_mut().zip(&lengths) {
                if bar.clef == Clef::Neutral && kind != InstrumentKind::Drums {
                    bar.clef = Clef::Treble;
                }
                for voice in &mut bar.voices {
                    voice.beats.retain(|b| b.grace.is_none() || !b.is_rest());
                    let whole = voice.beats.clone();
                    let mut fits = |tuplets: bool| {
                        let mut at = Rational::ZERO;
                        voice.beats = whole.clone();
                        voice.beats.retain_mut(|beat| {
                            let tuplet = beat.duration.tuplet.filter(|_| tuplets);
                            beat.duration.tuplet = tuplet.filter(|t| t.actual != t.normal);
                            if let Some(tuplet) = &mut beat.duration.tuplet {
                                // Grace notes have no brackets that say which two it is in.
                                let outer = tuplet.outer.filter(|_| beat.grace.is_none());
                                tuplet.outer = outer.filter(|t| t.actual != t.normal);
                            }
                            if !tuplets {
                                beat.duration.dots = 0;
                            }
                            let next = at + beat.bar_fill();
                            let fits = next <= length;
                            at = if fits { next } else { at };
                            fits
                        });
                        let rest = length - at;
                        let values = if rest.is_zero() {
                            Vec::new()
                        } else {
                            fill(rest)?
                        };
                        for value in values {
                            let mut beat = rest_like(whole.first()?);
                            beat.duration = value;
                            voice.beats.push(beat);
                        }
                        Some(())
                    };
                    if whole.is_empty() {
                        continue;
                    }
                    if fits(true).is_none() {
                        fits(false).unwrap();
                    }
                    for beat in &mut voice.beats {
                        for note in &mut beat.notes {
                            if let NotePitch::Pitched { midi } = &mut note.pitch {
                                // Below the lowest C of the format.
                                *midi = (*midi).max(12);
                            }
                            let effects = &mut note.effects;
                            if let Some(bend) = &mut effects.bend {
                                in_order(bend);
                                // A string can't be bent down.
                                for point in [
                                    &mut bend.origin,
                                    &mut bend.middle1,
                                    &mut bend.middle2,
                                    &mut bend.destination,
                                ] {
                                    point.1 = point.1.abs();
                                }
                            }
                        }
                        let mut seen = Vec::new();
                        beat.notes.retain(|n| {
                            seen.push(n.pitch);
                            seen.iter().filter(|p| **p == n.pitch).count() == 1
                        });
                        if let Some(whammy) = &mut beat.marks.whammy {
                            in_order(whammy);
                        }
                    }
                }
            }
        }
    }
}

/// Leaves the fermatas that are over a beat: only notes and rests can have them.
fn fermatas_on_beats(score: &mut Score) {
    for index in 0..score.master_bars.len() {
        let length = score.bar_length(index);
        let mut starts = Vec::new();
        for staff in score.tracks.iter().flat_map(|t| &t.staves) {
            let voices = &staff.bars[index].voices;
            if voices.iter().all(|v| v.beats.is_empty()) {
                starts.push(Rational::ZERO);
            }
            for voice in voices {
                let mut at = Rational::ZERO;
                for beat in &voice.beats {
                    starts.extend(beat.grace.is_none().then_some(at));
                    at += beat.bar_fill();
                }
            }
        }
        let fermatas = &mut score.master_bars[index].fermatas;
        fermatas.retain(|f| f.offset < length && starts.contains(&f.offset));
    }
}

fn rest_like(beat: &Beat) -> Beat {
    let mut rest = Beat::rest(beat.id, beat.properties());
    rest.grace = None;
    rest.chord = None;
    rest.text.clear();
    rest.lyrics.clear();
    rest
}

/// Points one after the other, not two at once.
fn in_order(bend: &mut Bend) {
    let mut least = 0.0;
    for point in [
        &mut bend.origin,
        &mut bend.middle1,
        &mut bend.middle2,
        &mut bend.destination,
    ] {
        point.0 = (point.0 * 0.9).max(least);
        least = point.0 + 2.0;
    }
}

/// A bend as what is heard: its height every tenth of the note; nothing if it stays at zero.
fn curve(bend: Option<&Bend>) -> Option<Vec<f64>> {
    let points = bend?.semitone_points();
    let at = |x: f64| {
        let after = points.iter().position(|p| p.0 >= x);
        let (last, first) = (points[points.len() - 1], points[0]);
        match after {
            None => last.1,
            Some(0) => first.1,
            Some(i) => {
                let ((a, u), (b, v)) = (points[i - 1], points[i]);
                if b > a {
                    u + (v - u) * (x - a) / (b - a)
                } else {
                    v
                }
            }
        }
    };
    // Not on a point: there a curve can jump.
    let heights: Vec<f64> = (0..10).map(|k| at(f64::from(k) / 10.0 + 0.0537)).collect();
    heights.iter().any(|h| h.abs() > 0.01).then_some(heights)
}

fn same_curve(a: Option<&Bend>, b: Option<&Bend>) -> bool {
    match (curve(a), curve(b)) {
        (None, None) => true,
        (Some(a), Some(b)) => a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 0.03),
        _ => false,
    }
}

/// Texts as XML and the import have them.
fn plain(text: &str) -> String {
    text.trim().to_string()
}

/// One hyphen, right after the syllable.
fn syllable(text: &str) -> String {
    let text = text.trim();
    match text.trim_end_matches('-').trim() {
        "" => text.to_string(),
        word if text.ends_with('-') => format!("{word}-"),
        word => word.to_string(),
    }
}

struct Sung {
    /// The bends and whammy bars, which are compared by their sound.
    curves: Vec<Option<Bend>>,
    text: String,
}

/// What of a staff has to come back, one line per beat.
fn staff_text(track: &Track, staff: &Staff, expected: bool) -> Sung {
    let mut out = String::new();
    let mut curves = Vec::new();
    let drums = track.instrument.kind == InstrumentKind::Drums;
    let piece = |piece: u16| -> &DrumPiece { &track.instrument.drum_pieces[usize::from(piece)] };
    let sound = |pitch: NotePitch| match pitch {
        NotePitch::Drum { piece } => i32::from(piece),
        pitch => fingering::midi_of(&staff.tuning, staff.capo_fret, pitch).unwrap(),
    };
    let mut before: [Vec<i32>; 4] = Default::default();
    for (index, bar) in staff.bars.iter().enumerate() {
        // A tie only continues a note that sounds right before it, as in playback: a bar in
        // which the voice is silent ends it.
        for (slot, before) in before.iter_mut().enumerate() {
            if !bar.voices.iter().any(|v| usize::from(v.slot) == slot) {
                before.clear();
            }
        }
        for voice in &bar.voices {
            let slot = usize::from(voice.slot);
            let shows = |b: &Beat| {
                let chord = b
                    .chord
                    .and_then(|id| staff.chords.iter().find(|c| c.id == id));
                let chord =
                    chord.is_some_and(|c| !plain(&c.name).is_empty() || c.diagram.has_shape());
                let lyrics = b.lyrics.iter().any(|l| !l.trim().is_empty());
                !b.is_rest()
                    || b.marks.golpe.is_some()
                    || chord
                    || !one_line(&b.text).is_empty()
                    || lyrics
            };
            if !voice.beats.iter().any(shows) {
                before[slot].clear();
                continue;
            }
            for beat in &voice.beats {
                let rest = beat.is_rest();
                if rest && beat.grace.is_some() {
                    continue;
                }
                write!(out, "{index}.{slot} {:?} {:?}", beat.duration, beat.grace).unwrap();
                let chord = beat
                    .chord
                    .and_then(|id| staff.chords.iter().find(|c| c.id == id));
                if let Some(chord) = chord {
                    let d = &chord.diagram;
                    let name = plain(&chord.name).replace('♯', "#").replace('♭', "b");
                    if !name.is_empty() || d.has_shape() {
                        let frets = d.has_shape().then_some((&d.frets, d.first_fret.max(1)));
                        write!(out, " chord {name:?} {frets:?}").unwrap();
                        for (index, fret) in d.frets.iter().enumerate().filter(|_| d.has_shape()) {
                            let finger = d.fingers.get(index).copied().flatten();
                            write!(out, " {:?}", fret.and(finger)).unwrap();
                        }
                        let bars = |fret: &&u8| d.barre_span(**fret).is_some_and(|(a, b)| a != b);
                        let bars: std::collections::BTreeSet<_> =
                            d.barres.iter().filter(bars).collect();
                        write!(out, " {bars:?}").unwrap();
                    }
                }
                write!(out, " {:?}", one_line(&beat.text)).unwrap();
                let lyrics: Vec<String> = beat.lyrics.iter().map(|l| syllable(l)).collect();
                let count = lyrics
                    .iter()
                    .rposition(|l| !l.is_empty())
                    .map_or(0, |i| i + 1);
                write!(out, " {:?}", &lyrics[..count]).unwrap();
                let hairpin = beat.marks.hairpin.filter(|_| beat.grace.is_none());
                write!(out, " {hairpin:?}").unwrap();
                let shown = track
                    .notation
                    .shown(track.instrument.kind == InstrumentKind::Fretted);
                // Drums have no octaves, and a tab alone no notes that a sign could move.
                let signs = track.instrument.kind != InstrumentKind::Drums
                    && (shown.standard || !shown.tab);
                let octave = beat.marks.octave.filter(|_| signs);
                write!(out, " {octave:?}").unwrap();
                let golpe = beat.marks.golpe;
                let legato = beat.marks.legato && beat.grace.is_none();
                write!(out, " {golpe:?} legato {legato}").unwrap();
                if rest {
                    out.push('\n');
                    before[slot].clear();
                    continue;
                }
                let stroke = beat.stroke.map(|s| {
                    let kind = match s.kind {
                        StrokeKind::Brush { .. } => "brush",
                        StrokeKind::Pick => "pick",
                        StrokeKind::Arpeggio => "arpeggio",
                    };
                    (s.direction, kind)
                });
                let marks = &beat.marks;
                let slap = marks.slap.filter(|s| *s != Slap::Tap);
                write!(
                    out,
                    " {:?} {stroke:?} {} {:?} {slap:?}",
                    beat.dynamic, marks.tremolo_picking, marks.fade
                )
                .unwrap();
                write!(
                    out,
                    " slashed {} {:?} {:?}",
                    marks.slashed, marks.bar_vibrato, marks.rasgueado
                )
                .unwrap();
                curves.push(marks.whammy);
                let mut now = Vec::new();
                for (nth, note) in beat.notes.iter().enumerate() {
                    let e = &note.effects;
                    now.push(sound(note.pitch));
                    let tied = note.tied && before[slot].contains(&sound(note.pitch));
                    let base = match note.pitch {
                        NotePitch::Fretted { fret, .. } => fret,
                        NotePitch::Pitched { midi } => midi,
                        NotePitch::Drum { .. } => 0,
                    };
                    let trill = e.trill.filter(|_| !drums).map(|to| {
                        let half = to.abs_diff(base) == 1;
                        base + if half { 1 } else { 2 }
                    });
                    let harmonic = e.harmonic.as_ref().map(|h| {
                        let natural = h.kind == "Natural";
                        let fretted = matches!(note.pitch, NotePitch::Fretted { .. });
                        Harmonic {
                            kind: if natural { "Natural" } else { "Artificial" }.to_string(),
                            fret: if natural && fretted {
                                base.into()
                            } else {
                                12.0
                            },
                        }
                    });
                    let tap = nth == 0 && marks.slap == Some(Slap::Tap);
                    let mut slides = e.slide_flags;
                    if slides & slide::LEGATO != 0 {
                        slides &= !slide::SHIFT;
                    }
                    if drums {
                        slides &= !(slide::LEGATO | slide::SHIFT);
                    }
                    match note.pitch {
                        NotePitch::Drum { piece: p } => {
                            let p = piece(p);
                            write!(
                                out,
                                " {:?} {} {}",
                                plain(&p.name),
                                p.staff_line,
                                p.midi_note
                            )
                            .unwrap();
                        }
                        pitch => write!(out, " {pitch:?}").unwrap(),
                    }
                    write!(
                        out,
                        " tied {tied} {} {} {} {} vibrato {:?} accents {} hammer {} tap {} slides {slides} \
                         {harmonic:?} {trill:?} {:?};",
                        e.palm_mute,
                        e.let_ring,
                        e.dead && !drums,
                        e.ghost,
                        // The line after a trill is the trill's.
                        e.vibrato.filter(|_| !(expected && e.trill.is_some())),
                        e.accent_flags & 0x1d,
                        e.hammer_pull && !drums,
                        e.tapped || tap,
                        e.dynamic.filter(|d| *d != beat.dynamic),
                    )
                    .unwrap();
                    curves.push(e.bend.filter(|_| beat.grace.is_none()));
                }
                if beat.grace.is_none() {
                    before[slot].clear();
                }
                before[slot].extend(now);
                out.push('\n');
            }
        }
    }
    Sung { curves, text: out }
}

fn compare(score: &Score, back: &Score) {
    let (a, b) = (&score.meta, &back.meta);
    for field in model::MetaField::ALL {
        assert_eq!(plain(a.get(field)), b.get(field), "{field:?}");
    }
    assert_eq!(score.master_bars.len(), back.master_bars.len());
    for (index, (a, b)) in score.master_bars.iter().zip(&back.master_bars).enumerate() {
        assert_eq!(a.free_time, b.free_time);
        if a.free_time || score.is_pickup(index) {
            assert_eq!(score.bar_length(index), back.bar_length(index));
        } else {
            assert_eq!(a.time_signature, b.time_signature);
        }
        assert_eq!(a.key_signature, b.key_signature);
        assert_eq!(a.repeat_start, b.repeat_start);
        assert_eq!(a.repeat_end.map(|t| t.max(2)), b.repeat_end);
        assert_eq!(a.alternate_endings, b.alternate_endings);
        let targets = |bar: &model::MasterBar| {
            use DirectionTarget::*;
            let all = [Coda, DoubleCoda, Segno, SegnoSegno, Fine];
            all.map(|t| bar.targets.contains(&t))
        };
        assert_eq!(targets(a), targets(b));
        assert_eq!(a.jumps, b.jumps);
        assert_eq!(a.triplet_feel, b.triplet_feel);
        let fermatas = |b: &model::MasterBar| -> Vec<_> {
            b.fermatas.iter().map(|f| (f.offset, f.kind)).collect()
        };
        assert_eq!(fermatas(a), fermatas(b));
        assert_eq!(a.double_bar && a.repeat_end.is_none(), b.double_bar);
    }
    assert_eq!(score.is_pickup(0), back.is_pickup(0));
    let sections = |score: &Score| -> Vec<(usize, String)> {
        let text = |s: &model::Section| one_line(&format!("{} {}", s.letter, s.name));
        let all = score.sections.iter().map(|s| (s.first_bar, text(s)));
        all.filter(|(_, text)| !text.is_empty()).collect()
    };
    assert_eq!(sections(score), sections(back));
    assert_eq!(score.tracks.len(), back.tracks.len());
    for (a, b) in score.tracks.iter().zip(&back.tracks) {
        assert_eq!(a.instrument.kind, b.instrument.kind);
        assert_eq!(
            a.instrument.midi_program.min(127)
                * u8::from(a.instrument.kind != InstrumentKind::Drums),
            b.instrument.midi_program
        );
        assert_eq!(a.staves.len(), b.staves.len());
        let shown = |track: &Track| {
            let fretted = track.instrument.kind == InstrumentKind::Fretted;
            track.notation.shown(fretted)
        };
        assert_eq!(shown(a), shown(b));
        for (x, y) in a.staves.iter().zip(&b.staves) {
            if a.instrument.kind == InstrumentKind::Fretted {
                assert_eq!((&x.tuning, x.capo_fret), (&y.tuning, y.capo_fret));
            }
            if a.instrument.kind != InstrumentKind::Drums && (shown(a).standard || !shown(a).tab) {
                // As written: an instrument that isn't known as a guitar again has a clef with an
                // octave sign instead (and none for three octaves).
                let clefs = |track: &Track, staff: &Staff| -> Vec<_> {
                    let up = track.instrument.written_octave_up();
                    let clefs = staff.bars.iter().map(Bar::bar_clef);
                    clefs.map(|c| (c.clef, c.octaves(up).max(-2))).collect()
                };
                assert_eq!(clefs(a, x), clefs(b, y));
            }
            let signs = |score: &Score, s: &Staff| -> Vec<_> {
                let bars = 0..s.bars.len();
                bars.map(|bar| score.simile(s, bar)).collect()
            };
            assert_eq!(signs(score, x), signs(back, y));
            let (x, y) = (staff_text(a, x, true), staff_text(b, y, false));
            pretty(&x.text, &y.text);
            assert_eq!(x.curves.len(), y.curves.len());
            for (x, y) in x.curves.iter().zip(&y.curves) {
                assert!(same_curve(x.as_ref(), y.as_ref()), "{x:?} {y:?}");
            }
        }
    }
}

/// Shows only the first line that differs.
fn pretty(a: &str, b: &str) {
    for (a, b) in a.lines().zip(b.lines()) {
        assert_eq!(a, b);
    }
    assert_eq!(a.lines().count(), b.lines().count());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn a_song_comes_back(mut score in testgen::score()) {
        tidy(&mut score);
        fermatas_on_beats(&mut score);
        compare(&score, &read(&write(&score)));
    }

    /// Voices that are too long or too short, and rhythms no program writes: what is read once
    /// stays as it is.
    #[test]
    fn any_song_settles(mut score in testgen::score()) {
        // In a pickup bar every beat, and so what is left after it, has a length notes can have,
        // or nothing says where the song goes on. What was read can be shorter than what was
        // written: a voice of rests is left out, and no rests fill the others up to its end if
        // they stop off that grid.
        let sayable = |score: &mut Score| {
            let on_grid = |length: Rational| (length * Rational::integer(128)).den() == 1;
            let staves = score.tracks.iter().flat_map(|t| &t.staves);
            let voices = staves.flat_map(|s| &s.bars[0].voices);
            let mut lengths = voices.flat_map(|v| &v.beats).map(Beat::bar_fill);
            if !on_grid(score.bar_length(0)) || !lengths.all(on_grid) {
                score.master_bars[0].pickup = false;
            }
        };
        sayable(&mut score);
        let mut once = read(&write(&score));
        sayable(&mut once);
        // A fermata over a rest stays when its voice of rests is left out, and then has no rest
        // to be written over.
        fermatas_on_beats(&mut once);
        for staff in once.tracks.iter().flat_map(|t| &t.staves) {
            assert_eq!(staff.bars.len(), once.master_bars.len());
        }
        let twice = read(&write(&once));
        compare(&once, &twice);
    }
}
