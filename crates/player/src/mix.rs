// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The mixer as the player and the UI see it: a plain value per track (volume in decibels,
//! pan, mute, solo) and the master volume, in [`MixState`]. The audio side is
//! [`audio::Mixer`], which the player fills from a `MixState` (and the UI changes live
//! through [`MixUpdate`]s).
//!
//! The state belongs to the open song, not to a play: it survives re-compiling the score on
//! every play and rebuilding the graph. It starts from what the file says
//! ([`initial_mix`]) and is reset when another song is opened.

use audio::{MIN_DB, Mixer, db_to_gain};
use model::Score;

/// The loudest a fader goes (a little headroom for quiet tracks).
pub const MAX_DB: f32 = 6.0;

/// Where Guitar Pro's fader is at unity gain: 13 of 16 (the value a new track starts at).
const GP_UNITY: f32 = 0.8;

/// One track's mixer settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackMix {
    /// `MIN_DB` (-60) and below is silence.
    pub volume_db: f32,
    /// -1.0 (left) to 1.0 (right).
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
}

impl Default for TrackMix {
    fn default() -> TrackMix {
        TrackMix {
            volume_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
        }
    }
}

/// The mixer of one song: one entry per score track, the master volume and the level of the
/// metronome's clicks (a preference of the user's, not of the song: it is not saved with it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MixState {
    pub tracks: Vec<TrackMix>,
    pub master_db: f32,
    pub metronome_db: f32,
}

/// A change to one track and/or the master; what is `None` stays as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MixUpdate {
    pub volume_db: Option<f32>,
    pub pan: Option<f32>,
    pub mute: Option<bool>,
    pub solo: Option<bool>,
    pub master_db: Option<f32>,
    pub metronome_db: Option<f32>,
}

/// Decibels of a fader position in Guitar Pro's scale (0.0–1.0): the square-law taper of a
/// MIDI volume controller, 0 dB at 0.8. Unverified: Guitar Pro doesn't document its taper;
/// files seem to start between 0.58 and 0.8 (`knowledge/gp-file-format.md`).
pub fn volume_db_from_fader(fader: f32) -> f32 {
    if fader.is_nan() || fader <= 0.0 {
        return MIN_DB;
    }
    (40.0 * (fader / GP_UNITY).log10()).clamp(MIN_DB, MAX_DB)
}

/// The mixer a song starts with: the volume and pan its file stores per track (0 dB and
/// centred where it stores none), nothing muted or soloed.
pub fn initial_mix(score: &Score) -> MixState {
    MixState {
        tracks: score
            .tracks
            .iter()
            .map(|track| {
                let sound = &track.instrument.gp_sound;
                TrackMix {
                    volume_db: sound.mixer_volume.map_or(0.0, volume_db_from_fader),
                    pan: sound.mixer_pan.unwrap_or(0.0).clamp(-1.0, 1.0),
                    ..TrackMix::default()
                }
            })
            .collect(),
        master_db: 0.0,
        metronome_db: 0.0,
    }
}

impl MixState {
    /// Applies an update to track `track` (ignored if there is none); the master volume of
    /// the update applies whatever the track. Values are held to their ranges.
    pub fn update(&mut self, track: Option<usize>, update: &MixUpdate) {
        if let Some(db) = update.master_db.filter(|v| v.is_finite()) {
            self.master_db = db.clamp(MIN_DB, MAX_DB);
        }
        if let Some(db) = update.metronome_db.filter(|v| v.is_finite()) {
            self.metronome_db = db.clamp(MIN_DB, MAX_DB);
        }
        let Some(t) = track.and_then(|i| self.tracks.get_mut(i)) else {
            return;
        };
        if let Some(db) = update.volume_db.filter(|v| v.is_finite()) {
            t.volume_db = db.clamp(MIN_DB, MAX_DB);
        }
        if let Some(pan) = update.pan.filter(|v| v.is_finite()) {
            t.pan = pan.clamp(-1.0, 1.0);
        }
        if let Some(mute) = update.mute {
            t.mute = mute;
        }
        if let Some(solo) = update.solo {
            t.solo = solo;
        }
    }

    /// Writes the state into the audio mixer: track `i` to channel `i`; channels beyond the
    /// tracks (the metronome) are left alone.
    pub fn apply_to(&self, mixer: &Mixer) {
        for (i, t) in self.tracks.iter().enumerate() {
            mixer.set_volume(i, db_to_gain(t.volume_db));
            mixer.set_pan(i, t.pan);
            mixer.set_mute(i, t.mute);
            mixer.set_solo(i, t.solo);
        }
        mixer.set_master(db_to_gain(self.master_db));
        if mixer.len() > self.tracks.len() {
            mixer.set_volume(self.tracks.len(), db_to_gain(self.metronome_db));
        }
    }

    /// The state as JSON for the UI:
    /// `{"master":0,"metronome":0,"tracks":[{"volume":-1.7,"pan":0,"mute":false,"solo":false},…]}`
    /// (volume, master and metronome in decibels).
    pub fn to_json(&self) -> String {
        let tracks: Vec<String> = self
            .tracks
            .iter()
            .map(|t| {
                format!(
                    r#"{{"volume":{:.2},"pan":{:.3},"mute":{},"solo":{}}}"#,
                    t.volume_db, t.pan, t.mute, t.solo
                )
            })
            .collect();
        format!(
            r#"{{"master":{:.2},"metronome":{:.2},"tracks":[{}]}}"#,
            self.master_db,
            self.metronome_db,
            tracks.join(",")
        )
    }
}

/// An update from the UI's parameters: `volume`, `master` and `metronome` (decibels), `pan` (-1 to 1),
/// `mute` and `solo` (0 or 1). The track is `track`, if given.
pub fn update_from(param: impl Fn(&str) -> Option<f64>) -> (Option<usize>, MixUpdate) {
    let flag = |name: &str| param(name).map(|v| v != 0.0);
    let track = param("track").filter(|t| *t >= 0.0).map(|t| t as usize);
    (
        track,
        MixUpdate {
            volume_db: param("volume").map(|v| v as f32),
            pan: param("pan").map(|v| v as f32),
            mute: flag("mute"),
            solo: flag("solo"),
            master_db: param("master").map(|v| v as f32),
            metronome_db: param("metronome").map(|v| v as f32),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faders_map_to_decibels() {
        assert_eq!(volume_db_from_fader(0.8), 0.0);
        assert!((volume_db_from_fader(0.72) + 1.83).abs() < 0.01);
        assert!((volume_db_from_fader(0.5) + 8.16).abs() < 0.01);
        assert!((volume_db_from_fader(1.0) - 3.88).abs() < 0.01);
        assert_eq!(volume_db_from_fader(0.0), MIN_DB);
        assert_eq!(volume_db_from_fader(f32::NAN), MIN_DB);
    }

    #[test]
    fn updates_change_only_what_they_name_and_stay_in_range() {
        let mut mix = MixState {
            tracks: vec![TrackMix::default(); 2],
            ..MixState::default()
        };
        mix.update(
            Some(1),
            &MixUpdate {
                volume_db: Some(-3.0),
                pan: Some(7.0),
                mute: Some(true),
                ..MixUpdate::default()
            },
        );
        assert_eq!(mix.tracks[0], TrackMix::default());
        assert_eq!(
            mix.tracks[1],
            TrackMix {
                volume_db: -3.0,
                pan: 1.0,
                mute: true,
                solo: false
            }
        );
        mix.update(
            None,
            &MixUpdate {
                master_db: Some(-100.0),
                ..MixUpdate::default()
            },
        );
        assert_eq!(mix.master_db, MIN_DB);
        // A track that doesn't exist, and garbage numbers, change nothing.
        let before = mix.clone();
        mix.update(
            Some(5),
            &MixUpdate {
                volume_db: Some(-1.0),
                ..MixUpdate::default()
            },
        );
        mix.update(
            Some(0),
            &MixUpdate {
                volume_db: Some(f32::NAN),
                pan: Some(f32::INFINITY),
                ..MixUpdate::default()
            },
        );
        assert_eq!(mix, before);
    }

    #[test]
    fn parameters_become_an_update() {
        let params = |name: &str| match name {
            "track" => Some(2.0),
            "volume" => Some(-6.0),
            "mute" => Some(1.0),
            "solo" => Some(0.0),
            _ => None,
        };
        let (track, update) = update_from(params);
        assert_eq!(track, Some(2));
        assert_eq!(update.volume_db, Some(-6.0));
        assert_eq!((update.mute, update.solo), (Some(true), Some(false)));
        assert_eq!((update.pan, update.master_db), (None, None));
    }

    #[test]
    fn json_lists_the_tracks() {
        let mix = MixState {
            tracks: vec![TrackMix {
                volume_db: -1.5,
                pan: 0.25,
                mute: false,
                solo: true,
            }],
            master_db: -3.0,
            metronome_db: -6.0,
        };
        assert_eq!(
            mix.to_json(),
            r#"{"master":-3.00,"metronome":-6.00,"tracks":[{"volume":-1.50,"pan":0.250,"mute":false,"solo":true}]}"#
        );
    }
}
