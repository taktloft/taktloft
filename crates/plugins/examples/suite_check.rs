// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local isolated smoke test. Point TAKTLOFT_PLUGIN_PATH_ONLY at a Taktloft Suite build.
use plugins::{AudioSetup, HostInfo, MainLoop, Plugin};
fn main() {
    plugins::desktop_host();
    assert!(std::env::var_os("TAKTLOFT_PLUGIN_PATH_ONLY").is_some());
    let (found, errors) = plugins::scan(&[]);
    assert!(errors.is_empty(), "{errors:?}");
    let mut keys = 0;
    let mut tested = 0;
    let mut fail = Vec::new();
    for info in found
        .iter()
        .filter(|p| p.vendor == "Taktloft" && p.name.starts_with("Taktloft "))
    {
        let (mut p, mut fx) = Plugin::load(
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
        let state = p.save_state();
        let recall = state.is_some_and(|s| !s.is_empty() && p.load_state(&s));
        let key = fx.has_sidechain();
        keys += usize::from(key);
        fx.set_offline(true);
        fx.start();
        let mut peak = 0f32;
        for i in 0..96 {
            let mut l: [f32; 256] =
                std::array::from_fn(|j| ((i * 256 + j) as f32 * 0.05).sin() * 0.16);
            let mut r = l;
            if key && (32..64).contains(&i) {
                fx.sidechain(&l, &r);
            }
            fx.process(&[], &mut l, &mut r);
            for &v in l.iter().chain(&r) {
                assert!(v.is_finite());
                peak = peak.max(v.abs());
            }
        }
        fx.stop();
        let live = p.save_state().is_some();
        println!(
            "{} key={key} recall={recall} live={live} peak={peak:.4}",
            info.name
        );
        if !live || !recall || peak < 1e-6 {
            fail.push(info.name.clone());
        }
        p.shutdown(&mut MainLoop::new(), Some(fx.into_any()));
        tested += 1;
    }
    println!("Tested {tested}, sidechains {keys}, issues {fail:?}");
    assert!(tested >= 33 && keys >= 14 && fail.is_empty());
}
