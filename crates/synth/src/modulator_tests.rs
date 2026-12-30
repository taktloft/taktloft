// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! SoundFont modulators (#505): the patched `rustysynth` (`vendor/rustysynth/TAKTLOFT.md`)
//! applies the ones driven by note-on velocity and key number when a note starts. Tested on a
//! tiny SoundFont built here (a looped sine), so they run without the bundled font, and on
//! the bundled font's grand piano where it is present.

use std::sync::Arc;

use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};

/// Source enumerator of the default velocity-to-attenuation modulator: concave, negative,
/// unipolar, note-on velocity.
const VELOCITY_CONCAVE: u16 = 0x0502;
/// Generator numbers.
const FILTER_FC: u16 = 8;
const FILTER_Q: u16 = 9;
const ATTENUATION: u16 = 48;
const INSTRUMENT: u16 = 41;
const SAMPLE_ID: u16 = 53;
pub(crate) const SAMPLE_MODES: u16 = 54;

#[derive(Clone, Copy)]
pub(crate) struct Mod {
    source: u16,
    destination: u16,
    amount: i16,
    amount_source: u16,
}

fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn list(kind: &[u8; 4], chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut body = kind.to_vec();
    body.extend(chunks.concat());
    chunk(b"LIST", &body)
}

fn name(text: &str) -> [u8; 20] {
    let mut out = [0; 20];
    out[..text.len()].copy_from_slice(text.as_bytes());
    out
}

fn mods_chunk(id: &[u8; 4], mods: &[Mod]) -> Vec<u8> {
    let mut body = Vec::new();
    for m in mods.iter().chain([&Mod {
        source: 0,
        destination: 0,
        amount: 0,
        amount_source: 0,
    }]) {
        body.extend(m.source.to_le_bytes());
        body.extend(m.destination.to_le_bytes());
        body.extend(m.amount.to_le_bytes());
        body.extend(m.amount_source.to_le_bytes());
        body.extend(0_u16.to_le_bytes());
    }
    chunk(id, &body)
}

fn gens_chunk(id: &[u8; 4], gens: &[(u16, i16)]) -> Vec<u8> {
    let mut body = Vec::new();
    for &(kind, value) in gens.iter().chain([&(0, 0)]) {
        body.extend(kind.to_le_bytes());
        body.extend(value.to_le_bytes());
    }
    chunk(id, &body)
}

/// A SoundFont with one preset (bank 0, program 0) of one instrument of one looped sine
/// sample on every key, whose zones carry the given modulators and instrument generators.
pub(crate) fn sound_font(
    preset_mods: &[Mod],
    instrument_mods: &[Mod],
    instrument_gens: &[(u16, i16)],
) -> SoundFont {
    const FRAMES: usize = 4410;
    let mut samples: Vec<i16> = (0..FRAMES)
        .map(|i| ((i as f32 / 100.0 * std::f32::consts::TAU).sin() * 20000.0) as i16)
        .collect();
    samples.extend([0; 46]);
    let smpl: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();

    let mut ifil = 2_u16.to_le_bytes().to_vec();
    ifil.extend(1_u16.to_le_bytes());
    let info = list(
        b"INFO",
        &[
            chunk(b"ifil", &ifil),
            chunk(b"isng", b"EMU8000\0"),
            chunk(b"INAM", b"test\0\0"),
        ],
    );
    let sdta = list(b"sdta", &[chunk(b"smpl", &smpl)]);

    let mut phdr = Vec::new();
    for (preset_name, bag) in [("test", 0_u16), ("EOP", 1)] {
        phdr.extend(name(preset_name));
        for field in [0_u16, 0, bag] {
            phdr.extend(field.to_le_bytes());
        }
        phdr.extend([0; 12]);
    }
    let bag = |gens: u16, mods: u16| [gens.to_le_bytes(), mods.to_le_bytes()].concat();
    let mut inst = Vec::new();
    for (instrument_name, bag) in [("sine", 0_u16), ("EOI", 1)] {
        inst.extend(name(instrument_name));
        inst.extend(bag.to_le_bytes());
    }
    let mut shdr = Vec::new();
    for (sample_name, end) in [("sine", FRAMES as u32), ("EOS", 0)] {
        shdr.extend(name(sample_name));
        for field in [0, end, 0, end, 44100] {
            shdr.extend(field.to_le_bytes());
        }
        // Original pitch A4 (the sine has 441 Hz), no correction, mono.
        shdr.extend([69, 0, 0, 0, 1, 0]);
    }
    let mut gens: Vec<(u16, i16)> = instrument_gens.to_vec();
    gens.push((SAMPLE_ID, 0));
    let pdta = list(
        b"pdta",
        &[
            chunk(b"phdr", &phdr),
            chunk(
                b"pbag",
                &[bag(0, 0), bag(1, preset_mods.len() as u16)].concat(),
            ),
            mods_chunk(b"pmod", preset_mods),
            gens_chunk(b"pgen", &[(INSTRUMENT, 0)]),
            chunk(b"inst", &inst),
            chunk(
                b"ibag",
                &[
                    bag(0, 0),
                    bag(gens.len() as u16, instrument_mods.len() as u16),
                ]
                .concat(),
            ),
            mods_chunk(b"imod", instrument_mods),
            gens_chunk(b"igen", &gens),
            chunk(b"shdr", &shdr),
        ],
    );

    let mut file = b"RIFF".to_vec();
    let body = [b"sfbk".to_vec(), info, sdta, pdta].concat();
    file.extend((body.len() as u32).to_le_bytes());
    file.extend(body);
    SoundFont::new(&mut &file[..]).expect("the test SoundFont loads")
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}

/// The peak of the left channel over 2048 frames of `key` at `velocity`.
fn level(font: SoundFont, key: i32, velocity: i32) -> f32 {
    let font = Arc::new(font);
    let mut settings = SynthesizerSettings::new(44100);
    settings.enable_reverb_and_chorus = false;
    let mut synth = Synthesizer::new(&font, &settings).unwrap();
    synth.note_on(0, key, velocity);
    let (mut left, mut right) = (vec![0.0; 2048], vec![0.0; 2048]);
    synth.render(&mut left, &mut right);
    left.iter().fold(0.0, |a: f32, &x| a.max(x.abs()))
}

#[test]
fn without_modulators_the_default_velocity_law_applies() {
    let soft = level(sound_font(&[], &[], &[]), 69, 32);
    let loud = level(sound_font(&[], &[], &[]), 69, 127);
    // 40 log10(32 / 127) = -24 dB.
    assert!((db(soft / loud) + 23.9).abs() < 1.0, "{}", db(soft / loud));
}

#[test]
fn an_instrument_modulator_can_switch_the_velocity_law_off() {
    let replace = Mod {
        source: VELOCITY_CONCAVE,
        destination: ATTENUATION,
        amount: 0,
        amount_source: 0,
    };
    let soft = level(sound_font(&[], &[replace], &[]), 69, 32);
    let loud = level(sound_font(&[], &[replace], &[]), 69, 127);
    assert!(db(soft / loud).abs() < 0.5, "{}", db(soft / loud));
}

#[test]
fn a_preset_modulator_adds_to_the_instruments() {
    let replace = Mod {
        source: VELOCITY_CONCAVE,
        destination: ATTENUATION,
        amount: 0,
        amount_source: 0,
    };
    // Half the default law: 480 cB instead of 960.
    let half = Mod {
        amount: 480,
        ..replace
    };
    let soft = level(sound_font(&[half], &[replace], &[]), 69, 32);
    let loud = level(sound_font(&[half], &[replace], &[]), 69, 127);
    assert!((db(soft / loud) + 12.0).abs() < 1.0, "{}", db(soft / loud));
}

#[test]
fn velocity_can_open_a_closed_filter() {
    // The way MuseScore General builds its pianos: the filter sits at 300 Hz (6237 cents) and
    // a preset modulator lets the velocity open it by up to 7000 cents. The sine is 441 Hz.
    let closed = [(FILTER_FC, 6237), (SAMPLE_MODES, 1)];
    let open = Mod {
        source: 0x0002,
        destination: FILTER_FC,
        amount: 7000,
        amount_source: 0,
    };
    let without = level(sound_font(&[], &[], &closed), 69, 127);
    let soft = level(sound_font(&[open], &[], &closed), 69, 20);
    let loud = level(sound_font(&[open], &[], &closed), 69, 127);
    assert!(db(loud / without) > 3.0, "{}", db(loud / without));
    assert!(db(loud / soft) > 3.0, "{}", db(loud / soft));
}

#[test]
fn a_resonance_below_zero_leaves_the_filter_stable() {
    // -1.2 dB, as the bundled grand piano gets at velocity 57 (#734).
    let gens = |q| [(FILTER_FC, 6237), (FILTER_Q, q), (SAMPLE_MODES, 1)];
    let flat = level(sound_font(&[], &[], &gens(0)), 69, 127);
    let below = level(sound_font(&[], &[], &gens(-12)), 69, 127);
    assert!(below.is_finite() && db(below / flat).abs() < 1.5, "{below}");
}

#[test]
fn modulators_driven_by_controllers_are_left_alone() {
    // Mod wheel (controller 1) to attenuation: not static, so it must not change a note that
    // starts with the wheel at 0.
    let wheel = Mod {
        source: 0x0081,
        destination: ATTENUATION,
        amount: 1000,
        amount_source: 0,
    };
    let plain = level(sound_font(&[], &[], &[]), 69, 100);
    let with = level(sound_font(&[wheel], &[], &[]), 69, 100);
    assert_eq!(plain, with);
}

/// The bundled font's grand piano (MuseScore General builds it on modulators): at mf it is as
/// loud as the other instruments, not 28 dB below them, and the velocity layers join up.
#[test]
fn the_grand_piano_of_the_bundled_font_is_audible() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/sounds/MuseScore_General.sf3");
    let Some(font) = std::fs::read(path)
        .ok()
        .and_then(|bytes| crate::load_soundfont(&bytes).ok())
    else {
        eprintln!("no SoundFont here; skipped");
        return;
    };
    let peak_of = |program: u8, velocity: i32| {
        let mut settings = SynthesizerSettings::new(44100);
        settings.enable_reverb_and_chorus = false;
        let mut synth = Synthesizer::new(&font.font, &settings).unwrap();
        synth.process_midi_message(0, 0xC0, i32::from(program), 0);
        synth.note_on(0, 60, velocity);
        let (mut left, mut right) = (vec![0.0; 22050], vec![0.0; 22050]);
        synth.render(&mut left, &mut right);
        db(left.iter().fold(0.0, |a: f32, &x| a.max(x.abs())))
    };
    // Program 0 is the grand piano; 24 the nylon guitar, 48 the strings.
    let (piano, guitar, strings) = (peak_of(0, 82), peak_of(24, 82), peak_of(48, 82));
    assert!(
        piano > guitar - 12.0 && piano > strings - 12.0,
        "piano {piano:.1} dB, guitar {guitar:.1}, strings {strings:.1}"
    );
    // Before the patch: velocity 80 was 16 dB below velocity 70 (a closed filter in one layer).
    let (low, mid) = (peak_of(0, 70), peak_of(0, 80));
    assert!(mid > low, "velocity 70 {low:.1} dB, velocity 80 {mid:.1}");
}

#[test]
fn the_pianos_of_the_bundled_font_sound_at_every_velocity() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/desktop/sounds/MuseScore_General.sf3");
    let Some(font) = std::fs::read(path)
        .ok()
        .and_then(|bytes| crate::load_soundfont(&bytes).ok())
    else {
        eprintln!("no SoundFont here; skipped");
        return;
    };
    for program in 0..8 {
        for velocity in 2..128 {
            let mut settings = SynthesizerSettings::new(44100);
            settings.enable_reverb_and_chorus = false;
            let mut synth = Synthesizer::new(&font.font, &settings).unwrap();
            synth.process_midi_message(0, 0xC0, program, 0);
            synth.note_on(0, 57, velocity);
            let (mut left, mut right) = (vec![0.0; 2048], vec![0.0; 2048]);
            synth.render(&mut left, &mut right);
            assert!(
                left.iter().all(|x| x.is_finite() && x.abs() < 1.0),
                "program {program}, velocity {velocity}"
            );
        }
    }
}
