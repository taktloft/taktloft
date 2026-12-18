// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn mixer_controls_reach_the_output_smoothly() {
    let mixer = Arc::new(Mixer::new(3));
    mixer.set_solo_exempt(2, true);
    let mut g = mixed(mixer.clone());
    g.set_playing(true);
    // Three tracks at unity.
    assert_eq!(last(&mut g, 64), (3.0, 3.0));
    // Mute track 0: the sum falls over the next samples, then settles at 2.
    mixer.set_mute(0, true);
    let (mut l, mut r) = (vec![0.0; 1024], vec![0.0; 1024]);
    g.render(&mut l, &mut r);
    let mut previous = 3.0;
    for &x in &l {
        assert!((previous - x).abs() <= Ramp::STEP * 1.001, "click");
        previous = x;
    }
    assert_eq!(l[1023], 2.0);
    // Solo track 1: only it and the metronome (track 2) are heard.
    mixer.set_solo(1, true);
    assert_eq!(last(&mut g, 1024), (2.0, 2.0));
    // Track 0 is muted and soloed at once: solo wins.
    mixer.set_solo(0, true);
    assert_eq!(last(&mut g, 1024), (3.0, 3.0));
    mixer.set_solo(0, false);
    mixer.set_solo(1, false);
    mixer.set_mute(0, false);
    // Pan track 1 hard left, halve track 2, master at half.
    mixer.set_pan(1, -1.0);
    mixer.set_volume(2, 0.5);
    mixer.set_master(0.5);
    let (l, r) = last(&mut g, 2048);
    let hard = std::f32::consts::SQRT_2;
    assert!((l - 0.5 * (1.0 + hard + 0.5)).abs() < 1e-5, "{l}");
    assert!((r - 0.5 * (1.0 + 0.0 + 0.5)).abs() < 1e-5, "{r}");
}

#[test]
fn the_mixer_reports_peaks_per_track_and_for_the_master() {
    let mixer = Arc::new(Mixer::new(3));
    mixer.set_volume(1, 0.5);
    mixer.set_pan(2, 1.0);
    mixer.set_mute(0, true);
    let mut g = mixed(mixer.clone());
    g.set_playing(true);
    // Past the ramp from the mute, so the levels are steady.
    last(&mut g, 2048);
    let mut tracks = Vec::new();
    mixer.take_peaks(&mut tracks);
    last(&mut g, 256);
    let master = mixer.take_peaks(&mut tracks);
    // Track 0 is muted: no peak. Track 1 is a unit signal at half volume, centred.
    assert_eq!(tracks[0], [0.0; 2]);
    assert!(
        tracks[1].iter().all(|v| (v - 0.5).abs() < 1e-5),
        "{tracks:?}"
    );
    // Track 2 hard right is +3 dB on the right.
    assert!(
        tracks[2][0] < 1e-5 && (tracks[2][1] - std::f32::consts::SQRT_2).abs() < 1e-5,
        "{tracks:?}"
    );
    // The master output: right has track 1 and track 2, left only track 1.
    assert!((master[0] - 0.5).abs() < 1e-5, "{master:?}");
    assert!(
        (master[1] - (0.5 + std::f32::consts::SQRT_2)).abs() < 1e-5,
        "{master:?}"
    );
    // Read once: nothing new until the next block.
    assert_eq!(mixer.take_peaks(&mut tracks), [0.0, 0.0]);
}

#[test]
fn a_graph_starts_at_the_mixers_values_without_a_ramp() {
    let mixer = Arc::new(Mixer::new(3));
    mixer.set_mute(1, true);
    mixer.set_master(0.5);
    let mut g = mixed(mixer);
    g.set_playing(true);
    let (mut l, mut r) = (vec![0.0; 8], vec![0.0; 8]);
    g.render(&mut l, &mut r);
    assert_eq!(l, vec![0.5 * 2.0; 8]);
}

#[test]
fn additive_solo_opens_only_the_necessary_paths() {
    let mixer = Arc::new(Mixer::new(3));
    let mut g = mixed(mixer.clone());
    let b = crate::BUS_BASE;
    let mut routes = crate::Routing {
        buses: vec![(b, 1., 1.)],
        sends: (0..2)
            .map(|from| crate::AudioSend {
                from,
                to: b,
                insert: None,
                gain: 1.,
                group: true,
                pre: false,
            })
            .collect(),
        ..Default::default()
    };
    g.set_routes(routes.compile(3).unwrap());
    g.set_playing(true);
    mixer.set_solo(0, true);
    assert_eq!(last(&mut g, 2048), (1., 1.));
    mixer.set_solo(2, true);
    assert_eq!(last(&mut g, 2048), (2., 2.));
    mixer.set_solo(0, false);
    mixer.set_solo(2, false);
    routes.solo_buses.push(b);
    g.set_routes(routes.compile(3).unwrap());
    assert_eq!(last(&mut g, 2048), (2., 2.));
    mixer.set_solo(2, true);
    assert_eq!(last(&mut g, 2048), (3., 3.));
}

#[test]
fn parameter_lane_holds_and_interpolates() {
    let lane = crate::PluginLane {
        track: 0,
        insert: Some(20),
        param: 5,
        points: vec![(1., 0.2, 0), (2., 0.4, 3), (3., 1., 1)],
    };
    assert_eq!(lane.value(0.), Some(0.2));
    assert_eq!(lane.value(1.9), Some(0.2));
    assert_eq!(lane.value(2.5), Some(0.7));
    assert_eq!(lane.value(4.), Some(1.));
}
