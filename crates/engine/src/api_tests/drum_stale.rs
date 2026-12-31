// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes of a drum grid that was read before the last undo: what the song has decides.

use super::drum_grid::{drum_track, engine_kit, grid};
use super::*;

/// A hit with a span is for an empty tile (issue #897): what the song has decides, not what the
/// grid still shows.
#[test]
fn a_fill_leaves_the_hits_that_are_there() {
    let mut engine = Engine::demo();
    let (track, _) = drum_track(&engine);
    let bar = engine.document().score().master_bars[0].id.to_string();
    // A sound the kit lacks, so the bar has none of it; it joins with the first hit.
    let item = |step: [u32; 2], index: u32, level: &str, span: Option<[u32; 2]>| {
        json!({"track": track, "bar": bar, "step": step, "index": index, "piece": 0, "midi": 51,
            "hit": {"dynamic": level}, "span": span})
    };
    let rides = |engine: &Engine| -> Vec<(u64, String)> {
        let g = grid(engine, &track, [1, 16]);
        let mut found: Vec<(u64, String)> = g["hits"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|h| {
                let piece = usize::try_from(h["piece"].as_u64().unwrap()).unwrap();
                h["bar"] == 0 && g["pieces"][piece]["midi"] == 51
            })
            .map(|h| {
                let at = h["step"].as_u64().unwrap();
                (at, h["dynamic"].as_str().unwrap().to_owned())
            })
            .collect();
        found.sort();
        found
    };
    let want = |list: &[(u64, &str)]| -> Vec<(u64, String)> {
        list.iter().map(|&(at, l)| (at, l.to_owned())).collect()
    };
    let first = item([1, 16], 3, "p", None);
    engine.drum_grid_set(&first.to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(3, "p")]));

    // Eighth tiles: the second has the hit, off its start.
    let tile = |index| item([1, 8], index, "f", Some([1, 8]));
    let fill = json!({"track": track, "step": [1, 8], "hits": [tile(0), tile(1), tile(2)]});
    engine.drum_grid_write(&fill.to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(0, "f"), (3, "p"), (4, "f")]));
    undo(&mut engine);
    assert_eq!(rides(&engine), want(&[(3, "p")]));

    // The same for a single one; without a span the hit is set as ever.
    engine.drum_grid_set(&tile(1).to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(3, "p")]));
    engine.drum_grid_set(&tile(2).to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(3, "p"), (4, "f")]));
    let louder = item([1, 16], 3, "ff", None);
    engine.drum_grid_set(&louder.to_string()).unwrap();
    assert_eq!(rides(&engine), want(&[(3, "ff"), (4, "f")]));
}

/// Changing, moving or copying a hit that an undo has taken out does not bring it back (issue #900).
#[test]
fn an_edit_of_a_hit_that_is_gone_writes_nothing() {
    let mut engine = Engine::demo();
    let (track, track_index) = drum_track(&engine);
    let kit = engine_kit(&engine, track_index);
    let bar = engine.document().score().master_bars[0].id.to_string();
    let before = grid(&engine, &track, [1, 16]);
    // A sound the kit lacks (its number is gone too) and one it has, on a step without it.
    let known = &before["pieces"][0];
    let free = (0..16u64)
        .find(|k| {
            let hits = before["hits"].as_array().unwrap();
            !hits
                .iter()
                .any(|h| h["bar"] == 0 && h["piece"] == 0 && h["step"] == *k)
        })
        .unwrap();
    for (piece, midi) in [
        (json!(kit.len()), json!(51)),
        (json!(0), known["midi"].clone()),
    ] {
        let hit = |index: u64, more: Value| {
            let mut item = json!({"track": track, "bar": bar, "step": [1, 16], "index": index,
                "piece": piece, "midi": midi, "voice": 0, "hit": {"dynamic": "ff"}});
            for (key, value) in more.as_object().unwrap() {
                item[key] = value.clone();
            }
            item
        };
        let several =
            |item: &Value| json!({"track": track, "step": [1, 16], "hits": [item]}).to_string();
        let change = hit(free, json!({"existing": true}));
        let from = json!({"bar": bar, "at": [free, 16], "piece": piece, "voice": 0});
        let moved = hit(free, json!({"from": from}));
        engine.drum_grid_set(&change.to_string()).unwrap();
        engine.drum_grid_write(&several(&change)).unwrap();
        engine.drum_grid_write(&several(&moved)).unwrap();
        assert_eq!(grid(&engine, &track, [1, 16]), before);
        assert_eq!(engine_kit(&engine, track_index), kit);

        // Once it is there, both reach it, whatever voice they name.
        for voice in [0, 1] {
            let set = hit(free, json!({"hit": {"dynamic": "p"}}));
            let there = hit(free, json!({"existing": true, "voice": voice}));
            for write in [false, true] {
                engine.drum_grid_set(&set.to_string()).unwrap();
                if write {
                    engine.drum_grid_write(&several(&there)).unwrap();
                } else {
                    engine.drum_grid_set(&there.to_string()).unwrap();
                }
                let now = grid(&engine, &track, [1, 16]);
                let own: Vec<&Value> = now["hits"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|h| h["bar"] == 0 && h["piece"] == piece && h["step"] == free)
                    .collect();
                assert_eq!(own.len(), 1);
                assert_eq!(own[0]["dynamic"], "ff");
                undo(&mut engine);
                undo(&mut engine);
                assert_eq!(grid(&engine, &track, [1, 16]), before);
            }
        }
    }
}
