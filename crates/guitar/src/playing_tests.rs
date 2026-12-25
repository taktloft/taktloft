// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the guitar plays wide and whammy-bar vibrato, rasgueados, golpes, pick scrapes and legato
//! slurs (#185).

use super::tests::{FS, bar_of, fretted, quarter, render, rms};
use super::*;
use crate::score::Performance;
use model::{BeatMarks, Golpe, NoteEffects, Rasgueado, Vibrato, slide};

/// (seconds, string, action) of the events `keep` picks.
fn events(perf: &Performance, keep: impl Fn(&Action) -> bool) -> Vec<(f64, u8, Action)> {
    let kept = perf.events.iter().filter(|e| keep(&e.2));
    kept.map(|&(frame, string, action)| (frame as f64 / f64::from(FS), string, action))
        .collect()
}

fn is_pluck(action: &Action) -> bool {
    matches!(action, Action::Pluck { .. })
}

#[test]
fn a_wide_vibrato_is_twice_as_deep_and_the_bar_moves_every_string() {
    let depths = |hand: Option<Vibrato>, bar: Option<Vibrato>| {
        let marks = BeatMarks {
            bar_vibrato: bar,
            ..BeatMarks::default()
        };
        let by_hand = NoteEffects {
            vibrato: hand,
            ..NoteEffects::default()
        };
        let notes = vec![
            fretted(0, 5, by_hand),
            fretted(1, 7, NoteEffects::default()),
        ];
        let perf = bar_of(vec![quarter(marks, notes)]);
        let on = events(
            &perf,
            |a| matches!(a, Action::Vibrato { depth, .. } if *depth > 0.0),
        );
        let off = events(
            &perf,
            |a| matches!(a, Action::Vibrato { depth, .. } if *depth == 0.0),
        );
        assert_eq!(on.len(), off.len(), "every vibrato stops");
        on.into_iter()
            .map(|(_, string, action)| match action {
                Action::Vibrato { depth, .. } => (string, depth),
                _ => unreachable!(),
            })
            .collect::<Vec<_>>()
    };
    // The player varies the depth by up to a fifth.
    let near = |depth: f32, wanted: f32| (depth / wanted - 1.0).abs() <= 0.21;
    let slight = depths(Some(Vibrato::Slight), None);
    assert!(matches!(slight[..], [(0, d)] if near(d, 0.3)), "{slight:?}");
    let wide = depths(Some(Vibrato::Wide), None);
    assert!(matches!(wide[..], [(0, d)] if near(d, 0.6)), "{wide:?}");
    let bar = depths(Some(Vibrato::Slight), Some(Vibrato::Wide));
    assert!(
        matches!(bar[..], [(0, a), (1, b)] if near(a, 0.6) && near(b, 0.6)),
        "{bar:?}"
    );
}

#[test]
fn a_rasgueado_strokes_the_chord_down_and_up_with_the_fingers() {
    let marks = BeatMarks {
        rasgueado: Some(Rasgueado::MiiTriplet),
        ..BeatMarks::default()
    };
    let dead = NoteEffects {
        dead: true,
        ..NoteEffects::default()
    };
    let chord = || {
        let ringing = [0, 1, 2, 3].map(|s| fretted(s, 5, NoteEffects::default()));
        let mut notes = Vec::from(ringing);
        notes.push(fretted(4, 5, dead.clone()));
        notes
    };
    let perf = bar_of(vec![quarter(marks, chord())]);
    let plucks = events(&perf, is_pluck);
    assert_eq!(plucks.len(), 15, "three strokes over five strings");
    let third = 0.5 / 3.0;
    for (k, stroke) in plucks.chunks(5).enumerate() {
        let strings: Vec<u8> = stroke.iter().map(|p| p.1).collect();
        // m and i strike down, the last i up.
        let up = k == 2;
        let order = if up { [4, 3, 2, 1, 0] } else { [0, 1, 2, 3, 4] };
        assert_eq!(strings, order, "stroke {k}");
        assert!((stroke[0].0 - k as f64 * third).abs() < 0.02, "stroke {k}");
        assert!(stroke[4].0 - stroke[0].0 <= 0.5 * third + 1e-3);
        for &(_, string, action) in stroke {
            let Action::Pluck {
                attack,
                upstroke,
                mute,
                ..
            } = action
            else {
                unreachable!()
            };
            assert_eq!((attack, upstroke), (Attack::Finger, up));
            assert_eq!(mute == Mute::Dead, string == 4);
        }
    }
    // Without the mark it is one stroke of the pick.
    let perf = bar_of(vec![quarter(BeatMarks::default(), chord())]);
    let plain = events(&perf, is_pluck);
    assert_eq!(plain.len(), 5);
    let picked = |a: &Action| matches!(a, Action::Pluck { attack, .. } if *attack == Attack::Pick);
    assert!(plain.iter().all(|p| picked(&p.2)));
}

#[test]
fn a_golpe_knocks_also_on_a_rest_and_leaves_the_strings_alone() {
    let golpe = |golpe| BeatMarks {
        golpe: Some(golpe),
        ..BeatMarks::default()
    };
    let note = fretted(0, 5, NoteEffects::default());
    let perf = bar_of(vec![
        quarter(golpe(Golpe::Finger), vec![note]),
        quarter(golpe(Golpe::Thumb), Vec::new()),
    ]);
    let knocks: Vec<(f64, bool)> = events(&perf, |a| matches!(a, Action::Knock { .. }))
        .into_iter()
        .map(|(at, _, action)| (at, matches!(action, Action::Knock { thumb: true, .. })))
        .collect();
    assert_eq!(knocks, [(0.0, false), (0.5, true)]);
    assert_eq!(events(&perf, is_pluck).len(), 1);

    for body in [None, Some(Body::Nylon)] {
        let mut setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
        setup.body = body;
        let knock = Action::Knock {
            velocity: 0.7,
            thumb: false,
        };
        let sound = render(&setup, &[(0.0, 0, knock)], 1.0);
        let start = rms(&sound[..FS as usize / 20]);
        assert!(start > 2e-3, "{body:?}: {start}");
        assert!(rms(&sound[FS as usize / 2..]) < 0.05 * start);
    }
}

#[test]
fn a_pick_scrape_is_noise_instead_of_the_note_until_the_note_ends() {
    let scraped = |flag| NoteEffects {
        slide_flags: flag,
        ..NoteEffects::default()
    };
    let perf = bar_of(vec![
        quarter(
            BeatMarks::default(),
            vec![fretted(0, 5, scraped(slide::SCRAPE_DOWN))],
        ),
        quarter(
            BeatMarks::default(),
            vec![fretted(0, 5, scraped(slide::SCRAPE_UP))],
        ),
    ]);
    assert!(events(&perf, is_pluck).is_empty());
    let scrapes = events(&perf, |a| matches!(a, Action::Scrape { .. }));
    let found: Vec<(bool, bool)> = scrapes
        .iter()
        .map(|&(at, _, action)| match action {
            Action::Scrape { frames, up, .. } => {
                let seconds = f64::from(frames) / f64::from(FS);
                assert!((seconds - 0.5).abs() < 0.02, "{seconds}");
                (at > 0.4, up)
            }
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(found, [(false, false), (true, true)]);

    // It damps the string it is on, and a release stops it.
    let setup = Setup::new(Kind::Guitar, vec![40, 45, 50, 55, 59, 64]);
    let scrape = Action::Scrape {
        velocity: 0.7,
        frames: FS,
        up: true,
    };
    let sound = render(&setup, &[(0.0, 0, scrape), (0.5, 0, Action::Release)], 1.0);
    let part = |from: f64, to: f64| {
        let at = |s: f64| (s * f64::from(FS)) as usize;
        rms(&sound[at(from)..at(to)])
    };
    assert!(part(0.1, 0.4) > 5e-3, "{}", part(0.1, 0.4));
    assert!(part(0.6, 1.0) < 1e-4, "{}", part(0.6, 1.0));
}

#[test]
fn a_legato_slur_is_one_stroke_and_hammers_the_rest() {
    let legato = BeatMarks {
        legato: true,
        ..BeatMarks::default()
    };
    let note = |fret| vec![fretted(0, fret, NoteEffects::default())];
    let attacks = |marks: &BeatMarks, frets: [u8; 4]| -> Vec<Option<Attack>> {
        let [a, b, c, d] = frets;
        let perf = bar_of(vec![
            quarter(marks.clone(), note(a)),
            quarter(marks.clone(), note(b)),
            quarter(BeatMarks::default(), note(c)),
            quarter(BeatMarks::default(), note(d)),
        ]);
        events(&perf, |a| {
            matches!(a, Action::Pluck { .. } | Action::Legato { .. })
        })
        .into_iter()
        .map(|(_, _, action)| match action {
            Action::Legato { attack, .. } => Some(attack),
            _ => None,
        })
        .collect()
    };
    let (hammer, pull) = (Some(Attack::Hammer), Some(Attack::Pull));
    assert_eq!(attacks(&legato, [5, 7, 5, 7]), [None, hammer, pull, None]);
    assert_eq!(
        attacks(&BeatMarks::default(), [5, 7, 5, 7]),
        [None, None, None, None]
    );
    // The same note again can't be hammered on.
    assert_eq!(attacks(&legato, [5, 5, 7, 7]), [None, None, hammer, None]);
}
