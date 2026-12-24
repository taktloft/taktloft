// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The track overview (like Guitar Pro's track panel): for every track, which bars it plays
//! in, with the sections above them. Bars of a staff's meter region count for the master bars
//! the region covers.

use model::{Bar, Score, Track};
use serde::Serialize;
use ts_rs::TS;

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
        // A bar with a simile sign plays the notes of the bar it repeats.
        for (index, slot) in bars.iter_mut().enumerate() {
            let sign = score.simile(staff, index).is_some();
            *slot |= sign && score.played_bar(staff, index).is_some_and(plays);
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

/// A section as the overview draws it above the bars.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OverviewSection {
    pub letter: String,
    pub name: String,
    pub first_bar: usize,
    /// How many master bars it covers.
    pub bars: usize,
}

/// A track's row of the overview.
#[derive(Clone, Debug, Serialize, TS)]
pub struct OverviewTrack {
    /// The track's ID, as the JSON API names it (`IdText`): what `moveTrack`, `removeTrack`
    /// and `addTrack.before` take (#575).
    pub id: String,
    pub name: String,
    /// Red, green and blue.
    pub color: [u8; 3],
    /// One character per master bar: `"1"` where the track has notes, else `"0"`.
    pub filled: String,
}

/// The track overview: where each track plays, and the sections (`Engine::overview`).
#[derive(Clone, Debug, Serialize, TS)]
pub struct Overview {
    /// The number of master bars.
    pub bars: usize,
    pub sections: Vec<OverviewSection>,
    pub tracks: Vec<OverviewTrack>,
}

impl Engine {
    /// The overview as [`Overview`] JSON.
    pub fn overview(&self) -> String {
        let score = self.document().score();
        let sections = score
            .sections
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let end = score
                    .sections
                    .get(k + 1)
                    .map_or(score.master_bars.len(), |n| n.first_bar);
                OverviewSection {
                    letter: s.letter.clone(),
                    name: s.name.clone(),
                    first_bar: s.first_bar,
                    bars: end.saturating_sub(s.first_bar),
                }
            })
            .collect();
        let tracks = score
            .tracks
            .iter()
            .map(|t| OverviewTrack {
                id: t.id.to_string(),
                name: t.name.clone(),
                color: t.color,
                filled: filled(score, t),
            })
            .collect();
        crate::to_json(&Overview {
            bars: score.master_bars.len(),
            sections,
            tracks,
        })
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

        // The names of the fields are what the overview panel reads (`Overview`, generated
        // into ui/src/bridge/api.gen.ts).
        let keys = |value: &serde_json::Value| -> Vec<String> {
            value.as_object().unwrap().keys().cloned().collect()
        };
        assert_eq!(keys(&json), ["bars", "sections", "tracks"]);
        assert_eq!(
            keys(&json["sections"][0]),
            ["bars", "firstBar", "letter", "name"]
        );
        assert_eq!(keys(&json["tracks"][0]), ["color", "filled", "id", "name"]);
        assert_eq!(
            json["tracks"][0]["id"].as_str().unwrap(),
            engine.document().score().tracks[0].id.to_string()
        );
        assert_eq!(json["tracks"][0]["color"].as_array().unwrap().len(), 3);

        let blank = Engine::blank("Guitar");
        let json: serde_json::Value = serde_json::from_str(&blank.overview()).unwrap();
        assert_eq!(json["tracks"][0]["filled"], "0".repeat(16));
    }
}
