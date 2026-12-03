// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

use super::*;

const RATE: u32 = 48_000;

/// A 440 Hz sine on the left and 660 Hz on the right, at half scale, `seconds` long.
fn signal(seconds: f64) -> (Vec<f32>, Vec<f32>) {
    let frames = (seconds * f64::from(RATE)) as usize;
    let wave = |hz: f64| -> Vec<f32> {
        (0..frames)
            .map(|i| (0.5 * (std::f64::consts::TAU * hz * i as f64 / f64::from(RATE)).sin()) as f32)
            .collect()
    };
    (wave(440.0), wave(660.0))
}

/// A file in a fresh folder of its own.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("taktloft-io-audio-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// Writes the signal in uneven blocks, as the export does.
fn write(path: &std::path::Path, options: &Options, left: &[f32], right: &[f32]) {
    let mut writer = create(path, options).unwrap();
    let mut at = 0;
    for size in [1, 127, 128, 5000, 4096].iter().cycle() {
        if at >= left.len() {
            break;
        }
        let end = (at + size).min(left.len());
        writer.write(&left[at..end], &right[at..end]).unwrap();
        at = end;
    }
    writer.finish().unwrap();
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

#[test]
fn wav_keeps_every_sample_at_each_depth() {
    let (left, right) = signal(0.5);
    for (bits, tolerance) in [(16, 3.0 / 32768.0), (24, 1.0 / 8_000_000.0), (32, 0.0)] {
        let path = scratch(&format!("wav{bits}.wav"));
        let options = Options {
            bits,
            ..Options::new(Format::Wav, RATE)
        };
        write(&path, &options, &left, &right);
        let mut reader = hound::WavReader::open(&path).unwrap();
        let spec = reader.spec();
        assert_eq!((spec.channels, spec.sample_rate), (2, RATE));
        assert_eq!(reader.duration() as usize, left.len());
        let samples: Vec<f32> = if bits == 32 {
            reader.samples::<f32>().map(Result::unwrap).collect()
        } else {
            let scale = (1i64 << (bits - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.unwrap() as f32 / scale)
                .collect()
        };
        for (i, pair) in samples.chunks(2).enumerate() {
            assert!(
                (pair[0] - left[i]).abs() <= tolerance,
                "{bits} bit, frame {i}"
            );
            assert!(
                (pair[1] - right[i]).abs() <= tolerance,
                "{bits} bit, frame {i}"
            );
        }
    }
}

#[test]
fn flac_decodes_to_the_same_samples() {
    let (left, right) = signal(0.7);
    for (bits, tolerance) in [(16u16, 3.0 / 32768.0), (24, 1.0 / 8_000_000.0)] {
        let path = scratch(&format!("flac{bits}.flac"));
        let options = Options {
            bits,
            ..Options::new(Format::Flac, RATE)
        };
        write(&path, &options, &left, &right);
        let mut reader = claxon::FlacReader::open(&path).unwrap();
        let info = reader.streaminfo();
        assert_eq!(
            (info.channels, info.sample_rate, info.bits_per_sample),
            (2, RATE, u32::from(bits))
        );
        assert_eq!(info.samples, Some(left.len() as u64));
        let scale = (1i64 << (bits - 1)) as f32;
        let samples: Vec<f32> = reader
            .samples()
            .map(|s| s.unwrap() as f32 / scale)
            .collect();
        assert_eq!(samples.len(), left.len() * 2);
        for (i, pair) in samples.chunks(2).enumerate() {
            assert!(
                (pair[0] - left[i]).abs() <= tolerance,
                "{bits} bit, frame {i}"
            );
            assert!(
                (pair[1] - right[i]).abs() <= tolerance,
                "{bits} bit, frame {i}"
            );
        }
    }
}

#[test]
fn mp3_is_a_stream_of_frames_at_the_bit_rate() {
    let seconds = 2.0;
    let (left, right) = signal(seconds);
    let path = scratch("song.mp3");
    let options = Options {
        mp3_kbps: 192,
        ..Options::new(Format::Mp3, RATE)
    };
    write(&path, &options, &left, &right);
    let bytes = std::fs::read(&path).unwrap();
    // The first MPEG-1 Layer III frame header: sync, then 192 kbit/s at 48 kHz.
    let first = bytes
        .windows(2)
        .position(|w| w[0] == 0xff && w[1] & 0xfe == 0xfa)
        .expect("an MP3 frame");
    assert_eq!(bytes[first + 2] >> 4, 0b1011, "192 kbit/s");
    assert_eq!((bytes[first + 2] >> 2) & 0b11, 0b01, "48 kHz");
    let expected = 192_000.0 / 8.0 * seconds;
    let size = bytes.len() as f64;
    assert!(
        size > expected * 0.95 && size < expected * 1.1,
        "{size} bytes for {expected}"
    );
    // Rates above 48 kHz are resampled; rates MP3 doesn't know are refused by nothing.
    let path = scratch("song96.mp3");
    let options = Options::new(Format::Mp3, 96_000);
    write(&path, &options, &left, &right);
    assert!(std::fs::metadata(&path).unwrap().len() > 1000);
}

#[test]
fn ogg_vorbis_decodes_to_the_same_sound() {
    let (left, right) = signal(1.0);
    let path = scratch("song.ogg");
    write(&path, &Options::new(Format::Ogg, RATE), &left, &right);
    let file = std::fs::File::open(&path).unwrap();
    let mut reader = lewton::inside_ogg::OggStreamReader::new(file).unwrap();
    assert_eq!(reader.ident_hdr.audio_channels, 2);
    assert_eq!(reader.ident_hdr.audio_sample_rate, RATE);
    let (mut l, mut r) = (Vec::new(), Vec::new());
    while let Some(packet) = reader.read_dec_packet().unwrap() {
        l.extend(packet[0].iter().map(|&s| f32::from(s) / 32768.0));
        r.extend(packet[1].iter().map(|&s| f32::from(s) / 32768.0));
    }
    assert!(
        l.len().abs_diff(left.len()) < 2048,
        "{} frames decoded for {}",
        l.len(),
        left.len()
    );
    // Lossy, but as loud as the input on both sides.
    for (decoded, input) in [(&l, &left), (&r, &right)] {
        let (a, b) = (rms(decoded), rms(input));
        assert!((a - b).abs() < 0.02, "rms {a} against {b}");
    }
}

#[test]
fn loud_samples_are_clipped_not_wrapped() {
    let left = vec![1.5f32; 100];
    let right = vec![-3.0f32; 100];
    let path = scratch("loud.wav");
    let options = Options {
        bits: 16,
        ..Options::new(Format::Wav, RATE)
    };
    write(&path, &options, &left, &right);
    let samples: Vec<i32> = hound::WavReader::open(&path)
        .unwrap()
        .samples::<i32>()
        .map(Result::unwrap)
        .collect();
    // At full scale, within the dither of the limit.
    assert!(samples.chunks(2).all(|p| p[0] >= 32765 && p[1] <= -32766));
}

#[test]
fn unsupported_settings_are_refused() {
    let sink = std::io::Cursor::new(Vec::new());
    let wav = Options {
        bits: 8,
        ..Options::new(Format::Wav, RATE)
    };
    assert!(Writer::new(sink.clone(), &wav).is_err());
    let flac = Options {
        bits: 32,
        ..Options::new(Format::Flac, RATE)
    };
    assert!(Writer::new(sink.clone(), &flac).is_err());
    let mp3 = Options {
        mp3_kbps: 100,
        ..Options::new(Format::Mp3, RATE)
    };
    assert!(Writer::new(sink, &mp3).is_err());
}

#[test]
fn formats_parse_from_their_extensions() {
    for format in Format::ALL {
        assert_eq!(Format::parse(format.extension()), Some(format));
    }
    assert_eq!(Format::parse(".FLAC"), Some(Format::Flac));
    assert_eq!(Format::parse("aiff"), None);
}
