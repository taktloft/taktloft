// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes worked out from a drum grid that was read before the song changed (issue #901).

use super::drum_grid::{drum_track, grid};
use super::*;
use crate::edit::Problem;

/// A change names the revision it was worked out from: after any edit, undo or redo since, it is
/// refused and nothing changes; with the song's own revision (or none) it is written.
#[test]
fn a_write_from_an_older_state_is_refused() {
    let mut engine = Engine::demo();
    let (track, _) = drum_track(&engine);
    let bar = engine.document().score().master_bars[0].id.to_string();
    let read = |engine: &Engine| grid(engine, &track, [1, 16]);
    let hit = |level: &str| json!({"bar": bar, "step": [1, 16], "index": 3, "piece": 0, "midi": 51, "hit": {"dynamic": level}});
    let one = |revision: &Value, level: &str| {
        let mut item = hit(level);
        item["track"] = json!(track);
        item["revision"] = revision.clone();
        item.to_string()
    };
    let several = |revision: &Value, hits: Vec<Value>| {
        json!({"track": track, "revision": revision, "step": [1, 16], "hits": hits}).to_string()
    };
    let refused = |result: Result<Vec<u8>, Error>| {
        matches!(result, Err(Error::Rejected(Problem::SongChanged, _)))
    };

    let first = read(&engine)["revision"].clone();
    // Reading changes nothing, nor does a write of nothing: no undo step, the same revision.
    engine.drum_grid_write(&several(&first, vec![])).unwrap();
    assert_eq!(read(&engine)["revision"], first);
    assert!(!engine.document().can_undo());

    engine.drum_grid_set(&one(&first, "p")).unwrap();
    let mut known = vec![first];
    for step in 0..3 {
        let now = read(&engine);
        for old in &known {
            assert_ne!(&now["revision"], old);
            assert!(refused(engine.drum_grid_set(&one(old, "ff"))));
            assert!(refused(
                engine.drum_grid_write(&several(old, vec![hit("ff")]))
            ));
            assert!(refused(engine.drum_grid_write(&several(old, vec![]))));
        }
        assert_eq!(read(&engine), now);
        known.push(now["revision"].clone());
        match step {
            0 => undo(&mut engine),
            1 => redo(&mut engine),
            _ => {}
        }
    }
    let now = read(&engine)["revision"].clone();
    engine
        .drum_grid_write(&several(&now, vec![hit("ff")]))
        .unwrap();
    engine.drum_grid_set(&one(&Value::Null, "f")).unwrap();
}

/// So are a change of an automation lane and one of a track's lanes or the tempo that name an
/// older revision (issue #904).
#[test]
fn an_automation_or_inspector_write_from_an_older_state_is_refused() {
    let mut engine = Engine::demo();
    let (track, _) = drum_track(&engine);
    let score = engine.document().score();
    let bar = score.master_bars[0].id.to_string();
    let staff = score.tracks[0].staves[0].id.to_string();
    let read = |engine: &Engine| -> Value { serde_json::from_str(&engine.automation()).unwrap() };
    let put = |revision: &Value, value: f64| {
        json!({"op": "put", "revision": revision, "target": "masterVolume",
            "points": [{"bar": 0, "offset": [0, 1], "value": value}]})
        .to_string()
    };
    let lanes = |revision: &Value| {
        json!({"target": {"cursor": {"staff": staff, "bar": bar, "voice": 0, "beat": null, "string": 255}},
            "revision": revision, "set": {"track": {"track": track, "drumLanes": [{"midi": 36}]}}})
        .to_string()
    };
    let refused = |result: Result<Vec<u8>, Error>| {
        matches!(result, Err(Error::Rejected(Problem::SongChanged, _)))
    };

    let first = read(&engine)["revision"].clone();
    engine.automation_set(&put(&first, -3.0)).unwrap();
    undo(&mut engine);
    let now = read(&engine);
    assert_ne!(now["revision"], first);
    assert!(refused(engine.automation_set(&put(&first, -6.0))));
    assert!(refused(engine.inspect_set(&lanes(&first))));
    assert_eq!(read(&engine), now);
    engine.inspect_set(&lanes(&now["revision"])).unwrap();
    assert!(refused(engine.automation_set(&put(&now["revision"], -6.0))));
    // Without a revision nothing is checked.
    engine.automation_set(&put(&Value::Null, -6.0)).unwrap();
    engine.inspect_set(&lanes(&Value::Null)).unwrap();
}
