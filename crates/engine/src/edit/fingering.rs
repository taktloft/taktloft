// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Putting notes onto another instrument: what pitch a note sounds, where on the strings a
//! pitch can be played, and how the notes of a beat are given strings and frets. Paste
//! special (`paste.rs`) uses it for a clip going to another staff, and a track's change of
//! instrument (`crate::tracks`, #523) for the track's own notes.

use model::{Beat, InstrumentKind, NotePitch};

use super::MAX_FRET;

/// What a conversion did to the notes it was given.
#[derive(Default)]
pub(crate) struct Stats {
    /// Notes that were left out: they have no string on the target, or no free one.
    pub dropped: usize,
    /// Notes that moved by octaves into the range of the target.
    pub shifted: usize,
}

impl Stats {
    /// Tells of the notes that were left out or moved by octaves.
    pub(crate) fn notices(&self, notices: &mut Vec<(super::Problem, String)>) {
        if self.dropped > 0 {
            notices.push((super::Problem::NotesDropped, self.dropped.to_string()));
        }
        if self.shifted > 0 {
            notices.push((super::Problem::NotesShifted, self.shifted.to_string()));
        }
    }
}

/// The MIDI pitch a note sounds on a staff.
pub(crate) fn midi_of(tuning: &[u8], capo: u8, pitch: NotePitch) -> Option<i32> {
    match pitch {
        NotePitch::Fretted { string, fret } => tuning
            .get(usize::from(string))
            .map(|&open| i32::from(open) + i32::from(capo) + i32::from(fret)),
        NotePitch::Pitched { midi } => Some(i32::from(midi)),
        NotePitch::Drum { .. } => None,
    }
}

/// The strings of a target staff: where a pitch can be played.
pub(crate) struct Fretboard<'a> {
    pub tuning: &'a [u8],
    pub capo: i32,
}

impl Fretboard<'_> {
    /// Every (string, fret) that sounds `midi`, strings counted from the lowest.
    pub(crate) fn places(&self, midi: i32) -> Vec<(u8, u8)> {
        self.tuning
            .iter()
            .enumerate()
            .filter_map(|(string, &open)| {
                let fret = midi - i32::from(open) - self.capo;
                (0..=i32::from(MAX_FRET))
                    .contains(&fret)
                    .then_some((string as u8, fret as u8))
            })
            .collect()
    }

    /// The pitch moved by octaves into the range of the strings, and whether it moved; `None`
    /// for a staff without strings.
    pub(crate) fn fit(&self, midi: i32) -> Option<(i32, bool)> {
        let low = i32::from(*self.tuning.iter().min()?) + self.capo;
        let high = i32::from(*self.tuning.iter().max()?) + self.capo + i32::from(MAX_FRET);
        let mut fitted = midi;
        while fitted < low {
            fitted += 12;
        }
        while fitted > high {
            fitted -= 12;
        }
        (!self.places(fitted).is_empty()).then_some((fitted, fitted != midi))
    }
}

/// How well strings and frets suit a hand at `hand` (lower is better): few frets apart, low
/// frets, close to where the hand was; a note left out costs more than any of that.
fn cost(chosen: &[Option<(u8, u8)>], hand: Option<f32>) -> f32 {
    let left_out = chosen.iter().filter(|c| c.is_none()).count() as f32 * 1000.0;
    let frets: Vec<f32> = chosen
        .iter()
        .flatten()
        .filter(|c| c.1 > 0)
        .map(|c| f32::from(c.1))
        .collect();
    let span = match (
        frets.iter().copied().reduce(f32::max),
        frets.iter().copied().reduce(f32::min),
    ) {
        (Some(high), Some(low)) => high - low,
        _ => 0.0,
    };
    let height: f32 = frets.iter().sum();
    let away: f32 = hand.map_or(0.0, |h| frets.iter().map(|f| (f - h).abs()).sum());
    left_out + 3.0 * span + 0.2 * height + away
}

/// A string and a fret.
type Place = (u8, u8);

/// The most notes of a beat that are tried in every combination.
const EXHAUSTIVE: usize = 5;

/// A string for every note (its places in `options`), no string twice; `None` for a note
/// that finds none.
pub(crate) fn assign(options: &[Vec<(u8, u8)>], hand: Option<f32>) -> Vec<Option<(u8, u8)>> {
    fn search(
        options: &[Vec<(u8, u8)>],
        hand: Option<f32>,
        chosen: &mut Vec<Option<(u8, u8)>>,
        used: u32,
        best: &mut Option<(f32, Vec<Option<Place>>)>,
    ) {
        let Some(places) = options.get(chosen.len()) else {
            let c = cost(chosen, hand);
            if best.as_ref().is_none_or(|(b, _)| c < *b) {
                *best = Some((c, chosen.clone()));
            }
            return;
        };
        for &(string, fret) in places {
            if used & (1 << string) == 0 {
                chosen.push(Some((string, fret)));
                search(options, hand, chosen, used | (1 << string), best);
                chosen.pop();
            }
        }
        chosen.push(None);
        search(options, hand, chosen, used, best);
        chosen.pop();
    }
    if options.len() <= EXHAUSTIVE {
        let mut best = None;
        search(options, hand, &mut Vec::new(), 0, &mut best);
        return best.map_or_else(|| vec![None; options.len()], |(_, chosen)| chosen);
    }
    // A big chord: one note after the other, each on its best free string.
    let mut used = 0u32;
    options
        .iter()
        .map(|places| {
            let pick = places
                .iter()
                .filter(|p| used & (1 << p.0) == 0)
                .min_by(|a, b| {
                    cost(&[Some(**a)], hand)
                        .partial_cmp(&cost(&[Some(**b)], hand))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .copied();
            if let Some((string, _)) = pick {
                used |= 1 << string;
            }
            pick
        })
        .collect()
}

/// Converts the beats of one staff, in order, to the notes a target staff can play: every note
/// keeps its sounding pitch, moved by whole octaves where the target can't reach it. Pitched
/// targets get [`NotePitch::Pitched`], fretted ones strings and frets chosen by [`assign`]
/// (chords on different strings, a tied note on the string it was on, the hand staying close).
/// Notes that find no place are dropped. Drum notes are left alone: they aren't pitches.
pub(crate) struct Refinger<'a> {
    /// The staff the notes come from: its strings and capo give them their pitch.
    source: (&'a [u8], u8),
    kind: InstrumentKind,
    board: Fretboard<'a>,
    /// Added to every pitch before it is fitted, in semitones.
    shift: i32,
    hand: Option<f32>,
    /// What the beat before sounded on, to keep a tied note on its string.
    previous: Vec<(i32, (u8, u8))>,
}

impl<'a> Refinger<'a> {
    /// A conversion from a staff with `source_tuning` and `source_capo` to `kind`: for
    /// [`InstrumentKind::Fretted`] onto the strings `tuning` with `capo`.
    pub(crate) fn new(
        source_tuning: &'a [u8],
        source_capo: u8,
        kind: InstrumentKind,
        tuning: &'a [u8],
        capo: u8,
        octaves: i8,
    ) -> Self {
        Refinger {
            source: (source_tuning, source_capo),
            kind,
            board: Fretboard {
                tuning,
                capo: i32::from(capo),
            },
            shift: 12 * i32::from(octaves),
            hand: None,
            previous: Vec::new(),
        }
    }

    /// Begins a voice: a tie doesn't reach into the voice before.
    pub(crate) fn start_voice(&mut self) {
        self.previous.clear();
    }

    /// Converts the notes of `beat`, the next one of its voice.
    pub(crate) fn beat(&mut self, beat: &mut Beat, stats: &mut Stats) {
        if beat.notes.is_empty() {
            return;
        }
        // (index of the note, the pitch it gets)
        let mut pitches: Vec<(usize, i32)> = Vec::new();
        let mut gone = Vec::new();
        for (i, note) in beat.notes.iter().enumerate() {
            match midi_of(self.source.0, self.source.1, note.pitch) {
                Some(midi) => {
                    let wanted = midi + self.shift;
                    let fitted = match self.kind {
                        InstrumentKind::Fretted => self.board.fit(wanted),
                        _ => {
                            let mut m = wanted;
                            while m < 0 {
                                m += 12;
                            }
                            while m > 127 {
                                m -= 12;
                            }
                            Some((m, m != wanted))
                        }
                    };
                    match fitted {
                        Some((m, moved)) => {
                            stats.shifted += usize::from(moved);
                            pitches.push((i, m));
                        }
                        None => gone.push(i),
                    }
                }
                None => gone.push(i),
            }
        }
        if self.kind == InstrumentKind::Pitched {
            for &(i, midi) in &pitches {
                beat.notes[i].pitch = NotePitch::Pitched { midi: midi as u8 };
            }
        } else {
            let options: Vec<Vec<(u8, u8)>> = pitches
                .iter()
                .map(|&(i, midi)| {
                    let tied = beat.notes[i].tied;
                    match self.previous.iter().find(|p| tied && p.0 == midi) {
                        Some(&(_, place)) => vec![place],
                        None => self.board.places(midi),
                    }
                })
                .collect();
            let chosen = assign(&options, self.hand);
            let frets: Vec<f32> = chosen
                .iter()
                .flatten()
                .filter(|c| c.1 > 0)
                .map(|c| f32::from(c.1))
                .collect();
            if !frets.is_empty() {
                self.hand = Some(frets.iter().sum::<f32>() / frets.len() as f32);
            }
            self.previous.clear();
            for (&(i, midi), place) in pitches.iter().zip(&chosen) {
                match place {
                    Some((string, fret)) => {
                        beat.notes[i].pitch = NotePitch::Fretted {
                            string: *string,
                            fret: *fret,
                        };
                        self.previous.push((midi, (*string, *fret)));
                    }
                    None => gone.push(i),
                }
            }
        }
        stats.dropped += gone.len();
        let mut index = 0;
        beat.notes.retain(|_| {
            index += 1;
            !gone.contains(&(index - 1))
        });
    }
}
