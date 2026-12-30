// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows manual regression probe. Set TAKTLOFT_PLUGIN_PATH_ONLY to a dedicated
//! directory containing the testdelay CLAP and a Taktloft Limiter VST3.
use plugins::{AudioSetup, HostInfo, MainLoop, Plugin};
use std::time::{Duration, Instant};
fn main() {
    let direct = std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--direct"));
    let mode = std::env::var("TAKTLOFT_FIXTURE").unwrap_or_default();
    if !direct {
        plugins::desktop_host();
    }
    assert!(cfg!(windows) && (!direct || mode.is_empty()));
    assert!(std::env::var_os("TAKTLOFT_PLUGIN_PATH_ONLY").is_some());
    let host = HostInfo {
        name: "Taktloft".into(),
        vendor: "Taktloft".into(),
        url: "https://taktloft.com".into(),
        version: "0.1".into(),
    };
    let setup = AudioSetup {
        sample_rate: 48000.,
        max_frames: audio::MAX_BLOCK as u32,
    };
    let (list, errors) = plugins::scan(&[]);
    println!("{} plugins, errors: {errors:?}", list.len());
    assert_eq!(errors.len(), usize::from(mode == "scan"));
    let mut pump = MainLoop::new();
    let limiter = list.iter().find(|p| p.name.contains("Limiter")).unwrap();
    let (mut live, mut fx) = Plugin::load(limiter, &host, setup).unwrap();
    assert_eq!(live.fault_flag().is_some(), !direct);
    let state = live.save_state().unwrap();
    assert!(live.load_state(&state));
    fx.start();
    if mode != "scan" {
        let delay = list
            .iter()
            .find(|p| p.id == "de.taktloft.test-delay")
            .unwrap();
        let start = Instant::now();
        match Plugin::load(delay, &host, setup) {
            Err(e) => {
                println!("load failed after {:?}: {e}", start.elapsed());
                assert!(matches!(mode.as_str(), "load" | "hang"));
            }
            Ok((mut plugin, mut proc)) => {
                proc.start();
                let mut left = [0.; 256];
                let mut right = left;
                left[0] = 1.;
                if mode == "process" {
                    proc.process(&[], &mut left, &mut right);
                    for _ in 0..100 {
                        pump.run_once(std::slice::from_mut(&mut plugin), Duration::from_millis(5));
                        if plugin
                            .fault_flag()
                            .unwrap()
                            .load(std::sync::atomic::Ordering::Acquire)
                        {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    assert_eq!(proc.latency_frames(), Some(0));
                    left.fill(0.375);
                    proc.process(&[], &mut left, &mut right);
                    assert_eq!(left, [0.375; 256]);
                } else {
                    assert!(mode.is_empty() || mode == "clock");
                    proc.set_transport(audio::Transport {
                        bpm: 93.,
                        seconds: 3.5 * 60. / 93.,
                        beats: 3.5,
                        bar_start: 3.,
                        bar: 1,
                        numerator: 6,
                        denominator: 8,
                        loop_beats: [0., 6.],
                        loop_seconds: [0., 360. / 93.],
                        playing: true,
                    });
                    let latency = plugin.latency() as usize;
                    assert_eq!(latency, 137 + if direct { 0 } else { audio::MAX_BLOCK });
                    let mut samples = Vec::new();
                    for n in [64, 128, 256, 192, 80, 256, 256, 128] {
                        proc.process(&[], &mut left[..n], &mut right[..n]);
                        samples.extend_from_slice(&left[..n]);
                        left.fill(0.);
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    assert_eq!(samples.iter().position(|v| *v != 0.), Some(latency));
                    proc.stop();
                    proc.set_offline(true);
                    proc.start();
                    left[0] = 1.;
                    proc.process(&[], &mut left, &mut right);
                    assert_eq!(left[137], 1.);
                    println!("null test OK, live {latency}, offline 137");
                }
                proc.stop();
                plugin.shutdown(&mut pump, Some(proc.into_any()));
            }
        }
    }
    let mut elapsed = Duration::ZERO;
    let mut frames = Vec::new();
    let start = Instant::now();
    for i in 0..100 {
        let mut left = [0.; 256];
        let mut right = left;
        if i == 0 {
            left[0] = 0.1;
        }
        let tick = Instant::now();
        fx.process(&[], &mut left, &mut right);
        elapsed += tick.elapsed();
        frames.extend_from_slice(&left);
        std::thread::sleep(
            (Duration::from_secs_f64((i + 1) as f64 * 256. / 48000.))
                .saturating_sub(start.elapsed()),
        );
    }
    let first = frames.iter().position(|v| v.abs() > 0.00001);
    println!(
        "surviving VST3 latency {}, impulse {first:?}, mean callback {:?}",
        live.latency(),
        elapsed / 100
    );
    assert_eq!(first, Some(live.latency() as usize));
    assert_ne!(fx.latency_frames(), Some(0));
    fx.stop();
    live.shutdown(&mut pump, Some(fx.into_any()));
}
