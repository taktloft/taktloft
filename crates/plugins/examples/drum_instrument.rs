// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Offline smoke test. Set TAKTLOFT_PLUGIN_PATH_ONLY to a single drum VST3 file.
use audio::{Event, EventKind};
use plugins::{AudioSetup, HostInfo, Kind, MainLoop, Plugin};
fn main() {
    plugins::desktop_host();
    let path = std::env::var_os("TAKTLOFT_PLUGIN_PATH_ONLY").unwrap();
    let path = std::path::Path::new(&path);
    assert!(path.is_file() && path.extension().is_some_and(|s| s == "vst3"));
    let (found, errors) = plugins::scan(&[]);
    assert!(errors.is_empty(), "{errors:?}");
    let info = found
        .iter()
        .find(|p| p.kind == Kind::Instrument)
        .expect("a drum instrument");
    println!("Loading {}", info.name);
    let (p, mut fx) = Plugin::load(
        info,
        &HostInfo {
            name: "Taktloft".into(),
            vendor: "Taktloft".into(),
            url: String::new(),
            version: "0.1".into(),
        },
        AudioSetup {
            sample_rate: 48000.,
            max_frames: 1024,
        },
    )
    .unwrap();
    println!("{}: {}", p.name(), p.ports());
    println!("Extra outputs {:?}", fx.output_names());
    if info.name.contains("EZdrummer 3") {
        assert_eq!(fx.output_names().len(), 15);
    }
    let mut extra = vec![0f32; fx.output_names().len()];
    fx.set_offline(true);
    fx.start();
    let mut peaks = [0f32; 3];
    for pass in 0..10 {
        for (i, key) in [36, 38, 42].into_iter().enumerate() {
            for j in 0..48 {
                let mut l = [0f32; 512];
                let mut r = l;
                let event = Event {
                    frame: 0,
                    kind: if j == 0 {
                        EventKind::NoteOn {
                            channel: 9,
                            key,
                            velocity: 0.9,
                        }
                    } else {
                        EventKind::NoteOff { channel: 9, key }
                    },
                };
                fx.process(
                    if j == 0 || j == 9 {
                        std::slice::from_ref(&event)
                    } else {
                        &[]
                    },
                    &mut l,
                    &mut r,
                );
                for (id, peak) in extra.iter_mut().enumerate() {
                    let (a, b) = fx.output(id).unwrap();
                    for sample in a[..512].iter().chain(&b[..512]) {
                        assert!(sample.is_finite());
                        *peak = peak.max(sample.abs());
                    }
                }
                for v in l.iter().chain(&r) {
                    assert!(v.is_finite());
                    peaks[i] = peaks[i].max(v.abs());
                }
            }
        }
        println!("Pass {pass}, peaks {peaks:?}");
        if peaks.iter().all(|v| *v > 0.0001) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(450));
    }
    println!("Additional peaks: {extra:?}");
    fx.stop();
    p.shutdown(&mut MainLoop::new(), Some(fx.into_any()));
    assert!(peaks.iter().all(|v| *v > 0.0001));
}
