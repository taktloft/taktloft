// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plugin inserts changing while the music plays.

use super::*;

/// Halves the signal, like a plugin that does something.
struct Half;

impl Processor for Half {
    fn name(&self) -> &str {
        "half"
    }
    fn process(&mut self, _: &[audio::Event], left: &mut [f32], right: &mut [f32]) {
        left.iter_mut()
            .chain(right.iter_mut())
            .for_each(|x| *x *= 0.5);
    }
    fn into_any(self: Box<Self>) -> Box<dyn std::any::Any + Send> {
        self
    }
}

#[test]
fn inserts_change_while_playing_without_allocating() {
    use audio::{Cue, Graph, Insert, InsertChange};

    let score = score("gp5/repeat-close.gp5");
    let plan = Plan::new(&score, 0, &Settings::default()).unwrap();
    let Sound::Guitar(setup) = &plan.instruments[0] else {
        panic!("not a guitar");
    };
    let rate = 48_000;
    let track = Track {
        name: "guitar".into(),
        instrument: Box::new(guitar::GuitarInstrument::new(setup, rate)),
        inserts: Vec::new(),
        sequence: Sequence::default(),
        gain: guitar::GUITAR_GAIN,
    };
    let mut graph = Graph::with_workers(vec![track], Vec::new(), 0);
    let mut sequences = plan.sequences(&score, f64::from(rate), &[0]);
    sequences.truncate(1);
    graph.cue(&mut Cue {
        sequences,
        automation: Default::default(),
        position: 0,
        at: None,
        instruments: Vec::new(),
    });
    graph.set_playing(true);
    graph.start();
    let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
    // Renders `frames` and applies `changes` first, counting what the audio thread allocates
    // (the boxes of the changes are made on the main thread, before).
    let render = |graph: &mut Graph, frames: usize, mut changes: Vec<InsertChange>| {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        audio::set_audio_thread(true);
        let before = audio::audio_thread_allocations();
        for change in &mut changes {
            graph.change_inserts(change);
        }
        for (l, r) in l.chunks_mut(128).zip(r.chunks_mut(128)) {
            graph.render(l, r);
        }
        let allocations = audio::audio_thread_allocations() - before;
        audio::set_audio_thread(false);
        assert_eq!(allocations, 0);
        // The changes leave here, to be freed on this thread.
        drop(changes);
        rms(&l)
    };
    let add = |id| InsertChange::Add {
        track: 0,
        index: usize::MAX,
        insert: Some(Insert::new(id, Box::new(Half))),
    };
    let plain = render(&mut graph, 24_000, Vec::new());
    assert!(plain > 0.005);
    let halved = render(&mut graph, 24_000, vec![add(1)]);
    assert!(halved < plain * 0.9, "{halved} vs {plain}");
    let count = |graph: &Graph| graph.tracks().next().unwrap().inserts.len();
    render(&mut graph, 4_800, vec![add(2), add(3)]);
    assert_eq!(count(&graph), 3);
    let to_front = InsertChange::Move {
        track: 0,
        id: 3,
        to: 0,
    };
    render(&mut graph, 4_800, vec![to_front]);
    let remove = |id| InsertChange::Remove {
        track: 0,
        id,
        removed: None,
    };
    render(&mut graph, 4_800, vec![remove(1), remove(2)]);
    assert_eq!(count(&graph), 1);
}
