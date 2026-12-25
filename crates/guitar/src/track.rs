// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which instrument a score's track is, and how its player strikes it.

use model::{InstrumentKind, NotePitch};

use crate::{Kind, Setup};

/// Does the track's player use fingers rather than a pick? Basses and nylon-string guitars
/// do; so does a guitar part whose chords mostly skip strings (fingerstyle: a pick would hit
/// the strings in between). Octave shapes, which skip one string and are played with a pick
/// with the middle string muted, don't count.
pub(crate) fn plays_with_fingers<'a>(
    track: &model::Track,
    bars: impl Iterator<Item = &'a model::Bar>,
) -> bool {
    let name = track.instrument.gp_type.to_lowercase();
    if is_bass(track)
        || track.instrument.midi_program == 24
        || name.contains("nylon")
        || name.contains("classical")
    {
        return true;
    }
    let (mut chords, mut skipping) = (0usize, 0usize);
    for bar in bars {
        for beat in bar.beats() {
            let mut strings: Vec<u8> = beat
                .notes
                .iter()
                .filter(|n| !n.tied)
                .filter_map(|n| match n.pitch {
                    NotePitch::Fretted { string, .. } => Some(string),
                    _ => None,
                })
                .collect();
            strings.sort_unstable();
            strings.dedup();
            let (Some(&low), Some(&high)) = (strings.first(), strings.last()) else {
                continue;
            };
            if strings.len() < 2 {
                continue;
            }
            chords += 1;
            let span = usize::from(high - low) + 1;
            let gaps = span - strings.len();
            if (strings.len() >= 3 && gaps > 0) || gaps >= 2 {
                skipping += 1;
            }
        }
    }
    chords >= 4 && 2 * skipping > chords
}

/// The instrument that plays a fretted track: guitar or bass, its tuning with the capo, and
/// the pickup the file names (Guitar Pro's RSE sound) or the instrument's default. `None` for
/// tracks without strings.
pub fn setup(track: &model::Track) -> Option<Setup> {
    let staff = track.staves.first()?;
    if track.instrument.kind != InstrumentKind::Fretted || staff.tuning.is_empty() {
        return None;
    }
    let kind = if is_bass(track) {
        Kind::Bass
    } else {
        Kind::Guitar
    };
    let tuning = staff
        .tuning
        .iter()
        .map(|&p| p.saturating_add(staff.capo_fret))
        .collect();
    let mut setup = Setup::new(kind, tuning);
    if let Some(pickup) = track.instrument.pickup {
        setup.pickup = pickup;
    }
    if kind == Kind::Guitar {
        setup.body = body(track);
    }
    setup.seed = seed(track);
    Some(setup)
}

/// The body of an acoustic guitar track (#344), `None` for an electric one. Guitar Pro's
/// sound bank says what the track sounds like ("D-Steel", "Nylon-Guitar"), even where the
/// General MIDI program says otherwise; without one, the program does (24 nylon, 25 steel),
/// and a track called a nylon or classical guitar is one.
pub fn body(track: &model::Track) -> Option<crate::Body> {
    use crate::Body;
    let bank = track.instrument.gp_sound.soundbank.to_lowercase();
    let name = track.instrument.gp_type.to_lowercase();
    if bank.contains("nylon") {
        return Some(Body::Nylon);
    }
    if bank.contains("steel") {
        return Some(Body::Steel);
    }
    if !bank.is_empty() {
        return None;
    }
    match track.instrument.midi_program {
        24 => Some(Body::Nylon),
        25 => Some(Body::Steel),
        _ if name.contains("nylon") || name.contains("classical") => Some(Body::Nylon),
        _ => None,
    }
}

/// The seed of everything random about how a track sounds: its instrument
/// ([`Setup::seed`]) and its player ([`crate::score::Options::seed`]). Taken from the track's identity, not
/// its place in the score, so a track sounds the same in every export, after it is moved,
/// and when other tracks are added or removed; and two tracks playing the same part are two
/// different guitarists on two different guitars. Never 0 (the reference instrument).
pub fn seed(track: &model::Track) -> u32 {
    technique::noise::track_seed(track.id.origin, track.id.counter)
}

/// Is this track a bass? General MIDI programs 33–40, or Guitar Pro calls it one.
pub fn is_bass(track: &model::Track) -> bool {
    (32..=39).contains(&track.instrument.midi_program)
        || track.instrument.gp_type.to_lowercase().contains("bass")
}
