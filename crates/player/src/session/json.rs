// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The status and the settings as the small JSON the UI and the hosts exchange (the status is
//! a [`PlaybackStatus`], see [`crate::api`]).

use crate::Meters;
use crate::api::{MeterFrame, OutputProblem, PlaybackStatus, TrainerStatus, rounded, to_json};
use crate::{Practice, Settings, Status, Trainer};

/// The status as JSON for the UI (a [`PlaybackStatus`]): `{"state":"stopped"}`,
/// `{"state":"countIn","beat":1,"beats":4,"bar":1,"bars":2,"speed":1.0}` or
/// `{"state":"playing","bar":3,"offset":0.25,"seconds":7.5,"x":123.5,"beat":2,"beats":4,"speed":1.0}`
/// (`practice`, with `"trainer":{"step":1,"steps":9,"pass":1,"passes":2}` if there is one), with `x` from `playhead_x`
/// (staff spaces from the system start). While playing or counting in, `meters` (if any) adds
/// `,"meters":{"tracks":[[0.1234,0.25],...],"master":[0.5,0.4]}`: the peak levels since the last poll. While playing, `output` says that the
/// output isn't the one chosen.
pub fn status_json(
    status: Status,
    practice: Option<Practice>,
    playhead_x: impl FnOnce(usize, f64) -> Option<f32>,
    meters: Option<&Meters>,
    output: Option<OutputProblem>,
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
    let Practice {
        speed,
        beat,
        beats,
        trainer,
    } = practice.unwrap_or(Practice {
        speed: 1.0,
        beat: 1,
        beats: 1,
        trainer: None,
    });
    let speed = rounded(speed, 4);
    let trainer = trainer.map(|t| TrainerStatus {
        step: t.step,
        steps: t.steps,
        pass: t.pass,
        passes: t.passes,
    });
    to_json(&match status {
        Status::Stopped => PlaybackStatus::Stopped,
        Status::CountIn {
            beat,
            beats,
            bar,
            bars,
        } => PlaybackStatus::CountIn {
            beat,
            beats,
            bar,
            bars,
            speed,
            trainer,
            meters,
        },
        Status::Playing(cursor) => PlaybackStatus::Playing {
            bar: cursor.bar,
            offset: (cursor.offset * 1e6).round() / 1e6,
            seconds: rounded(cursor.seconds, 3).max(0.0),
            x: playhead_x(cursor.bar, cursor.offset)
                .filter(|x| x.is_finite())
                .map(|x| rounded(x, 3)),
            beat,
            beats,
            speed,
            trainer,
            meters,
            output,
        },
    })
}

/// Settings from the UI's parameters: `speed` (a factor), `metronome` (0 or 1), `countIn` (how
/// many bars) and `silentCountIn` (0 or 1), the speed trainer's `trainerFrom`, `trainerTo` and
/// `trainerStep` (factors), `trainerRepeats` and `trainerAt` (the step to go to, from 0),
/// `loopFrom` and `loopTo` (master bars, first and last, 0-based).
pub fn settings_from(param: impl Fn(&str) -> Option<f64>) -> Settings {
    let looping = match (param("loopFrom"), param("loopTo")) {
        (Some(a), Some(b)) if a >= 0.0 && b >= a => Some(a as usize..b as usize + 1),
        _ => None,
    };
    Settings {
        speed: param("speed").filter(|s| *s > 0.0).unwrap_or(1.0),
        trainer: param("trainerFrom")
            .zip(param("trainerTo"))
            .map(|(from, to)| Trainer {
                from,
                to,
                step: param("trainerStep").unwrap_or(0.05),
                repeats: param("trainerRepeats").map_or(1, |n| n.clamp(1.0, 99.0) as u32),
                at: param("trainerAt").map(|n| n as u32),
            }),
        metronome: param("metronome").is_some_and(|v| v != 0.0),
        count_in: param("countIn").map_or(0, |n| n.clamp(0.0, 4.0) as u32),
        silent_count_in: param("silentCountIn").is_some_and(|v| v != 0.0),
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
        let status = Status::CountIn {
            beat: 1,
            beats: 4,
            bar: 2,
            bars: 2,
        };
        assert_eq!(
            read(status_json(
                status,
                None,
                |_, _| None,
                Some(&meters()),
                None
            )),
            serde_json::json!({"state": "countIn", "beat": 1, "beats": 4, "bar": 2, "bars": 2, "speed": 1.0,
                "meters": {"tracks": [[0.1, 0.2], [0.5, 0.0]], "master": [0.25, 1.0]}})
        );
        assert_eq!(
            status_json(status, None, |_, _| None, None, None),
            r#"{"state":"countIn","beat":1,"beats":4,"bar":2,"bars":2,"speed":1.0}"#
        );
        // Stopped has no meters, even if some are passed.
        assert_eq!(
            status_json(Status::Stopped, None, |_, _| None, Some(&meters()), None),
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
        let practice = Practice {
            speed: 0.7,
            beat: 3,
            beats: 4,
            trainer: Some(crate::TrainerPlace {
                step: 3,
                steps: 9,
                pass: 2,
                passes: 2,
            }),
        };
        assert_eq!(
            status_json(
                Status::Playing(cursor),
                Some(practice),
                |bar, _| Some(bar as f32 * 10.5),
                None,
                None
            ),
            r#"{"state":"playing","bar":3,"offset":0.25,"seconds":7.5,"x":31.5,"beat":3,"beats":4,"speed":0.7,"trainer":{"step":3,"steps":9,"pass":2,"passes":2}}"#
        );
        // A bar the layout doesn't have: no x, but the key stays (the UI reads null).
        assert_eq!(
            status_json(
                Status::Playing(cursor),
                Some(practice),
                |_, _| None,
                Some(&meters()),
                None
            ),
            r#"{"state":"playing","bar":3,"offset":0.25,"seconds":7.5,"x":null,"beat":3,"beats":4,"speed":0.7,"trainer":{"step":3,"steps":9,"pass":2,"passes":2},"meters":{"tracks":[[0.1,0.2],[0.5,0.0]],"master":[0.25,1.0]}}"#
        );
        // Not on the output the user chose (#203).
        let problem = OutputProblem {
            kind: "device",
            wanted: "Headphones".to_string(),
            device: "Speakers".to_string(),
        };
        assert_eq!(
            status_json(
                Status::Playing(cursor),
                Some(practice),
                |_, _| None,
                None,
                Some(problem)
            ),
            r#"{"state":"playing","bar":3,"offset":0.25,"seconds":7.5,"x":null,"beat":3,"beats":4,"speed":0.7,"trainer":{"step":3,"steps":9,"pass":2,"passes":2},"output":{"kind":"device","wanted":"Headphones","device":"Speakers"}}"#
        );
    }

    #[test]
    fn settings_come_from_the_uis_parameters() {
        let of = |given: &[(&str, f64)]| {
            settings_from(|name| given.iter().find(|(n, _)| *n == name).map(|(_, v)| *v))
        };
        assert_eq!(of(&[]), Settings::default());
        let all = of(&[
            ("speed", 0.6),
            ("metronome", 1.0),
            ("countIn", 2.0),
            ("silentCountIn", 1.0),
            ("trainerFrom", 0.6),
            ("trainerTo", 1.0),
            ("trainerStep", 0.1),
            ("trainerRepeats", 3.0),
            ("trainerAt", 2.0),
        ]);
        let trainer = Trainer {
            from: 0.6,
            to: 1.0,
            step: 0.1,
            repeats: 3,
            at: Some(2),
        };
        let expected = Settings {
            speed: 0.6,
            metronome: true,
            count_in: 2,
            silent_count_in: true,
            trainer: Some(trainer),
            ..Settings::default()
        };
        assert_eq!(all, expected);
        // At most four bars are counted in.
        assert_eq!(of(&[("countIn", 9.0)]).count_in, 4);
        assert_eq!(of(&[("trainerFrom", 0.6)]).trainer, None);
    }
}
