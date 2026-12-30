// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text the demo song is written in, close to ASCII tab, and how it becomes beats.
//!
//! A bar is beats with spaces between them; `|` ends a bar, a bar that is only `-` is empty.
//! A beat is `length:notes!marks*times`, everything after the length optional (no notes: a
//! rest):
//!
//! - **length**: `w h q e s` (whole to sixteenth), then `.` for a dot or `3` for a triplet;
//! - **notes**, joined by `+`: `string/fret` (string 1 is the highest, as guitarists count),
//!   a pitch such as `F#4`, or `@name`, a chord of [`SHAPES`]. After a comma come flags, one
//!   character each (see [`flag`]);
//! - **marks**, one character each (see [`mark`]).
//!
//! A drum bar is lanes of sixteenths, `K:x...x... S:....X...`: see [`drum_bar`].

use model::{
    Beat, Bend, Clef, Duration, Dynamic, Hairpin, Harmonic, Id, IdGen, Note, NoteEffects,
    NotePitch, NoteValue, Stroke, StrokeDirection, StrokeKind, Tuplet, Vibrato, articulation,
    slide,
};
use timing::Rational;

/// Chord shapes by name, as (string, fret) with string 1 the highest.
pub const SHAPES: &[(&str, &[(u8, u8)])] = &[
    // Power chords.
    ("E5", &[(6, 0), (5, 2), (4, 2)]),
    ("G5", &[(6, 3), (5, 5), (4, 5)]),
    ("A5", &[(5, 0), (4, 2), (3, 2)]),
    ("B5", &[(5, 2), (4, 4), (3, 4)]),
    ("C5", &[(5, 3), (4, 5), (3, 5)]),
    ("D5", &[(5, 5), (4, 7), (3, 7)]),
    // Open chords.
    ("G", &[(6, 3), (5, 2), (4, 0), (3, 0), (2, 0), (1, 3)]),
    ("D", &[(4, 0), (3, 2), (2, 3), (1, 2)]),
    ("A", &[(5, 0), (4, 2), (3, 2), (2, 2), (1, 0)]),
    ("Am", &[(5, 0), (4, 2), (3, 2), (2, 1), (1, 0)]),
    ("C", &[(5, 3), (4, 2), (3, 0), (2, 1), (1, 0)]),
    ("B7", &[(5, 2), (4, 1), (3, 2), (2, 0), (1, 2)]),
    ("Em", &[(6, 0), (5, 2), (4, 2), (3, 0), (2, 0), (1, 0)]),
    // The verse's stab (Em7 over the bass) and the muted strings between its hits.
    ("stab", &[(3, 7), (2, 8), (1, 7)]),
    ("mute", &[(4, 7), (3, 7), (2, 7)]),
];

type Parsed<T> = Result<T, String>;

pub fn shape(name: &str) -> Option<&'static [(u8, u8)]> {
    SHAPES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// One bar of a track with these strings (lowest first; none: a keyboard).
pub fn bar(ids: &mut IdGen, tuning: &[u8], chords: &[(&str, Id)], text: &str) -> Parsed<Vec<Beat>> {
    let mut beats = Vec::new();
    for token in text.split_whitespace().filter(|t| *t != "-") {
        let (token, times) = match token.split_once('*') {
            Some((t, n)) => (
                t,
                n.parse().map_err(|_| format!("{token}: how many times?"))?,
            ),
            None => (token, 1),
        };
        for _ in 0..times {
            beats.push(beat(ids, tuning, chords, token).map_err(|e| format!("{token}: {e}"))?);
        }
    }
    Ok(beats)
}

fn beat(ids: &mut IdGen, tuning: &[u8], chords: &[(&str, Id)], token: &str) -> Parsed<Beat> {
    let (token, marks) = token.split_once('!').unwrap_or((token, ""));
    let (length, notes) = token.split_once(':').unwrap_or((token, ""));
    let mut beat = rest(ids, duration(length)?);
    for part in notes.split('+').filter(|p| !p.is_empty()) {
        let (what, flags) = part.split_once(',').unwrap_or((part, ""));
        let mut effects = NoteEffects::default();
        for f in flags.chars().filter(|f| *f != '~') {
            flag(&mut effects, f)?;
        }
        for pitch in pitches(tuning, what)? {
            // A natural harmonic is named by the fret it is touched at.
            if let (Some(harmonic), NotePitch::Fretted { fret, .. }) =
                (&mut effects.harmonic, pitch)
            {
                harmonic.fret = if harmonic.kind == "Natural" {
                    fret.into()
                } else {
                    12.0
                };
            }
            beat.notes.push(Note {
                id: ids.next_id(),
                pitch,
                tied: flags.contains('~'),
                effects: effects.clone(),
            });
        }
        if marks.contains('n') {
            let name = what.trim_start_matches('@');
            beat.chord = chords.iter().find(|c| c.0 == name).map(|c| c.1);
        }
    }
    beat.notes.sort_by_key(|n| match n.pitch {
        NotePitch::Fretted { string, .. } => string,
        NotePitch::Pitched { midi } => midi,
        NotePitch::Drum { .. } => 0,
    });
    for m in marks.chars().filter(|m| *m != 'n') {
        mark(&mut beat, m)?;
    }
    Ok(beat)
}

fn duration(text: &str) -> Parsed<Duration> {
    let mut chars = text.chars();
    let value = match chars.next() {
        Some('w') => NoteValue::Whole,
        Some('h') => NoteValue::Half,
        Some('q') => NoteValue::Quarter,
        Some('e') => NoteValue::Eighth,
        Some('s') => NoteValue::Sixteenth,
        _ => return Err("no such length".into()),
    };
    let rest = chars.as_str();
    Ok(Duration {
        value,
        dots: u8::from(rest == "."),
        tuplet: match rest {
            "" | "." => None,
            "3" => Some(Tuplet::new(3, 2)),
            _ => return Err("no such length".into()),
        },
    })
}

/// The notes of `string/fret`, a pitch or a chord, on the track's strings.
fn pitches(tuning: &[u8], what: &str) -> Parsed<Vec<NotePitch>> {
    let on = |string: u8, fret: u8| {
        let string = tuning.len().checked_sub(usize::from(string));
        string.map(|s| NotePitch::Fretted {
            string: s as u8,
            fret,
        })
    };
    if let Some(name) = what.strip_prefix('@') {
        let shape = shape(name).ok_or("no such chord")?;
        return shape
            .iter()
            .map(|&(s, f)| on(s, f).ok_or_else(|| "no such string".to_string()))
            .collect();
    }
    if let Some((string, fret)) = what.split_once('/') {
        let number = |t: &str| t.parse::<u8>().map_err(|e| e.to_string());
        return Ok(vec![
            on(number(string)?, number(fret)?).ok_or("no such string")?,
        ]);
    }
    let midi = midi(what).ok_or("no such pitch")?;
    if tuning.is_empty() {
        return Ok(vec![NotePitch::Pitched { midi }]);
    }
    // A sung line stays in one place of the neck: the highest string from the fifth fret up.
    let string = tuning.iter().rposition(|open| midi >= open + 5);
    let string = string.ok_or("too low for the fifth fret")?;
    let fret = midi - tuning[string];
    Ok(vec![NotePitch::Fretted {
        string: string as u8,
        fret,
    }])
}

/// `C4` is middle C, MIDI note 60.
fn midi(name: &str) -> Option<u8> {
    let step = [
        ("C", 0),
        ("D", 2),
        ("E", 4),
        ("F", 5),
        ("G", 7),
        ("A", 9),
        ("B", 11),
    ]
    .iter()
    .find(|(letter, _)| name.starts_with(letter))?
    .1;
    let rest = name.get(1..)?;
    let (sharp, octave) = match rest.strip_prefix('#') {
        Some(octave) => (1, octave),
        None => (0, rest),
    };
    Some(12 * (octave.parse::<u8>().ok()? + 1) + step + sharp)
}

/// A flag after a note's comma.
fn flag(effects: &mut NoteEffects, flag: char) -> Parsed<()> {
    let harmonic = |kind: &str| {
        Some(Harmonic {
            kind: kind.into(),
            fret: 12.0,
        })
    };
    // In percent of the note and hundredths of a whole tone.
    let bend = |points: &[(f32, f32)]| Bend::from_points(points);
    match flag {
        'm' => effects.palm_mute = true,
        'l' => effects.let_ring = true,
        'x' => effects.dead = true,
        'v' => effects.vibrato = Some(Vibrato::Slight),
        'V' => effects.vibrato = Some(Vibrato::Wide),
        'h' => effects.hammer_pull = true,
        't' => effects.tapped = true,
        '.' => effects.accent_flags |= articulation::STACCATO,
        '>' => effects.accent_flags |= articulation::ACCENT,
        '^' => effects.accent_flags |= articulation::HEAVY_ACCENT,
        's' => effects.slide_flags |= slide::SHIFT,
        'S' => effects.slide_flags |= slide::LEGATO,
        'i' => effects.slide_flags |= slide::IN_FROM_BELOW,
        'o' => effects.slide_flags |= slide::OUT_DOWN,
        'k' => effects.slide_flags |= slide::SCRAPE_DOWN,
        'n' => effects.harmonic = harmonic("Natural"),
        'p' => effects.harmonic = harmonic("Pinch"),
        // A whole tone up; up and back; a blues player's nudge.
        'b' => effects.bend = bend(&[(0.0, 0.0), (25.0, 100.0), (100.0, 100.0)]),
        'r' => {
            effects.bend = bend(&[(0.0, 0.0), (25.0, 100.0), (50.0, 100.0), (75.0, 0.0)]);
        }
        'q' => effects.bend = bend(&[(0.0, 0.0), (60.0, 25.0), (100.0, 25.0)]),
        _ => return Err(format!("no flag {flag}")),
    }
    Ok(())
}

/// A mark after a beat's `!`.
fn mark(beat: &mut Beat, mark: char) -> Parsed<()> {
    let strum = |direction| {
        Some(Stroke {
            direction,
            kind: StrokeKind::Brush {
                length: Rational::ZERO,
                early: 0,
            },
        })
    };
    match mark {
        'd' => beat.stroke = strum(StrokeDirection::Down),
        'u' => beat.stroke = strum(StrokeDirection::Up),
        't' => beat.marks.tremolo_picking = 2,
        '<' => beat.marks.hairpin = Some(Hairpin::Crescendo),
        // A dip of the whammy bar, a whole tone down and back.
        'w' => {
            beat.marks.whammy =
                Bend::from_points(&[(0.0, 0.0), (50.0, -100.0), (60.0, -100.0), (100.0, 0.0)]);
        }
        'p' => beat.dynamic = Dynamic::P,
        'm' => beat.dynamic = Dynamic::MF,
        'f' => beat.dynamic = Dynamic::FF,
        _ => return Err(format!("no mark {mark}")),
    }
    Ok(())
}

fn rest(ids: &mut IdGen, duration: Duration) -> Beat {
    Beat {
        id: ids.next_id(),
        duration,
        grace: None,
        dynamic: Dynamic::F,
        stroke: None,
        marks: Default::default(),
        chord: None,
        lyrics: Vec::new(),
        text: String::new(),
        notes: Vec::new(),
    }
}

/// The drum lanes: letter, name in the kit, staff line and MIDI note (`drums::gm_kit`'s, and
/// two sounds of the Taktloft Rock Kit that General MIDI doesn't have).
pub const DRUMS: &[(char, &str, i8, u8)] = &[
    ('K', "Kick (hit)", 8, 35),
    ('S', "Snare (hit)", 3, 38),
    ('R', "Snare (rim shot)", 3, 38),
    ('H', "Hi-Hat (closed)", -1, 42),
    ('h', "Hi-Hat (half)", -1, 46),
    ('O', "Hi-Hat (open)", -1, 46),
    ('P', "Pedal Hi-Hat (hit)", 9, 44),
    ('D', "Ride (middle)", 0, 51),
    ('B', "Ride (bell)", 0, 53),
    ('C', "Crash high (hit)", -2, 49),
    ('c', "Crash medium (hit)", -1, 57),
    ('N', "High Tom (hit)", 2, 48),
    ('T', "Mid Tom (hit)", 4, 47),
    ('F', "Very Low Tom (hit)", 6, 43),
];

/// One 4/4 bar of drums: per lane a letter of [`DRUMS`] and sixteen steps, `.` for nothing
/// and `o - x + X` for a hit from very soft to very loud.
pub fn drum_bar(ids: &mut IdGen, text: &str) -> Parsed<Vec<Beat>> {
    let mut steps: Vec<Vec<(u16, Dynamic)>> = vec![Vec::new(); 16];
    for lane in text.split_whitespace() {
        let (letter, hits) = lane
            .split_once(':')
            .ok_or_else(|| format!("{lane}: no lane"))?;
        let piece = DRUMS.iter().position(|d| letter.starts_with(d.0));
        let piece = piece.ok_or_else(|| format!("{lane}: no such drum"))? as u16;
        if hits.len() != steps.len() {
            return Err(format!("{lane}: {} steps", hits.len()));
        }
        for (step, hit) in steps.iter_mut().zip(hits.chars()) {
            let dynamic = match hit {
                '.' => continue,
                'o' => Dynamic::PP,
                '-' => Dynamic::P,
                'x' => Dynamic::MF,
                '+' => Dynamic::F,
                'X' => Dynamic::FF,
                _ => return Err(format!("{lane}: no hit {hit}")),
            };
            step.push((piece, dynamic));
        }
    }
    let mut beats = Vec::new();
    // Each quarter is written on its own: a hit lasts until the next one or the quarter's end.
    for quarter in steps.chunks(4) {
        let mut at = 0;
        while at < quarter.len() {
            let after = &quarter[at + 1..];
            let length = 1 + after.iter().take_while(|s| s.is_empty()).count();
            let written = ["s", "e", "e.", "q"][length - 1];
            let mut beat = rest(ids, duration(written)?);
            for &(piece, dynamic) in &quarter[at] {
                beat.notes.push(Note {
                    id: ids.next_id(),
                    pitch: NotePitch::Drum { piece },
                    tied: false,
                    effects: NoteEffects {
                        dynamic: Some(dynamic),
                        ..NoteEffects::default()
                    },
                });
            }
            beats.push(beat);
            at += length;
        }
    }
    Ok(beats)
}

/// The clef a track is written in.
pub fn clef(tuning: &[u8], drums: bool) -> Clef {
    match (drums, tuning.first()) {
        (true, _) => Clef::Neutral,
        (_, Some(..=30)) => Clef::Bass,
        _ => Clef::Treble,
    }
}
