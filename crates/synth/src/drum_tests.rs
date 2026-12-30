// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drums of a SoundFont kit one by one (#695), on a font built in the test: a looped sine
//! on every key.

use std::sync::Arc;

use audio::{Event, EventKind, Processor};

use crate::modulator_tests::{SAMPLE_MODES, sound_font};
use crate::{ChannelProgram, SoundFontInstrument};

const KICK: u8 = 36;
const SNARE: u8 = 38;
const FRAMES: usize = 1000;

fn kit() -> SoundFontInstrument {
    let font = Arc::new(sound_font(&[], &[], &[(SAMPLE_MODES, 1)]));
    let program = ChannelProgram {
        channel: 9,
        bank: 128,
        program: 0,
    };
    SoundFontInstrument::new("kit", &font, 44100, &[program]).unwrap()
}

fn hit(frame: u32, key: u8) -> Event {
    Event {
        frame,
        kind: EventKind::NoteOn {
            channel: 9,
            key,
            velocity: 0.9,
        },
    }
}

fn render(kit: &mut SoundFontInstrument, events: &[Event]) -> Vec<f32> {
    let (mut l, mut r) = (vec![0.0; FRAMES], vec![0.0; FRAMES]);
    kit.process(events, &mut l, &mut r);
    l
}

fn energy(x: &[f32]) -> f32 {
    x.iter().map(|s| s * s).sum()
}

#[test]
fn each_drum_has_its_own_gain_and_level() {
    let mut both = kit();
    render(&mut both, &[hit(0, KICK), hit(100, SNARE)]);
    let full = both.drum_levels().unwrap()[usize::from(SNARE)][0][0];
    assert!(full > 0.0);

    let mut quiet = kit();
    let mut gains = [1.0; 128];
    gains[usize::from(SNARE)] = 0.5;
    gains[usize::from(KICK)] = 0.0;
    assert!(quiet.drum_gains(Some(&gains)));
    let out = render(&mut quiet, &[hit(0, KICK), hit(100, SNARE)]);
    let levels = quiet.drum_levels().unwrap();
    assert_eq!(levels[usize::from(KICK)][0], [0.0; 2]);
    assert!((levels[usize::from(SNARE)][0][0] - full * 0.5).abs() < full * 0.01);
    // Not even the kick's share of the room is left.
    assert_eq!(energy(&out[..64]), 0.0);
}

#[test]
fn a_split_drum_leaves_the_sum_and_comes_out_on_its_pair() {
    let mut split = kit();
    split.split_drums(1 << SNARE);
    let mut room = [1.0; 128];
    room[usize::from(SNARE)] = 0.0;
    split.drum_room(&room);
    let sum = render(&mut split, &[hit(0, SNARE)]);
    // Its strip is muted, so the shared reverb has nothing of it either.
    assert_eq!(energy(&sum), 0.0);
    let (l, _) = split.output(128 + usize::from(SNARE)).unwrap();
    assert!(energy(&l[..FRAMES]) > 0.1);
    assert!(split.output(128 + usize::from(KICK)).is_none());
    // The next block without a hit: the pair follows the sound, it doesn't repeat the buffer.
    let before = l[..FRAMES].to_vec();
    render(&mut split, &[]);
    let (l, _) = split.output(128 + usize::from(SNARE)).unwrap();
    assert_ne!(before, l[..FRAMES]);
}

#[test]
fn two_lanes_with_one_sound_stop_and_mix_apart() {
    let mut kit = kit();
    let mut keys = std::array::from_fn(|i| i as u8);
    keys[7] = SNARE;
    kit.drum_keys(Some(&keys));
    kit.split_drums(1 << SNARE | 1 << 7);
    render(&mut kit, &[hit(0, SNARE), hit(0, 7)]);
    let pair = |kit: &SoundFontInstrument, lane: usize| {
        energy(&kit.output(128 + lane).unwrap().0[FRAMES - 100..FRAMES])
    };
    assert_eq!(pair(&kit, 7), pair(&kit, usize::from(SNARE)));
    // Ending one leaves the other alone.
    let off = Event {
        frame: 0,
        kind: EventKind::NoteOff { channel: 9, key: 7 },
    };
    for _ in 0..20 {
        render(&mut kit, &[off]);
    }
    assert!(pair(&kit, 7) < 0.01 * pair(&kit, usize::from(SNARE)));
}

/// Taking the drums apart doesn't change how the whole kit sounds.
#[test]
fn split_drums_and_the_room_add_up_to_the_kit() {
    let events = [hit(0, 42), hit(300, SNARE), hit(301, 45)];
    let whole = render(&mut kit(), &events);
    let mut split = kit();
    let mask = 1 << 42 | 1 << SNARE | 1 << 45;
    split.split_drums(mask);
    let mut sum = render(&mut split, &events);
    for lane in [42, usize::from(SNARE), 45] {
        for (s, x) in sum.iter_mut().zip(split.output(128 + lane).unwrap().0) {
            *s += x;
        }
    }
    for (a, b) in whole.iter().zip(&sum) {
        assert!((a - b).abs() < 1e-5, "{a} {b}");
    }
}

#[test]
fn a_melodic_sound_has_no_drums() {
    let font = Arc::new(sound_font(&[], &[], &[]));
    let program = ChannelProgram {
        channel: 0,
        bank: 0,
        program: 0,
    };
    let mut piano = SoundFontInstrument::new("piano", &font, 44100, &[program]).unwrap();
    assert!(!piano.drum_gains(None));
    assert!(piano.drum_levels().is_none());
}
