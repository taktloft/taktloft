// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What plays a track (ADR 0006): the choice of the user ([`SoundChoice`], saved with the
//! song) and how the player turns it into a [`Sound`] for a track, given what it has
//! ([`Available`]: a loaded drum kit, instrument plugins).
//!
//! A track without a stored choice plays its default ([`default_choice`], #482): an electric
//! or acoustic guitar or an electric bass the guitar engine (Taktloft DI; the amp is an insert
//! of an electric's track, issue #382; acoustic guitars play through a body, #344), the
//! acoustic bass the SoundFont (#512), drums
//! the Taktloft Rock Kit unless the loaded kit lacks too many of the track's sounds, and
//! everything else the SoundFont. The UI shows that default as the track's choice; there is no
//! "automatic" for it to pick. A choice that can't be carried out (a kit that isn't loaded, a
//! plugin that isn't installed, a kit on a guitar from a hand-edited file) plays the default,
//! and where that can't be carried out either (no kit), the SoundFont.

use model::{InstrumentKind, NotePitch, Score, Track};

use crate::{Settings, Sound};

/// The sounds a track can be told to play.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SoundChoice {
    /// No choice stored: the track plays its default ([`default_choice`]). Songs saved before
    /// #482 may hold it as `auto`; the UI never sees it, it sees the default.
    #[default]
    Auto,
    /// The General MIDI sound of the SoundFont, whatever the track is.
    SoundFont,
    /// The guitar engine, Taktloft Guitar DI (guitars and basses). The amp is an insert.
    Guitar,
    /// The old word `guitar-clean`, from before the amp was an insert (#382): the guitar
    /// engine without an amp. Only read from old songs, where it tells the migration not to
    /// add the amp; it plays as [`SoundChoice::Guitar`].
    GuitarClean,
    /// The Taktloft Rock Kit (drum tracks).
    Kit,
    /// An instrument plugin, by its catalog key ([`crate::plugin_key`]).
    Plugin(String),
}

impl SoundChoice {
    /// The word for the choice in settings files and the UI's API.
    pub fn kind(&self) -> &'static str {
        match self {
            SoundChoice::Auto => "auto",
            SoundChoice::SoundFont => "soundfont",
            SoundChoice::Guitar => "guitar",
            SoundChoice::GuitarClean => "guitar-clean",
            SoundChoice::Kit => "kit",
            SoundChoice::Plugin(_) => "plugin",
        }
    }

    /// The choice named `kind` (see [`SoundChoice::kind`]); `plugin` is the catalog key that
    /// `plugin` needs. `None` for an unknown word or a plugin without a key.
    pub fn parse(kind: &str, plugin: Option<&str>) -> Option<SoundChoice> {
        Some(match kind {
            "auto" => SoundChoice::Auto,
            "soundfont" => SoundChoice::SoundFont,
            "guitar" => SoundChoice::Guitar,
            "guitar-clean" => SoundChoice::GuitarClean,
            "kit" => SoundChoice::Kit,
            "plugin" => SoundChoice::Plugin(plugin.filter(|k| !k.is_empty())?.to_string()),
            _ => return None,
        })
    }
}

/// How much of a drum track's notes the loaded kit must have a sound for to be its default.
pub const KIT_COVERAGE: f64 = 0.9;

/// What the player has for a plan to choose from.
#[derive(Clone, Debug, Default)]
pub(crate) struct Available {
    /// The keys the loaded drum kit has sounds for (none: no kit).
    pub kit_keys: Option<[bool; 128]>,
    /// The tracks that have an instrument plugin loaded.
    pub plugin_tracks: Vec<usize>,
}

/// The share of the notes of drum track `track` that the kit has a sound for, by kit key
/// ([`playback::drums::drum_key`]); `None` for a track that isn't a drum track. A track
/// without notes counts as fully covered.
pub(crate) fn drum_coverage(track: &Track, keys: &[bool; 128]) -> Option<f64> {
    if track.instrument.kind != InstrumentKind::Drums {
        return None;
    }
    let pieces = &track.instrument.drum_pieces;
    let covered: Vec<bool> = pieces
        .iter()
        .map(|p| keys[usize::from(playback::drums::drum_key(p).min(127))])
        .collect();
    let (mut total, mut have) = (0u64, 0u64);
    for staff in &track.staves {
        let local = staff
            .regions
            .iter()
            .flat_map(|r| r.bars.iter().map(|l| &l.bar));
        for bar in staff.bars.iter().chain(local) {
            for beat in bar.beats() {
                for note in &beat.notes {
                    if let NotePitch::Drum { piece } = note.pitch {
                        total += 1;
                        have +=
                            u64::from(covered.get(usize::from(piece)).copied().unwrap_or(false));
                    }
                }
            }
        }
    }
    Some(if total == 0 {
        1.0
    } else {
        have as f64 / total as f64
    })
}

/// The guitar engine's setup for `track` if it is a guitar or bass, the tracks Taktloft's own
/// guitar sound can play: General MIDI programs 24–39, as in the instrument catalogue (#512). Having strings
/// isn't enough: Guitar Pro gives a tuning to pianos, violins and synths too.
pub(crate) fn guitar_setup(track: &Track) -> Option<::guitar::Setup> {
    if !(24..=39).contains(&track.instrument.midi_program) {
        return None;
    }
    ::guitar::score::setup(track)
}

/// What the guitar engine plays a track with `setup` as: one of [`crate::api::GUITAR_MODELS`].
pub(crate) fn guitar_model(setup: &::guitar::Setup) -> &'static str {
    match (setup.kind, setup.body) {
        (::guitar::Kind::Bass, _) => "bass",
        (_, Some(::guitar::body::Body::Steel)) => "steel",
        (_, Some(::guitar::body::Body::Nylon)) => "nylon",
        (_, None) => "electric",
    }
}

/// The acoustic bass: the DI can play it, but the SoundFont is its default (#512); the
/// guitar engine has no acoustic bass body. Acoustic guitars have one (#344).
fn acoustic_bass(track: &Track) -> bool {
    track.instrument.midi_program == 32
}

/// Whether `track` can play `choice` (the kit's being installed isn't checked here).
pub(crate) fn validate(track: &Track, choice: &SoundChoice) -> Result<(), String> {
    match choice {
        SoundChoice::Guitar | SoundChoice::GuitarClean if guitar_setup(track).is_none() => {
            Err("only guitars and basses can play the guitar sound".into())
        }
        SoundChoice::Kit if track.instrument.kind != InstrumentKind::Drums => {
            Err("only drum tracks can play the drum kit".into())
        }
        _ => Ok(()),
    }
}

/// The amp a guitar or bass track gets by default (issue #382): the preset
/// [`amp::preset_for`] picks from its Guitar Pro effect chain and program; `None` for
/// acoustic and nylon guitars (whatever their program: a "D-Steel" sound on an electric
/// guitar's program is acoustic, #344) and for tracks the guitar engine doesn't play.
pub(crate) fn default_amp(track: &Track) -> Option<amp::Preset> {
    if guitar_setup(track)?.body.is_some() {
        return None;
    }
    amp::preset_for(
        track.instrument.gp_sound.effects.iter().map(String::as_str),
        track.instrument.midi_program,
    )
}

/// The sound `track` plays when nothing is chosen for it (#482): [`SoundChoice::Guitar`] for a
/// guitar (electric, steel-string or nylon, #344) or an electric bass, [`SoundChoice::Kit`] for
/// drums, [`SoundChoice::SoundFont`] for the rest, the acoustic bass included (#512). A
/// drum track that the loaded kit (`kit_keys`) covers below [`KIT_COVERAGE`] defaults to the
/// SoundFont. It is judged whenever it is asked for, not stored: without a loaded kit there is
/// no coverage to judge, so drums show the kit (and play the SoundFont until it is loaded).
pub(crate) fn default_choice(track: &Track, kit_keys: Option<&[bool; 128]>) -> SoundChoice {
    if guitar_setup(track).is_some() && !acoustic_bass(track) {
        return SoundChoice::Guitar;
    }
    if track.instrument.kind != InstrumentKind::Drums {
        return SoundChoice::SoundFont;
    }
    let thin = kit_keys
        .and_then(|keys| drum_coverage(track, keys))
        .is_some_and(|coverage| coverage < KIT_COVERAGE);
    if thin {
        SoundChoice::SoundFont
    } else {
        SoundChoice::Kit
    }
}

/// What plays track `track` of `score` with `settings`, given what is `available`.
pub(crate) fn resolve(
    score: &Score,
    track: usize,
    settings: &Settings,
    available: &Available,
) -> Sound {
    let Some(t) = score.tracks.get(track) else {
        return Sound::SoundFont {
            program: 0,
            bank: 0,
            drums: false,
        };
    };
    let drums = t.instrument.kind == InstrumentKind::Drums;
    let font = Sound::SoundFont {
        program: t.instrument.midi_program,
        bank: t.instrument.midi_bank,
        drums,
    };
    // What `choice` plays on this track now, if it can be carried out.
    let carry_out = |choice: &SoundChoice| match choice {
        SoundChoice::Auto => None,
        SoundChoice::SoundFont => Some(font.clone()),
        SoundChoice::Guitar | SoundChoice::GuitarClean => guitar_setup(t).map(Sound::Guitar),
        SoundChoice::Kit => (drums && available.kit_keys.is_some()).then_some(Sound::Kit),
        SoundChoice::Plugin(_) => available
            .plugin_tracks
            .contains(&track)
            .then_some(Sound::Plugin { track }),
    };
    if let Some(sound) = settings.sounds.get(track).and_then(carry_out) {
        return sound;
    }
    carry_out(&default_choice(t, available.kit_keys.as_ref())).unwrap_or(font)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_round_trip_through_their_words() {
        for choice in [
            SoundChoice::Auto,
            SoundChoice::SoundFont,
            SoundChoice::Guitar,
            SoundChoice::GuitarClean,
            SoundChoice::Kit,
            SoundChoice::Plugin("clap:x:1".into()),
        ] {
            let key = match &choice {
                SoundChoice::Plugin(key) => Some(key.as_str()),
                _ => None,
            };
            assert_eq!(SoundChoice::parse(choice.kind(), key), Some(choice));
        }
        assert_eq!(SoundChoice::parse("plugin", None), None);
        assert_eq!(SoundChoice::parse("plugin", Some("")), None);
        assert_eq!(SoundChoice::parse("harp", None), None);
    }
}
