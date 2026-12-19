// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The status and the settings as the small JSON the UI and the hosts exchange (the status is
//! a [`PlaybackStatus`], see [`crate::api`]).

use crate::Meters;
use crate::api::{MeterFrame, PlaybackStatus, rounded, to_json};
use crate::{Settings, Status};

/// The status as JSON for the UI (a [`PlaybackStatus`]): `{"state":"stopped"}`,
/// `{"state":"countIn","beat":1,"beats":4}` or
/// `{"state":"playing","bar":3,"offset":0.25,"seconds":7.5,"x":123.5}`, with `x` from `playhead_x`
/// (staff spaces from the system start). While playing or counting in, `meters` (if any) adds
/// `,"meters":{"tracks":[[0.1234,0.25],...],"master":[0.5,0.4]}`: the peak levels since the last poll.
pub fn status_json(
    status: Status,
    playhead_x: impl FnOnce(usize, f64) -> Option<f32>,
    meters: Option<&Meters>,
) -> String {
    let meters = meters.map(|m| MeterFrame {
        drums: (!m.drums.is_empty()).then(|| m.drums.clone()),
        rms: (!m.rms.is_empty()).then(|| m.rms.iter().map(|v| v.map(|x| rounded(x, 7))).collect()),
        bus_rms: (!m.bus_rms.is_empty())
            .then(|| m.bus_rms.iter().map(|v| v.map(|x| rounded(x, 7))).collect()),
        master_rms: (m.master_rms != [0.; 2]).then(|| m.master_rms.map(|x| rounded(x, 7))),
        buses: (!m.buses.is_empty()).then(|| {
            m.buses
                .iter()
                .map(|v| v.map(|sample| rounded(sample, 7)))
                .collect()
        }),
        tracks: m
            .tracks
            .iter()
            .map(|v| v.map(|sample| rounded(sample, 7)))
            .collect(),
        master: m.master.map(|sample| rounded(sample, 7)),
    });
    to_json(&match status {
        Status::Stopped => PlaybackStatus::Stopped,
        Status::CountIn { beat, beats } => PlaybackStatus::CountIn {
            beat,
            beats,
            meters,
        },
        Status::Playing(cursor) => PlaybackStatus::Playing {
            bar: cursor.bar,
            offset: (cursor.offset * 1e6).round() / 1e6,
            seconds: rounded(cursor.seconds, 3).max(0.0),
            x: playhead_x(cursor.bar, cursor.offset)
                .filter(|x| x.is_finite())
                .map(|x| rounded(x, 3)),
            meters,
        },
    })
}

/// Settings from the UI's parameters: `speed` (a factor), `metronome` and `countIn` (0 or 1),
/// `loopFrom` and `loopTo` (master bars, first and last, 0-based).
pub fn settings_from(param: impl Fn(&str) -> Option<f64>) -> Settings {
    let looping = match (param("loopFrom"), param("loopTo")) {
        (Some(a), Some(b)) if a >= 0.0 && b >= a => Some(a as usize..b as usize + 1),
        _ => None,
    };
    Settings {
        speed: param("speed").filter(|s| *s > 0.0).unwrap_or(1.0),
        metronome: param("metronome").is_some_and(|v| v != 0.0),
        count_in: param("countIn").is_some_and(|v| v != 0.0),
        looping,
        ..Settings::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meters() -> Meters {
        Meters {
            drums: vec![],
            buses: vec![],
            rms: vec![],
            bus_rms: vec![],
            master_rms: [0.; 2],
            tracks: vec![[0.1, 0.2], [0.5, 0.0]],
            master: [0.25, 1.0],
        }
    }

    fn read(json: String) -> serde_json::Value {
        serde_json::from_str(&json).unwrap()
    }

    #[test]
    fn status_json_adds_the_meters_while_playing_and_counting_in() {
        let status = Status::CountIn { beat: 1, beats: 4 };
        assert_eq!(
            read(status_json(status, |_, _| None, Some(&meters()))),
            serde_json::json!({"state": "countIn", "beat": 1, "beats": 4,
                "meters": {"tracks": [[0.1,0.2], [0.5,0.0]], "master": [0.25, 1.0]}})
        );
        assert_eq!(
            status_json(status, |_, _| None, None),
            r#"{"state":"countIn","beat":1,"beats":4}"#
        );
        // Stopped has no meters, even if some are passed.
        assert_eq!(
            status_json(Status::Stopped, |_, _| None, Some(&meters())),
            r#"{"state":"stopped"}"#
        );
    }

    #[test]
    fn status_json_gives_the_play_position_and_where_it_is_drawn() {
        let cursor = playback::Cursor {
            occurrence: 2,
            bar: 3,
            offset: 0.25,
            seconds: 7.5,
        };
        assert_eq!(
            status_json(
                Status::Playing(cursor),
                |bar, _| Some(bar as f32 * 10.5),
                None
            ),
            r#"{"state":"playing","bar":3,"offset":0.25,"seconds":7.5,"x":31.5}"#
        );
        // A bar the layout doesn't have: no x, but the key stays (the UI reads null).
        assert_eq!(
            status_json(Status::Playing(cursor), |_, _| None, Some(&meters())),
            r#"{"state":"playing","bar":3,"offset":0.25,"seconds":7.5,"x":null,"meters":{"tracks":[[0.1,0.2],[0.5,0.0]],"master":[0.25,1.0]}}"#
        );
    }
}
