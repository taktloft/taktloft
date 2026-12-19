// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows regression probe with a dedicated fixture directory containing Taktloft Gate.
use plugins::{AudioSetup, HostInfo, MainLoop, Plugin};
fn main() {
    plugins::desktop_host();
    assert!(std::env::var_os("TAKTLOFT_PLUGIN_PATH_ONLY").is_some());
    let (found, errors) = plugins::scan(&[]);
    assert!(errors.is_empty(), "{errors:?}");
    let info = found.iter().find(|p| p.name == "Taktloft Gate").unwrap();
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
    assert!(fx.has_sidechain());
    fx.set_offline(true);
    fx.start();
    let mut peaks = vec![];
    for mode in [0, 1, 2, 0] {
        let mut peak = 0f32;
        for i in 0..375 {
            let mut l: [f32; 256] =
                std::array::from_fn(|j| ((i * 256 + j) as f32 * 0.1).sin() * 0.5);
            let mut r = l;
            if mode == 1 {
                fx.sidechain(&[0.; 256], &[0.; 256]);
            }
            if mode == 2 {
                fx.sidechain(&l, &r);
            }
            fx.process(&[], &mut l, &mut r);
            if i >= 350 {
                for v in l {
                    peak = peak.max(v.abs());
                }
            }
        }
        peaks.push(peak);
    }
    println!("internal, silent key, loud key, disconnected: {peaks:?}");
    assert!(peaks[0] > 0.1 && peaks[1] < 0.01 && peaks[2] > 0.1 && peaks[3] > 0.1);
    fx.stop();
    p.shutdown(&mut MainLoop::new(), Some(fx.into_any()));
}
