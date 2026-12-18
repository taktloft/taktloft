// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of automation lanes.

use super::*;

fn lanes(engine: &Engine) -> Value {
    serde_json::from_str(&engine.automation()).unwrap()
}

#[test]
fn automation_lanes_are_read_and_written_as_json_with_one_undo_step_each() {
    let mut engine = Engine::demo();
    assert_eq!(lanes(&engine)["lanes"], json!([]));
    let track = score(&engine).tracks[0].id.to_string();
    let points = json!([
        {"bar": 1, "offset": [0, 1], "value": -12.0, "shape": "step"},
        {"bar": 0, "offset": [1, 4], "value": 0.0},
        {"bar": 0, "offset": [3, 4], "value": -3.0, "shape": "sCurve"},
    ]);
    engine
        .automation_set(
            &json!({"op": "add", "target": "trackVolume", "track": track, "points": points})
                .to_string(),
        )
        .unwrap();
    let read = lanes(&engine);
    let lane = &read["lanes"][0];
    assert_eq!(lane["target"], "trackVolume");
    assert_eq!(lane["track"], track.as_str());
    assert_eq!(lane["trackIndex"], 0);
    assert_eq!(
        (lane["min"].clone(), lane["max"].clone()),
        (json!(-100.0), json!(10.0))
    );
    // Ordered by position; the shape defaults to linear.
    let shapes: Vec<&str> = lane["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["shape"].as_str().unwrap())
        .collect();
    assert_eq!(shapes, ["linear", "sCurve", "step"]);
    assert_eq!(lane["points"][1]["offset"], json!([3, 4]));
    assert_eq!(lane["points"][2]["bar"], 1);
    let id = lane["id"].as_str().unwrap().to_string();
    let first = lane["points"][0]["id"].as_str().unwrap().to_string();

    // Set keeps the identity of a point that is given with its ID.
    engine
        .automation_set(
            &json!({"op": "set", "lane": id, "points": [
                {"id": first, "bar": 2, "offset": [1, 2], "value": 1.5, "shape": "exponential"}
            ]})
            .to_string(),
        )
        .unwrap();
    let read = lanes(&engine);
    assert_eq!(read["lanes"][0]["points"][0]["id"], first.as_str());
    assert_eq!(read["lanes"][0]["points"][0]["bar"], 2);
    // Put changes the lane of a target that has one, and adds one for a target that hasn't.
    engine
        .automation_set(
            &json!({"op": "put", "target": "trackVolume", "track": track, "points": []})
                .to_string(),
        )
        .unwrap();
    engine
        .automation_set(
            &json!({"op": "put", "target": "masterVolume",
                "points": [{"bar": 0, "offset": [0, 1], "value": -1.0}]})
            .to_string(),
        )
        .unwrap();
    let read = lanes(&engine);
    assert_eq!(read["lanes"].as_array().unwrap().len(), 2);
    assert_eq!(read["lanes"][0]["points"], json!([]));
    assert_eq!(read["lanes"][1]["target"], "masterVolume");
    assert_eq!(read["lanes"][1]["track"], Value::Null);

    // Every write is one step: undo takes them back one by one.
    undo(&mut engine);
    assert_eq!(lanes(&engine)["lanes"].as_array().unwrap().len(), 1);
    undo(&mut engine);
    assert_eq!(
        lanes(&engine)["lanes"][0]["points"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    undo(&mut engine);
    assert_eq!(
        lanes(&engine)["lanes"][0]["points"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    engine
        .automation_set(&json!({"op": "remove", "lane": id}).to_string())
        .unwrap();
    assert_eq!(lanes(&engine)["lanes"], json!([]));
    undo(&mut engine);
    assert_eq!(
        lanes(&engine)["lanes"][0]["points"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn bad_automation_requests_are_refused_and_change_nothing() {
    let mut engine = Engine::demo();
    let track = score(&engine).tracks[0].id.to_string();
    let before = engine.automation();
    let point = |value: f64, bar: u32, shape: &str| json!([{"bar": bar, "offset": [0, 1], "value": value, "shape": shape}]);
    let bad = [
        json!({"op": "add", "target": "trackVolume", "track": track, "points": point(10.1, 0, "linear")}),
        json!({"op": "add", "target": "trackPan", "track": track, "points": point(-1.5, 0, "linear")}),
        json!({"op": "add", "target": "trackVolume", "track": track, "points": point(0.0, 999, "linear")}),
        json!({"op": "add", "target": "trackVolume", "track": track, "points": point(0.0, 0, "wobble")}),
        json!({"op": "add", "target": "trackVolume", "points": []}),
        json!({"op": "add", "target": "reverb", "points": []}),
        json!({"op": "add", "target": "trackVolume", "track": "1.1", "points": []}),
        json!({"op": "set", "lane": "1.1", "points": []}),
        json!({"op": "remove", "lane": "1.1"}),
        json!({"op": "dance"}),
    ];
    for request in bad {
        assert!(
            engine.automation_set(&request.to_string()).is_err(),
            "{request}"
        );
        assert_eq!(engine.automation(), before, "{request}");
    }
    // A second lane for one target is refused.
    let add = json!({"op": "add", "target": "trackPan", "track": track, "points": []}).to_string();
    engine.automation_set(&add).unwrap();
    assert!(engine.automation_set(&add).is_err());
    assert_eq!(lanes(&engine)["lanes"].as_array().unwrap().len(), 1);
}

#[test]
fn separate_drum_faders_can_be_automated_up_to_ten_db() {
    let mut engine = Engine::demo();
    let track = score(&engine).tracks[3].id.to_string();
    for (key, value) in [(36, 10.), (38, -13.)] {
        engine.automation_set(&json!({"op":"put","target":format!("drumVolume{key}"),"track":track,"points":[{"bar":0,"offset":[0,1],"value":value}]}).to_string()).unwrap();
    }
    let read = lanes(&engine);
    assert_eq!(read["lanes"][0]["target"], "drumVolume36");
    assert_eq!(read["lanes"][1]["points"][0]["value"], -13.);
    assert!(
        engine
            .automation_set(&json!({"op":"add","target":"drumVolume128","track":track}).to_string())
            .is_err()
    );
}
