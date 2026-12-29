// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a player varies the notes of any instrument (#606): the humanizer of every track the
//! guitar engine doesn't play (SoundFont, drum kit, plugins). The guitar engine has its own
//! picking hand with more to vary (`guitar::hand`); this one has what every instrument has:
//!
//! - **timing**: where the player sits against the beat (the same for the whole song), how
//!   they rush and drag over a phrase (drift) and how far each note lands from where it
//!   should (scatter); a drummer's pieces each sit a little differently;
//! - **dynamics**: strength drifts over a phrase and varies from note to note;
//! - **strumming**: the notes of one chord don't sound together, but one after the other,
//!   the way a hand crosses strings (plucked instruments) or rolls over keys (keyboards);
//! - **length**: where a player lets go of a note.
//!
//! What an instrument varies, and how far, is its [`Profile`]: a drum hit has no length and
//! no strum, a violin doesn't strum, an organ ignores how hard a key is struck.
//!
//! The sizes are judgement, not measurement, like the guitar's
//! (knowledge/guitar-physical-model.md, "Humanizing"). Everything scales linearly with the
//! track's humanize amount; at 0 there is no [`Humanizer`] at all and the notes play as
//! written.
//!
//! Every variation is drawn from the note's own time and key (and the track's seed, taken
//! from its ID), never from the order the notes are visited in. So a track plays the same
//! every time, from the start or from the middle, in a loop and in an export.

use model::instruments::Family;
use model::{DrumGroup, InstrumentKind, Track};
use technique::noise::{hash, smooth_noise, track_seed};

use crate::PlayedNote;

/// How far, in seconds, a player sits at most ahead of or behind the beat: the same as the
/// guitar's (`guitar::hand`), evenly drawn.
const SITS: f64 = 0.0075;
/// Drift of the timing, in seconds, at the full amount (rushing and dragging), and the period
/// of its random curve.
const DRIFT: f64 = 0.0087;
const DRIFT_PERIOD: f64 = 2.5;
/// Scatter of the timing per note, at the full amount.
const SCATTER: f64 = 0.0044;
/// Share of the strength that drifts and scatters, at the full amount.
const STRENGTH_DRIFT: f64 = 0.05;
const STRENGTH_SCATTER: f64 = 0.08;
/// Share of a note's length that scatters, at the full amount.
const LENGTH_SCATTER: f64 = 0.1;
/// The longest a strum takes whatever the instrument, in seconds.
const STRUM_MAX: f64 = 0.06;

/// What an instrument varies, and how far, as a factor on the sizes above (0 = not at all).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub timing: f64,
    /// Strength.
    pub dynamics: f64,
    /// Where notes end.
    pub length: f64,
    /// Seconds between the notes of one chord at the full amount: 0 for instruments that
    /// can't strum, or that nobody strums.
    pub strum: f64,
    /// Every piece of a kit sits on its own (a drum set, not a pitched instrument).
    pub kit: bool,
}

impl Profile {
    const NONE: Profile = Profile {
        timing: 0.0,
        dynamics: 0.0,
        length: 0.0,
        strum: 0.0,
        kit: false,
    };

    /// The profile of a track's instrument, `None` for sounds nobody plays (sound effects).
    pub fn of(track: &Track) -> Option<Profile> {
        let instrument = &track.instrument;
        if instrument.kind == InstrumentKind::Drums {
            return Some(Profile {
                timing: 1.0,
                dynamics: 1.2,
                kit: true,
                ..Profile::NONE
            });
        }
        let program = instrument.midi_program.min(127);
        let family = Family::ALL[usize::from(program / 8)];
        let profile = match family {
            // A hand rolls a chord by a few milliseconds; the pedal carries the notes.
            Family::Piano => Profile {
                timing: 1.0,
                dynamics: 1.0,
                length: 0.6,
                strum: 0.004,
                ..Profile::NONE
            },
            // Struck bars and bells ring on their own.
            Family::ChromaticPercussion | Family::Percussive => Profile {
                timing: 1.0,
                dynamics: 1.0,
                ..Profile::NONE
            },
            // Pipes sound the same however hard a key is pressed.
            Family::Organ => Profile {
                timing: 0.8,
                dynamics: 0.3,
                length: 1.0,
                ..Profile::NONE
            },
            Family::Guitar => Profile {
                timing: 1.0,
                dynamics: 1.0,
                length: 0.5,
                strum: 0.009,
                ..Profile::NONE
            },
            Family::Bass => Profile {
                timing: 0.8,
                dynamics: 1.0,
                length: 0.5,
                ..Profile::NONE
            },
            Family::Strings => match program {
                // Pizzicato.
                45 => Profile {
                    timing: 1.0,
                    dynamics: 1.0,
                    length: 0.3,
                    ..Profile::NONE
                },
                // The harp, played in sweeps.
                46 => Profile {
                    timing: 1.0,
                    dynamics: 1.0,
                    strum: 0.012,
                    ..Profile::NONE
                },
                // Timpani.
                47 => Profile {
                    timing: 1.0,
                    dynamics: 1.2,
                    ..Profile::NONE
                },
                // Bowed: the bow starts and lifts where the player decides.
                _ => Profile {
                    timing: 1.2,
                    dynamics: 1.0,
                    length: 1.0,
                    ..Profile::NONE
                },
            },
            // Sections spread more than one player.
            Family::Ensemble => Profile {
                timing: 1.4,
                dynamics: 0.8,
                length: 1.0,
                ..Profile::NONE
            },
            Family::Brass | Family::Reed | Family::Pipe => Profile {
                timing: 1.1,
                dynamics: 1.0,
                length: 1.2,
                ..Profile::NONE
            },
            Family::SynthLead => Profile {
                timing: 1.0,
                dynamics: 1.0,
                length: 1.0,
                ..Profile::NONE
            },
            Family::SynthPad | Family::SynthEffects => Profile {
                timing: 1.0,
                dynamics: 0.5,
                length: 0.6,
                ..Profile::NONE
            },
            Family::Ethnic => Profile {
                timing: 1.0,
                dynamics: 1.0,
                length: 0.5,
                // Sitar, banjo, shamisen and koto are plucked in strums.
                strum: if (104..=107).contains(&program) {
                    0.008
                } else {
                    0.0
                },
                ..Profile::NONE
            },
            Family::SoundEffects => return None,
            Family::Drums => Profile {
                timing: 1.0,
                dynamics: 1.2,
                kit: true,
                ..Profile::NONE
            },
        };
        Some(profile)
    }
}

/// How one note differs from what is written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Variation {
    /// Seconds later (positive) or earlier than written; real time, whatever the speed.
    pub shift: f64,
    /// Factor on the velocity.
    pub velocity: f32,
    /// Factor on the length.
    pub length: f64,
}

impl Variation {
    pub const EXACT: Variation = Variation {
        shift: 0.0,
        velocity: 1.0,
        length: 1.0,
    };
}

/// The player of one track.
#[derive(Clone, Copy, Debug)]
pub struct Humanizer {
    /// 0 (exact, then there is no humanizer) to 1, in Adrian mode to 3.
    amount: f64,
    seed: u32,
    profile: Profile,
}

impl Humanizer {
    /// The humanizer of `track`, or `None` where its notes play as written: the amount is 0,
    /// or the instrument isn't played by anyone.
    pub fn new(track: &Track) -> Option<Humanizer> {
        let amount = track.humanize.amount();
        if amount <= 0.0 {
            return None;
        }
        Some(Humanizer {
            amount,
            seed: track_seed(track.id.origin, track.id.counter),
            profile: Profile::of(track)?,
        })
    }

    pub fn profile(&self) -> Profile {
        self.profile
    }

    /// Scatter between −1 and 1, more often small than large (the mean of two uniform draws),
    /// for the draw keyed by `channel` and `i`.
    fn scatter(&self, channel: u32, i: i64) -> f64 {
        (hash(self.seed, channel, i) + hash(self.seed, channel + 1, i)) / 2.0
    }

    /// Where a note's own draws are keyed: its time (to the millisecond) and key.
    fn key_of(note: &PlayedNote) -> i64 {
        (note.beat() * 1000.0).round() as i64 * 256 + i64::from(note.key)
    }

    /// The variations of a part's notes, one for each, in order. The notes are sorted by
    /// start, as [`crate::Part::notes`] are.
    pub fn variations(&self, notes: &[PlayedNote]) -> Vec<Variation> {
        let p = self.profile;
        let a = self.amount;
        let mut out = Vec::with_capacity(notes.len());
        // The notes of a chord (the same start), and where each is in it.
        let mut at = 0;
        while at < notes.len() {
            let start = notes[at].beat();
            let end = notes[at..]
                .iter()
                .position(|n| (n.beat() - start).abs() > 1e-6)
                .map_or(notes.len(), |len| at + len);
            let chord = &notes[at..end];
            let moment = (start * 1000.0).round() as i64;
            // A hand moves as one: the chord shares its timing, with a little of its own
            // for each note.
            let hand = self.scatter(0x401, moment);
            let drift = smooth_noise(self.seed, 1, start / DRIFT_PERIOD);
            let sits = hash(self.seed, 0x200, 0);
            let strum = self.strum(chord, start);
            let strength_drift = smooth_noise(self.seed, 2, start / 4.0);
            for (n, delay) in chord.iter().zip(strum) {
                let key = Self::key_of(n);
                let offset = if p.kit {
                    // Each piece of the kit sits where it does: the hands and feet differ.
                    0.6 * SITS * hash(self.seed, 0x300 + group(n.key), 0)
                } else {
                    SITS * sits
                };
                let timing =
                    offset + DRIFT * drift + SCATTER * (hand + 0.2 * self.scatter(0x402, key));
                let velocity = 1.0
                    + a * p.dynamics
                        * (STRENGTH_DRIFT * strength_drift
                            + STRENGTH_SCATTER * self.scatter(0x10, key));
                out.push(Variation {
                    shift: a * p.timing * timing + delay,
                    velocity: velocity.max(0.05) as f32,
                    length: 1.0 + a * p.length * LENGTH_SCATTER * self.scatter(0x20, key),
                });
            }
            at = end;
        }
        out
    }

    /// The delay of each note of a chord from the first, in seconds (negative before it):
    /// they sound one after the other, low to high on most strokes, high to low on some,
    /// the strum starting a little ahead so that its weight falls on the beat.
    fn strum(&self, chord: &[PlayedNote], start: f64) -> Vec<f64> {
        let gap = self.amount * self.profile.strum;
        // A strum marked in the score is spread already.
        if chord.len() < 2 || gap <= 0.0 || chord.iter().any(|n| n.strum.is_some()) {
            return vec![0.0; chord.len()];
        }
        let moment = (start * 1000.0).round() as i64;
        // Low to high by string where there are strings, else by pitch.
        let mut order: Vec<usize> = (0..chord.len()).collect();
        order.sort_by_key(|&i| (chord[i].string.unwrap_or(0), chord[i].key));
        if hash(self.seed, 0x30, moment) < -0.5 {
            order.reverse();
        }
        // A slower or quicker stroke each time.
        let gap = gap * (1.0 + 0.25 * self.scatter(0x31, moment));
        let total = (gap * (chord.len() - 1) as f64).min(STRUM_MAX);
        let step = total / (chord.len() - 1) as f64;
        let mut delays = vec![0.0; chord.len()];
        for (rank, &i) in order.iter().enumerate() {
            delays[i] = rank as f64 * step - 0.3 * total;
        }
        delays
    }
}

/// The group of a drum sound, as a number (every piece of a group sits together).
fn group(key: u8) -> u32 {
    DrumGroup::ALL
        .iter()
        .position(|g| *g == DrumGroup::of(key, ""))
        .unwrap_or(0) as u32
}

#[cfg(test)]
mod tests;
