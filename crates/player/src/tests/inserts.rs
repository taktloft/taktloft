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
    let plan = Plan::new(&score, 0, &di()).unwrap();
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
        keep_notes: false,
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

#[test]
fn the_inserts_go_with_their_tracks_when_tracks_change_places() {
    use crate::AmpSettings;
    use crate::inserts::Inserts;

    let mut inserts = Inserts::new();
    // An amp on each of three tracks and the master, each with its own preset.
    let presets = [
        amp::Preset::Clean,
        amp::Preset::Crunch,
        amp::Preset::HighGain,
    ];
    for (track, preset) in presets.into_iter().enumerate() {
        let insert = inserts
            .load_amp(track, usize::MAX, AmpSettings::preset(preset), 48_000, 0)
            .unwrap();
        inserts.park(insert);
    }
    let insert = inserts
        .load_amp(
            audio::MASTER,
            usize::MAX,
            AmpSettings::preset(amp::Preset::Bass),
            48_000,
            0,
        )
        .unwrap();
    inserts.park(insert);
    let preset_of = |inserts: &Inserts, track: usize| -> Option<AmpSettings> {
        inserts.amps(track).first().map(|(_, s)| *s)
    };
    let clean = AmpSettings::preset(amp::Preset::Clean);
    let crunch = AmpSettings::preset(amp::Preset::Crunch);
    let high = AmpSettings::preset(amp::Preset::HighGain);
    // Track 1 goes to the front, a new track comes in at 2, track 0 is gone:
    // old 0 -> gone, old 1 -> 0, old 2 -> 3.
    inserts.remap_tracks(&[None, Some(0), Some(3)]);
    assert_eq!(preset_of(&inserts, 0), Some(crunch));
    assert_eq!(preset_of(&inserts, 1), None);
    assert_eq!(preset_of(&inserts, 2), None);
    assert_eq!(preset_of(&inserts, 3), Some(high));
    assert!(
        preset_of(&inserts, audio::MASTER).is_some(),
        "the master stays"
    );
    assert_ne!(
        preset_of(&inserts, 0),
        Some(clean),
        "the amp of the removed track is gone"
    );
    assert_eq!(inserts.export().len(), 3);
}

/// The amp delays its sound: on a track the sequence starts early for it, on a bus or
/// the master nothing can, so there the graph has to know.
#[test]
fn an_amp_on_a_bus_or_the_master_tells_the_graph_its_delay() {
    use crate::AmpSettings;
    use crate::inserts::Inserts;

    let mut inserts = Inserts::new();
    let mut reported = |channel| {
        let amp = AmpSettings::preset(amp::Preset::Crunch);
        let insert = inserts.load_amp(channel, 0, amp, 48_000, 0).unwrap();
        let frames = insert.processor.latency_frames();
        (frames, insert.latency, inserts.latency(channel))
    };
    let (_, latency, _) = reported(audio::BUS_BASE);
    assert!(latency > 0);
    for channel in [audio::BUS_BASE + 1, audio::MASTER] {
        assert_eq!(reported(channel).0, Some(latency));
    }
    let (frames, _, lead) = reported(0);
    assert_eq!((frames, lead), (Some(0), latency as usize));
}

/// Effects on an instrument's separate output that is switched on while the music plays: they
/// were parked when the engine started without that strip, and go in with it.
#[test]
fn effects_on_a_strip_switched_on_while_playing_go_in_with_it() {
    use crate::AmpSettings;
    use audio::{FakeDevice, FakeOutputs};

    let score = engine::demo::score();
    let device = FakeDevice::new("speakers", "The speakers", 48_000);
    let request = OutputRequest {
        fake: Some(FakeOutputs::new(vec![device])),
        ..OutputRequest::default()
    };
    let mut player = Player::new(super::swells::sine_font(), request);
    let tracks = score.tracks.len();
    let strip = audio::BUS_BASE + 16;
    let ids = [amp::Preset::Clean, amp::Preset::Crunch].map(|preset| {
        player
            .add_amp(tracks, strip, usize::MAX, AmpSettings::preset(preset))
            .unwrap()
    });
    player.play(&score, 0, &soundfont()).unwrap();
    let parked = |player: &mut Player| {
        let parked = player.inserts.take_parked(strip);
        let ids: Vec<u64> = parked.iter().map(|i| i.id).collect();
        parked.into_iter().for_each(|i| player.inserts.park(i));
        ids
    };
    assert_eq!(parked(&mut player), ids);
    let routes = audio::Routing {
        buses: vec![(strip, 1.0, 1.0)],
        returns: vec![(strip, 0, 0, false)],
        ..Default::default()
    };
    let plan = routes.compile(tracks + 1).unwrap();
    assert!(player.change_routing(plan, routes));
    assert!(parked(&mut player).is_empty(), "in the engine now");
    // The playhead counts what they delay the music by.
    let late: u64 = player.inserts.latency(strip) as u64;
    assert!(late > 0);
    let started = std::time::Instant::now();
    while player.engine.as_ref().unwrap().delay() != late {
        assert!(started.elapsed().as_secs() < 10, "the engine never said");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // And back here with the others when the engine goes.
    player.release_engine();
    assert_eq!(parked(&mut player), ids);
}
