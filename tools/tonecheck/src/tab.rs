// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The étude as ASCII tab, to type it into Guitar Pro for the comparison.

use guitar::etude::Phrase;
use model::{NotePitch, NoteValue, Score};

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

fn duration_name(value: NoteValue) -> (&'static str, usize) {
    match value {
        NoteValue::Whole => ("w", 17),
        NoteValue::Half => ("h", 9),
        NoteValue::Quarter => ("q", 5),
        NoteValue::Eighth => ("e", 3),
        NoteValue::Sixteenth => ("s", 3),
        _ => ("t", 3),
    }
}

/// The tab of one phrase: annotation lines (PM, let ring), strings (highest first) and the
/// rhythm.
pub fn phrase(score: &Score, phrase: &Phrase) -> String {
    let track = &score.tracks[phrase.track];
    let staff = &track.staves[0];
    let strings = staff.tuning.len();
    let mut lines: Vec<String> = vec![String::new(); strings + 3];
    let label = |pitch: u8| format!("{:<3}", NAMES[usize::from(pitch % 12)]);
    lines[0].push_str("   ");
    lines[1].push_str("   ");
    for (row, &pitch) in staff.tuning.iter().rev().enumerate() {
        lines[row + 2].push_str(&label(pitch));
    }
    lines[strings + 2].push_str("   ");
    for bar in phrase.bars.clone() {
        for line in lines.iter_mut().skip(2).take(strings) {
            line.push('|');
        }
        for i in [0, 1, strings + 2] {
            lines[i].push(' ');
        }
        for beat in staff.bars[bar].beats() {
            let (name, base) = duration_name(beat.duration.value);
            let mut cells = vec![String::new(); strings];
            let (mut pm, mut ring) = (false, false);
            for note in &beat.notes {
                let NotePitch::Fretted { string, fret } = note.pitch else {
                    continue;
                };
                let fx = &note.effects;
                pm |= fx.palm_mute;
                ring |= fx.let_ring;
                let mut text = if fx.dead {
                    "x".to_string()
                } else if fx.harmonic.is_some() {
                    format!("<{fret}>")
                } else if fx.ghost {
                    format!("({fret})")
                } else {
                    fret.to_string()
                };
                if let Some(b) = fx.bend {
                    text.push_str(if b.destination.1 == 0.0 { "br" } else { "b" });
                }
                if fx.hammer_pull {
                    text.push('h');
                }
                if fx.slide_flags & 3 != 0 {
                    text.push('/');
                }
                if fx.vibrato.is_some() {
                    text.push('~');
                }
                if fx.accent_flags & 0x08 != 0 {
                    text.push('>');
                }
                cells[strings - 1 - usize::from(string)] = text;
            }
            let width = cells
                .iter()
                .map(String::len)
                .max()
                .unwrap_or(0)
                .max(base - 1)
                + 1;
            for (row, cell) in cells.iter().enumerate() {
                lines[row + 2].push_str(&format!("{cell:-<width$}"));
            }
            lines[0].push_str(&format!("{:<width$}", if pm { "PM" } else { "" }));
            lines[1].push_str(&format!("{:<width$}", if ring { "LR" } else { "" }));
            let dotted = if beat.duration.dots > 0 { "." } else { "" };
            lines[strings + 2].push_str(&format!("{:<width$}", format!("{name}{dotted}")));
        }
    }
    for line in lines.iter_mut().skip(2).take(strings) {
        line.push('|');
    }
    let tuning: Vec<&str> = staff
        .tuning
        .iter()
        .map(|&p| NAMES[usize::from(p % 12)])
        .collect();
    let mut out = format!(
        "{} — track \"{}\" ({} strings, {}), bars {}–{}\n",
        phrase.name,
        track.name,
        strings,
        tuning.join(" "),
        phrase.bars.start + 1,
        phrase.bars.end
    );
    for line in lines {
        if !line.trim().is_empty() {
            out.push_str(line.trim_end());
            out.push('\n');
        }
    }
    out
}

/// What the marks mean.
pub const LEGEND: &str = "\
Tempo 100 BPM, 4/4, dynamic f. Rhythm: w h q e s = whole … 16th.
Marks: h hammer-on/pull-off to the next note, / legato slide to the next note, b full bend,
br full bend and release, ~ vibrato, > accent, x dead note, (n) ghost note, <n> natural
harmonic, PM palm mute, LR let ring.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_every_phrase() {
        let score = guitar::etude::score();
        for p in guitar::etude::phrases() {
            let tab = phrase(&score, &p);
            let strings = score.tracks[p.track].staves[0].tuning.len();
            assert_eq!(
                tab.lines().filter(|l| l.contains('|')).count(),
                strings,
                "{tab}"
            );
        }
    }
}
