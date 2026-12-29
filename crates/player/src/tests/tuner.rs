// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tuner on pretend inputs (#202).

use audio::{FakeInput, FakeInputs, FakeString, strum};

use super::*;
use crate::api::TunerStatus;

const GUITAR: [u8; 6] = [40, 45, 50, 55, 59, 64];
const OFF: [f64; 6] = [21.0, 0.0, -14.0, 3.0, -30.0, 8.0];

/// A guitar strummed every four seconds, each string off by `OFF`.
fn guitar(rate: u32) -> Vec<f32> {
    let strings: Vec<FakeString> = GUITAR
        .iter()
        .zip(OFF)
        .map(|(&midi, off)| FakeString::new(pitch(midi, 440.0) * (off / 1200.0).exp2()))
        .collect();
    strum(rate, 4.0, &strings, 0.0005, 0.0, 7)
}

fn inputs() -> FakeInputs {
    let interface = FakeInput::new("usb", "USB interface", 44_100, 2);
    interface.play(1, guitar(44_100));
    FakeInputs::new(vec![
        FakeInput::new("mic", "Microphone", 48_000, 1),
        interface,
    ])
}

fn request(id: Option<&str>, channel: Option<u16>) -> TunerRequest {
    TunerRequest {
        input: InputChoice {
            id: id.map(str::to_string),
            name: None,
            channel,
        },
        strings: GUITAR.to_vec(),
        a4: 440.0,
        one: false,
    }
}

/// Asks like the panel until `done`.
fn wait(
    tuner: &mut Tuner,
    request: &TunerRequest,
    done: impl Fn(&TunerStatus) -> bool,
) -> TunerStatus {
    let start = Instant::now();
    loop {
        let status = tuner.listen(request);
        if done(&status) {
            return status;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{status:?}");
        std::thread::sleep(Duration::from_millis(30));
    }
}

#[test]
fn hears_all_strings_on_the_chosen_channel_without_allocating_in_the_callback() {
    let inputs = inputs();
    let device = inputs.device("usb").unwrap();
    let mut tuner = Tuner::new(Some(inputs));
    assert_eq!(tuner.inputs().default.as_deref(), Some("Microphone"));
    assert_eq!(tuner.inputs().devices[1].channels, 2);
    assert!(!device.is_open(), "listing opens nothing");

    let before = audio::audio_thread_allocations();
    let status = wait(&mut tuner, &request(Some("usb"), Some(1)), |s| {
        s.strings.iter().all(Option::is_some)
    });
    assert_eq!(audio::audio_thread_allocations(), before);
    assert_eq!(status.device.as_deref(), Some("USB interface"));
    for (string, off) in status.strings.iter().zip(OFF) {
        assert!((string.unwrap().cents - off).abs() < 2.0, "{status:?}");
    }

    // The other channel is silent.
    let status = wait(&mut tuner, &request(Some("usb"), Some(0)), |s| {
        s.device.is_some()
    });
    assert_eq!(status.strings, vec![None; 6]);
    assert!(device.is_open());
    tuner.stop();
    assert!(!device.is_open());
}

#[test]
fn hears_one_string_at_a_time_if_asked() {
    let inputs = inputs();
    let sound = strum(
        44_100,
        1.8,
        &[FakeString::new(tuner::pitch(45, 440.0))],
        0.0,
        0.0,
        1,
    );
    inputs.device("usb").unwrap().play(1, sound);
    let mut tuner = Tuner::new(Some(inputs));
    let all = request(Some("usb"), Some(1));
    let one = TunerRequest {
        one: true,
        ..all.clone()
    };
    wait(&mut tuner, &all, |s| s.strings[1].is_some());
    // Another way to listen starts afresh, on the same input.
    assert_eq!(tuner.listen(&one).strings, vec![None; 6]);
    let status = wait(&mut tuner, &one, |s| s.strings[1].is_some());
    assert_eq!(status.strings.iter().flatten().count(), 1, "{status:?}");
}

#[test]
fn says_what_is_wrong_and_goes_on_when_the_device_is_back() {
    let inputs = inputs();
    let mut tuner = Tuner::new(Some(inputs.clone()));
    let wanted = request(Some("usb"), None);
    wait(&mut tuner, &wanted, |s| s.level > 0.01);
    let mut device = inputs.unplug("usb").unwrap();
    let status = wait(&mut tuner, &wanted, |s| s.problem.is_some());
    assert_eq!((status.problem, status.device), (Some("missing"), None));

    device.denied = true;
    inputs.plug(device.clone());
    wait(&mut tuner, &wanted, |s| s.problem == Some("denied"));
    inputs.unplug("usb");
    device.denied = false;
    inputs.plug(device);
    wait(&mut tuner, &wanted, |s| {
        s.problem.is_none() && s.level > 0.01
    });
}

#[test]
fn without_any_input_it_says_so() {
    let mut tuner = Tuner::new(Some(FakeInputs::default()));
    assert_eq!(tuner.inputs().devices, []);
    let status = wait(&mut tuner, &request(None, None), |s| s.problem.is_some());
    assert_eq!(status.problem, Some("missing"));
}

#[test]
fn closes_the_input_when_nobody_asks_any_more() {
    let inputs = inputs();
    let device = inputs.device("mic").unwrap();
    let mut tuner = Tuner::new(Some(inputs));
    wait(&mut tuner, &request(None, None), |s| s.device.is_some());
    assert!(device.is_open());
    std::thread::sleep(Duration::from_millis(4500));
    assert!(!device.is_open());
    // The panel is back.
    wait(&mut tuner, &request(None, None), |_| device.is_open());
}

#[test]
fn another_tuning_is_listened_for_at_once() {
    let inputs = inputs();
    let mut tuner = Tuner::new(Some(inputs));
    let mut wanted = request(Some("usb"), Some(1));
    wait(&mut tuner, &wanted, |s| {
        s.strings.iter().all(Option::is_some)
    });
    wanted.strings = vec![45, 40, 64];
    let status = tuner.listen(&wanted);
    assert_eq!(status.strings, vec![None; 3]);
}
