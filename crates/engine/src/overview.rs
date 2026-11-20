// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The track overview (like Guitar Pro's track panel): for every track, which bars it plays
//! in, with the sections above them. Bars of a staff's meter region count for the master bars
//! the region covers.

use model::{Bar, Score, Track};
use serde_json::{Value, json};

use crate::Engine;

/// Whether a bar has a note (rests don't count).
fn plays(bar: &Bar) -> bool {
    bar.beats().any(|beat| !beat.notes.is_empty())
}

/// One character per master bar: `1` where the track plays, else `0`.
fn filled(score: &Score, track: &Track) -> String {
    let mut bars = vec![false; score.master_bars.len()];
    for staff in &track.staves {
        for (index, bar) in staff.bars.iter().enumerate() {
            if let Some(slot) = bars.get_mut(index) {
                *slot |= plays(bar);
            }
        }
        for region in &staff.regions {
            let (Some(first), Some(last)) = (
                score.master_bar_index(region.first_bar),
                score.master_bar_index(region.last_bar),
            ) else {
                continue;
            };
            let any = region.bars.iter().any(|local| plays(&local.bar));
            // A region replaces the staff's own bars of its range.
            for slot in bars.iter_mut().take(last + 1).skip(first) {
                *slot = any;
            }
        }
    }
    bars.iter().map(|&b| if b { '1' } else { '0' }).collect()
}

impl Engine {
    /// The overview as JSON: `{"bars": n, "sections": [{"letter","name","firstBar","bars"}],
    /// "tracks": [{"name","color":[r,g,b],"filled":"0110…"}]}`, `filled` with one character
    /// per master bar.
    pub fn overview(&self) -> String {
        let score = self.document().score();
        let sections: Vec<Value> = score
            .sections
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let end = score
                    .sections
                    .get(k + 1)
                    .map_or(score.master_bars.len(), |n| n.first_bar);
                json!({
                    "letter": s.letter,
                    "name": s.name,
                    "firstBar": s.first_bar,
                    "bars": end.saturating_sub(s.first_bar),
                })
            })
            .collect();
        let tracks: Vec<Value> = score
            .tracks
            .iter()
            .map(|t| json!({ "name": t.name, "color": t.color, "filled": filled(score, t) }))
            .collect();
        json!({ "bars": score.master_bars.len(), "sections": sections, "tracks": tracks })
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use crate::Engine;

    #[test]
    fn the_overview_shows_where_each_track_plays() {
        let engine = Engine::demo();
        let json: serde_json::Value = serde_json::from_str(&engine.overview()).unwrap();
        assert_eq!(json["bars"], 32);
        assert_eq!(json["sections"].as_array().unwrap().len(), 4);
        assert_eq!(json["sections"][2]["name"], "Odd part");
        let filled: Vec<&str> = json["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["filled"].as_str().unwrap())
            .collect();
        assert_eq!(filled.len(), 4);
        // Guitar 1 plays everywhere; guitar 2's 7/8 region counts for bars 17 to 23.
        assert_eq!(filled[0], "1".repeat(32));
        assert_eq!(&filled[1][16..23], "1111111");
        assert_eq!(filled[1].len(), 32);

        let blank = Engine::blank("Guitar");
        let json: serde_json::Value = serde_json::from_str(&blank.overview()).unwrap();
        assert_eq!(json["tracks"][0]["filled"], "0".repeat(16));
    }
}
