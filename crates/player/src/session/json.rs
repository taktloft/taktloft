// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The status and the settings as the small JSON the UI and the hosts exchange.

use crate::Meters;
use crate::{Settings, Status};

/// `text` as a JSON string.
pub fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The status as JSON for the UI: `{"state":"stopped"}`,
/// `{"state":"countIn","beat":1,"beats":4}` or
/// `{"state":"playing","bar":3,"offset":0.25,"x":123.5}`, with `x` from `playhead_x`
/// (staff spaces from the system start). While playing or counting in, `meters` (if any) adds
/// `,"meters":{"tracks":[0.1234,...],"master":[0.5,0.4]}`: the peak levels since the last poll.
pub fn status_json(
    status: Status,
    playhead_x: impl FnOnce(usize, f64) -> Option<f32>,
    meters: Option<&Meters>,
) -> String {
    let meters = meters.map_or(String::new(), |m| {
        let tracks: Vec<String> = m.tracks.iter().map(|v| format!("{v:.4}")).collect();
        format!(
            r#","meters":{{"tracks":[{}],"master":[{:.4},{:.4}]}}"#,
            tracks.join(","),
            m.master[0],
            m.master[1]
        )
    });
    match status {
        Status::Stopped => r#"{"state":"stopped"}"#.to_string(),
        Status::CountIn { beat, beats } => {
            format!(r#"{{"state":"countIn","beat":{beat},"beats":{beats}{meters}}}"#)
        }
        Status::Playing(cursor) => {
            let x = playhead_x(cursor.bar, cursor.offset)
                .filter(|x| x.is_finite())
                .map_or("null".to_string(), |x| format!("{x:.3}"));
            format!(
                r#"{{"state":"playing","bar":{},"offset":{:.6},"x":{x}{meters}}}"#,
                cursor.bar, cursor.offset
            )
        }
    }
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
            tracks: vec![0.1, 0.5],
            master: [0.25, 1.0],
        }
    }

    #[test]
    fn status_json_adds_the_meters_while_playing_and_counting_in() {
        let status = Status::CountIn { beat: 1, beats: 4 };
        assert_eq!(
            status_json(status, |_, _| None, Some(&meters())),
            r#"{"state":"countIn","beat":1,"beats":4,"meters":{"tracks":[0.1000,0.5000],"master":[0.2500,1.0000]}}"#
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
}
