// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tuner (#202): a sound input ([`audio::Input`]) and the ear that listens to it
//! ([`tuner::Detector`]), on a thread of their own.
//!
//! The panel asks again and again what is heard ([`Tuner::listen`]); the first time opens the
//! input. It is closed when the panel says so ([`Tuner::stop`]) and also when nobody has asked
//! for a while, so a window that went away without a word leaves no microphone open.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use audio::{FakeInputs, Input, InputProblem, InputRequest, InputStream};
use tuner::Detector;

use crate::api::{AudioInput, AudioInputs, TunerStatus, TunerString};

/// The input is closed when nobody has asked for this long.
const FORGOTTEN: Duration = Duration::from_secs(4);
/// How often an input that can't be used is tried again: it may be plugged in meanwhile.
const RETRY: Duration = Duration::from_millis(1500);
/// How often the recorded sound is read.
const PAUSE: Duration = Duration::from_millis(20);

/// Which input is listened to; without `id` the system's default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputChoice {
    pub id: Option<String>,
    pub name: Option<String>,
    /// The channel (from 0); without it all of them together.
    pub channel: Option<u16>,
}

/// What to listen to.
#[derive(Clone, Debug, PartialEq)]
pub struct TunerRequest {
    pub input: InputChoice,
    /// The strings' pitches, as MIDI notes in any order.
    pub strings: Vec<u8>,
    /// The concert pitch (A4) in Hz.
    pub a4: f64,
    /// Listens for one string at a time instead of all at once (#827).
    pub one: bool,
}

/// The tuner. It listens only while it is asked.
#[derive(Default)]
pub struct Tuner {
    fake: Option<FakeInputs>,
    listener: Option<Listener>,
}

impl Tuner {
    /// `fake`: inputs without a sound card instead of the system's.
    pub fn new(fake: Option<FakeInputs>) -> Tuner {
        Tuner {
            fake,
            listener: None,
        }
    }

    /// The input devices there are.
    pub fn inputs(&self) -> AudioInputs {
        let devices = audio::input_choices(self.fake.as_ref());
        AudioInputs {
            default: devices
                .iter()
                .find(|d| d.is_default)
                .map(|d| d.name.clone()),
            devices: devices
                .into_iter()
                .map(|d| AudioInput {
                    id: d.id,
                    name: d.name,
                    channels: d.channels,
                })
                .collect(),
        }
    }

    /// Listens to `request` from now on, and says what is heard. Doesn't wait for the device.
    pub fn listen(&mut self, request: &TunerRequest) -> TunerStatus {
        let reusable = |l: &Listener| l.input == request.input && !l.thread.is_finished();
        if !self.listener.as_ref().is_some_and(reusable) {
            // The old input is closed before the new one is opened: it may be the same device.
            self.stop();
        }
        let fake = &self.fake;
        let listener = self
            .listener
            .get_or_insert_with(|| Listener::start(request, fake.clone()));
        let mut shared = lock(&listener.shared);
        shared.asked = Instant::now();
        if shared.strings != request.strings || shared.a4 != request.a4 || shared.one != request.one
        {
            shared.strings.clone_from(&request.strings);
            shared.a4 = request.a4;
            shared.one = request.one;
            shared.status.strings = vec![None; request.strings.len()];
        }
        let status = shared.status.clone();
        shared.status.level = 0.0;
        status
    }

    /// Closes the input.
    pub fn stop(&mut self) {
        self.listener = None;
    }
}

/// The thread that has the input. It ends, and closes the input, when this is dropped.
struct Listener {
    input: InputChoice,
    shared: Arc<Mutex<Shared>>,
    thread: JoinHandle<()>,
}

struct Shared {
    strings: Vec<u8>,
    a4: f64,
    one: bool,
    /// When the panel last asked.
    asked: Instant,
    stop: bool,
    status: TunerStatus,
}

impl Shared {
    fn over(&self) -> bool {
        self.stop || self.asked.elapsed() > FORGOTTEN
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Listener {
    fn start(request: &TunerRequest, fake: Option<FakeInputs>) -> Listener {
        let shared = Arc::new(Mutex::new(Shared {
            strings: request.strings.clone(),
            a4: request.a4,
            one: request.one,
            asked: Instant::now(),
            stop: false,
            status: TunerStatus {
                strings: vec![None; request.strings.len()],
                ..TunerStatus::default()
            },
        }));
        let input = request.input.clone();
        let device = InputRequest {
            id: input.id.clone(),
            name: input.name.clone(),
            fake,
        };
        let channel = input.channel;
        let theirs = shared.clone();
        Listener {
            input,
            shared,
            thread: std::thread::spawn(move || run(&theirs, &device, channel)),
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        lock(&self.shared).stop = true;
        self.thread.thread().unpark();
        // Until the input is closed, so that it can be opened again at once.
        let deadline = Instant::now() + Duration::from_secs(1);
        while !self.thread.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// Listens until nobody wants to know any more.
fn run(shared: &Mutex<Shared>, device: &InputRequest, channel: Option<u16>) {
    while !lock(shared).over() {
        let problem = match open(device) {
            Ok((name, stream)) => {
                {
                    let status = &mut lock(shared).status;
                    status.device = Some(name);
                    status.problem = None;
                }
                if !record(shared, stream, channel) {
                    return;
                }
                InputProblem::Missing
            }
            Err(error) => InputProblem::from(&error),
        };
        {
            let mut shared = lock(shared);
            shared.status = TunerStatus {
                problem: Some(match problem {
                    InputProblem::Missing => "missing",
                    InputProblem::Denied => "denied",
                    InputProblem::Busy => "busy",
                    InputProblem::Other => "other",
                }),
                strings: vec![None; shared.strings.len()],
                ..TunerStatus::default()
            };
        }
        let again = Instant::now() + RETRY;
        while Instant::now() < again && !lock(shared).over() {
            std::thread::park_timeout(Duration::from_millis(200));
        }
    }
}

fn open(device: &InputRequest) -> Result<(String, InputStream), audio::Error> {
    let input = Input::open(device)?;
    let name = input.device_name().to_string();
    Ok((name, input.start()?))
}

/// Listens to `stream`. Returns true when the device is gone, false when nobody wants to know.
fn record(shared: &Mutex<Shared>, mut stream: InputStream, channel: Option<u16>) -> bool {
    let channels = usize::from(stream.channels()).max(1);
    let rate = f64::from(stream.sample_rate());
    let mut detector = None;
    // What the detector listens for.
    let mut tuning = (Vec::new(), 0.0, false);
    let (mut sound, mut one) = (Vec::new(), Vec::new());
    loop {
        {
            let shared = lock(shared);
            if shared.over() {
                return false;
            }
            let wanted = (shared.strings.clone(), shared.a4, shared.one);
            if tuning != wanted {
                tuning = wanted;
                detector = None;
            }
        }
        if stream.ended() {
            return true;
        }
        sound.clear();
        one.clear();
        stream.read(&mut sound);
        one.extend(sound.chunks_exact(channels).map(|frame| {
            // A channel the device doesn't have (any more) falls back to all of them.
            match channel.and_then(|c| frame.get(usize::from(c))) {
                Some(&sample) => sample,
                None => frame.iter().sum::<f32>(),
            }
        }));
        let level = one.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
        let detector = detector.get_or_insert_with(|| {
            let strings = tuning.0.iter().map(|&midi| tuner::pitch(midi, tuning.1));
            Detector::new(rate, &strings.collect::<Vec<_>>()).one_string(tuning.2)
        });
        detector.push(&one);
        let readings = detector.readings();
        {
            let mut shared = lock(shared);
            shared.status.level = shared.status.level.max(f64::from(level));
            if tuning.0 == shared.strings && tuning.2 == shared.one {
                let strings = readings.into_iter().map(|reading| {
                    reading.map(|r| TunerString {
                        cents: r.cents,
                        sounding: r.sounding,
                    })
                });
                shared.status.strings = strings.collect();
            }
        }
        std::thread::park_timeout(PAUSE);
    }
}
