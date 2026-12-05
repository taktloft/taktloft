// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The drum kit file (ADR 0006) and the kit playing the drums.

use super::*;

/// A kit zip with one sine sample on key 36, for the tests of the kit's loading.
fn kit_zip(dir: &Path) -> std::path::PathBuf {
    use std::io::{Cursor, Write};
    let mut wav = Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::new(&mut wav, spec).unwrap();
    for i in 0..4410 {
        w.write_sample((8000.0 * (i as f32 * 0.05).sin()) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
    let path = dir.join(KIT_FILE);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("kit.sfz", stored).unwrap();
    zip.write_all(b"<region> key=36 sample=a.wav").unwrap();
    zip.start_file("a.wav", stored).unwrap();
    zip.write_all(&wav.into_inner()).unwrap();
    zip.finish().unwrap();
    path
}

#[test]
fn find_kit_prefers_the_explicit_path_then_the_resources() {
    let dir = temp_dir("find-kit");
    let explicit = dir.join("mine.zip");
    assert_eq!(find_kit(Some(&explicit), Some(&dir)), Some(explicit));
    // Without an explicit path: the environment variable wins if it is set, else the
    // resources folder.
    if std::env::var_os(KIT_VARIABLE).is_none() {
        let kit = kit_zip(&dir.join("sounds"));
        assert_eq!(find_kit(None, Some(&dir)), Some(kit));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn session_loads_a_kit_in_the_background() {
    let dir = temp_dir("load-kit");
    let path = kit_zip(&dir.join("sounds"));
    let mut session = Session::new(None, Default::default());
    assert!(session.wait_for_kit().is_err(), "no kit was asked for");
    session.load_kit(Some(path));
    let kit = session.wait_for_kit().unwrap();
    assert!(kit.keys()[36] && !kit.keys()[38]);
    assert!(!session.kit_loading());
    let info = session.kit_info().unwrap();
    assert_eq!((info.regions, info.samples), (1, 1));

    // A missing or broken kit is an error, not a hang.
    session.load_kit(Some(dir.join("missing.zip")));
    assert!(session.wait_for_kit().is_err());
    assert!(session.kit_info().is_none());
    session.load_kit(None);
    assert!(
        session
            .wait_for_kit()
            .unwrap_err()
            .contains("no drum kit found")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The SoundFont of a checkout that has fetched its sounds, if any (the metronome needs one).
fn test_font() -> Option<Arc<synth::SoundFont>> {
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop");
    let path = find_soundfont(None, Some(&apps))?;
    Some(synth::load_soundfont(&std::fs::read(path).ok()?).ok()?.font)
}

/// Renders the drums of the demo song (the only track kept) on `sounds`.
fn render_demo_drums(sounds: &Sounds, settings: &Settings, seconds: f64) -> Rendered {
    let mut demo = engine::demo::score();
    let drums = drum_track(&demo);
    demo.tracks = vec![demo.tracks.swap_remove(drums)];
    render(sounds, &demo, 0, settings, 48_000, seconds, 128, Some(0)).unwrap()
}

fn peak(rendered: &Rendered) -> f32 {
    rendered
        .left
        .iter()
        .chain(&rendered.right)
        .fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn a_synthetic_kit_plays_the_demo_drums_without_allocating() {
    let Some(font) = test_font() else {
        eprintln!("skipped: no SoundFont (run apps/desktop/scripts/fetch-sounds.sh)");
        return;
    };
    let dir = temp_dir("render-kit");
    let path = kit_zip_with_keys(&dir.join("sounds"), &[35, 36, 38, 42, 46, 49]);
    let mut sounds = Sounds::new(&font);
    sounds.kit = Some(Arc::new(sampler::load(&path).unwrap()));
    let rendered = render_demo_drums(&sounds, &Settings::default(), 6.0);
    assert_eq!(rendered.kit_tracks, 1);
    assert_eq!(rendered.allocations, 0);
    assert!(
        rendered
            .left
            .iter()
            .chain(&rendered.right)
            .all(|x| x.is_finite())
    );
    let peak = peak(&rendered);
    assert!(peak > 0.01 && peak < 1.0, "peak {peak}");
    // The same drums without the kit are the SoundFont's.
    let without = render_demo_drums(&Sounds::new(&font), &Settings::default(), 6.0);
    assert_eq!(without.kit_tracks, 0);
    assert_ne!(without.left, rendered.left);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_real_kit_plays_the_demo_drums() {
    let Some(font) = test_font() else {
        eprintln!("skipped: no SoundFont (run apps/desktop/scripts/fetch-sounds.sh)");
        return;
    };
    let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop");
    let Some(path) = find_kit(None, Some(&apps)) else {
        eprintln!("skipped: no drum kit (build it with tools/kitbuild, or set TAKTLOFT_KIT)");
        return;
    };
    let mut sounds = Sounds::new(&font);
    sounds.kit = Some(Arc::new(sampler::load(&path).unwrap()));
    let rendered = render_demo_drums(&sounds, &Settings::default(), 12.0);
    assert_eq!(rendered.kit_tracks, 1);
    assert_eq!(rendered.allocations, 0);
    let peak = peak(&rendered);
    assert!(peak > 0.05 && peak < 1.0, "peak {peak}");
}
