// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The built-in amp as an insert (issue #382): "Taktloft Amp" stands in a track's (or the
//! master's) chain like a plugin, and the guitar engine is a plain DI instrument.
//!
//! ```text
//!  main thread: AmpHandle ── knobs (atomics) ──────────────▶ AmpProcessor (audio thread)
//!                          ── a new preset's amp (ring) ──▶   crossfades to it, and hands
//!                          ◀─ the old amp (ring) ──────────   the old one back to be freed
//! ```
//!
//! The knobs (Gain, Volume, Bass, Middle, Treble) reach the processor through atomics and
//! glide in (`amp::BuiltinAmp::set_controls`); a new preset needs a new amp (other stages,
//! another cabinet), which is built on the main thread and swapped in with a short crossfade.
//! Nothing allocates or frees on the audio thread, and no graph is rebuilt.
//!
//! The amp is mono: a stereo input is summed to mono (a guitar's DI is the same on both
//! sides) and the output goes to both channels. Each preset's level trim
//! ([`crate::guitar::amp_trim`]) is part of the insert, so a guitar track with the amp sits
//! where it did when the amp was part of the guitar instrument.

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use amp::{BuiltinAmp, Controls, Preset};
use audio::{Event, MAX_BLOCK, Processor};

use crate::api;

/// The amp's catalog key, in saved chains and in the "+" picker.
pub const AMP_KEY: &str = "builtin:amp";
/// The amp's name in the rack.
pub const AMP_NAME: &str = "Taktloft Amp";
/// What the rack shows as its format.
pub const AMP_FORMAT: &str = "built-in";

/// Below this peak (about −100 dBFS) the amp counts as silent.
const SILENT: f32 = 1e-5;
/// How long a change of preset crossfades, in seconds.
const CROSSFADE: f64 = 0.02;

/// What the amp insert is set to: the preset (voicing) and the knobs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AmpSettings {
    pub preset: Preset,
    pub controls: Controls,
}

impl AmpSettings {
    /// The preset with its own knob settings.
    pub fn preset(preset: Preset) -> AmpSettings {
        AmpSettings {
            preset,
            controls: preset.controls(),
        }
    }

    /// The settings a song holds; an unknown preset is clean, a knob that isn't there (a
    /// value that is not a number) takes the preset's own setting.
    pub fn from_spec(spec: &model::AmpSpec) -> AmpSettings {
        let preset = Preset::from_name(&spec.preset).unwrap_or(Preset::Clean);
        let own = preset.controls();
        let or = |value: f32, own: f32| if value.is_finite() { value } else { own };
        AmpSettings {
            preset,
            controls: Controls {
                gain: or(spec.gain, own.gain),
                volume_db: or(spec.volume_db, own.volume_db),
                bass: or(spec.bass, own.bass),
                middle: or(spec.middle, own.middle),
                treble: or(spec.treble, own.treble),
            }
            .clamped(),
        }
    }

    pub fn to_spec(&self) -> model::AmpSpec {
        let c = self.controls;
        model::AmpSpec {
            preset: self.preset.name().to_string(),
            gain: c.gain,
            volume_db: c.volume_db,
            bass: c.bass,
            middle: c.middle,
            treble: c.treble,
        }
    }

    /// These settings with what the UI asks for: another preset (with its own knob settings,
    /// unless knobs come too) and knobs by name (`gain`, `volume`, `bass`, `middle`,
    /// `treble`).
    pub fn changed(
        &self,
        preset: Option<&str>,
        knob: impl Fn(&str) -> Option<f32>,
    ) -> Result<AmpSettings, String> {
        let mut next = *self;
        if let Some(name) = preset {
            let preset =
                Preset::from_name(name).ok_or_else(|| format!("no amp preset {name:?}"))?;
            if preset != self.preset {
                next = AmpSettings::preset(preset);
            }
        }
        let c = &mut next.controls;
        for (name, slot) in [
            ("gain", &mut c.gain),
            ("volume", &mut c.volume_db),
            ("bass", &mut c.bass),
            ("middle", &mut c.middle),
            ("treble", &mut c.treble),
        ] {
            if let Some(value) = knob(name) {
                *slot = value;
            }
        }
        next.controls = next.controls.clamped();
        Ok(next)
    }

    /// The settings as the UI reads them.
    pub fn view(&self) -> api::AmpSettings {
        let knobs = |c: &Controls| api::AmpKnobs {
            gain: c.gain,
            volume: c.volume_db,
            bass: c.bass,
            middle: c.middle,
            treble: c.treble,
        };
        api::AmpSettings {
            preset: self.preset.name(),
            knobs: knobs(&self.controls),
            defaults: knobs(&self.preset.controls()),
        }
    }

    /// As JSON for the UI (an [`api::AmpSettings`]): `{"preset":"crunch","gain":6,"volume":0,
    /// "bass":5,"middle":6,"treble":6,"defaults":{…the preset's own knobs…}}`.
    pub fn to_json(&self) -> String {
        api::to_json(&self.view())
    }
}

/// An amp and its level trim, as they travel to the audio thread.
struct Unit {
    amp: BuiltinAmp,
    trim: f32,
}

impl Unit {
    fn new(settings: &AmpSettings, rate: u32) -> Result<Box<Unit>, String> {
        let amp = BuiltinAmp::with_controls(settings.preset, rate, settings.controls)
            .map_err(|e| e.to_string())?;
        Ok(Box::new(Unit {
            amp,
            trim: crate::guitar::amp_trim(settings.preset),
        }))
    }

    fn process(&mut self, io: &mut [f32]) {
        self.amp.process(io);
        for x in io.iter_mut() {
            *x *= self.trim;
        }
    }
}

/// The knobs, shared between the main thread and the processor.
struct Shared {
    knobs: [AtomicU32; 5],
    /// Counts changes, so the processor reads the knobs only when they moved.
    version: AtomicU64,
}

impl Shared {
    fn new(c: &Controls) -> Shared {
        let shared = Shared {
            knobs: Default::default(),
            version: AtomicU64::new(0),
        };
        shared.store(c);
        shared
    }

    fn store(&self, c: &Controls) {
        let values = [c.gain, c.volume_db, c.bass, c.middle, c.treble];
        for (slot, value) in self.knobs.iter().zip(values) {
            slot.store(value.to_bits(), Relaxed);
        }
        self.version
            .fetch_add(1, std::sync::atomic::Ordering::Release);
    }

    fn load(&self) -> Controls {
        let v = |i: usize| f32::from_bits(self.knobs[i].load(Relaxed));
        Controls {
            gain: v(0),
            volume_db: v(1),
            bass: v(2),
            middle: v(3),
            treble: v(4),
        }
    }
}

/// The main thread's side of an amp insert.
pub(crate) struct AmpHandle {
    settings: AmpSettings,
    rate: u32,
    latency: usize,
    shared: Arc<Shared>,
    to_audio: rtrb::Producer<Box<Unit>>,
    from_audio: rtrb::Consumer<Box<Unit>>,
}

/// Amps that can be on their way at once (to the audio thread, and back).
const RING: usize = 4;

impl AmpHandle {
    /// A new amp insert at `rate`: the handle, and the processor for the graph.
    ///
    /// `reports`: whether the graph is told the amp's latency, to line the other channels up
    /// with it. Not on a track: there the sequence starts early instead
    /// ([`crate::inserts::Inserts::latency`]).
    pub(crate) fn new(
        settings: AmpSettings,
        rate: u32,
        reports: bool,
    ) -> Result<(AmpHandle, AmpProcessor), String> {
        let unit = Unit::new(&settings, rate)?;
        let latency = unit.amp.latency();
        let shared = Arc::new(Shared::new(&settings.controls));
        let (to_audio, incoming) = rtrb::RingBuffer::new(RING);
        let (outgoing, from_audio) = rtrb::RingBuffer::new(RING);
        let processor = AmpProcessor {
            reports,
            unit,
            fading: None,
            faded: 0,
            fade_length: ((CROSSFADE * f64::from(rate)) as usize).max(1),
            seen: shared.version.load(Relaxed),
            shared: shared.clone(),
            incoming,
            outgoing,
            mono: vec![0.0; MAX_BLOCK],
            old: vec![0.0; MAX_BLOCK],
            rested: true,
        };
        Ok((
            AmpHandle {
                settings,
                rate,
                latency,
                shared,
                to_audio,
                from_audio,
            },
            processor,
        ))
    }

    pub(crate) fn settings(&self) -> AmpSettings {
        self.settings
    }

    /// The amp's latency in frames (oversampling filters and cabinet).
    pub(crate) fn latency(&self) -> usize {
        self.latency
    }

    /// New settings, heard at once (smoothed) wherever the processor is. A new preset builds
    /// its amp here and sends it over.
    pub(crate) fn set(&mut self, settings: AmpSettings) -> Result<(), String> {
        let settings = AmpSettings {
            controls: settings.controls.clamped(),
            ..settings
        };
        // Amps the processor has let go of are freed here.
        while self.from_audio.pop().is_ok() {}
        if settings.preset != self.settings.preset {
            if self.to_audio.slots() == 0 {
                return Err("the amp is busy, try again".into());
            }
            let unit = Unit::new(&settings, self.rate)?;
            self.latency = unit.amp.latency();
            let _ = self.to_audio.push(unit);
        }
        self.shared.store(&settings.controls);
        self.settings = settings;
        Ok(())
    }
}

/// The amp insert on the audio thread.
pub(crate) struct AmpProcessor {
    /// Whether the graph is told the latency (see [`AmpHandle::new`]).
    reports: bool,
    unit: Box<Unit>,
    /// The amp of the preset before, while the crossfade runs.
    fading: Option<Box<Unit>>,
    faded: usize,
    fade_length: usize,
    shared: Arc<Shared>,
    seen: u64,
    incoming: rtrb::Consumer<Box<Unit>>,
    outgoing: rtrb::Producer<Box<Unit>>,
    mono: Vec<f32>,
    old: Vec<f32>,
    /// The amp is at rest (reset after its sound died away).
    rested: bool,
}

impl Processor for AmpProcessor {
    // On a track the guitar sequence already starts early by the cabinet delay.
    fn latency_frames(&self) -> Option<u32> {
        Some(if self.reports {
            self.unit.amp.latency() as u32
        } else {
            0
        })
    }

    fn name(&self) -> &str {
        AMP_NAME
    }

    fn process(&mut self, _: &[Event], left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len()).min(self.mono.len());
        let version = self
            .shared
            .version
            .load(std::sync::atomic::Ordering::Acquire);
        if version != self.seen {
            self.seen = version;
            let controls = self.shared.load();
            self.unit.amp.set_controls(controls);
            if let Some(old) = &mut self.fading {
                old.amp.set_controls(controls);
            }
        }
        // A new preset: crossfade to it, once the old one can go back.
        if self.fading.is_none()
            && self.outgoing.slots() > 0
            && let Ok(mut new) = self.incoming.pop()
        {
            new.amp.set_controls(self.shared.load());
            self.fading = Some(std::mem::replace(&mut self.unit, new));
            self.faded = 0;
        }
        let mono = &mut self.mono[..frames];
        let mut silent_in = true;
        for ((m, l), r) in mono.iter_mut().zip(&left[..frames]).zip(&right[..frames]) {
            *m = 0.5 * (l + r);
            silent_in &= m.abs() < SILENT;
        }
        if silent_in && self.rested {
            // Nothing in, nothing left to ring out: the amp at rest gives silence.
            left[..frames].fill(0.0);
            right[..frames].fill(0.0);
            return;
        }
        self.rested = false;
        if let Some(old) = &mut self.fading {
            let other = &mut self.old[..frames];
            other.copy_from_slice(mono);
            old.process(other);
            self.unit.process(mono);
            for (i, (m, o)) in mono.iter_mut().zip(other.iter()).enumerate() {
                let w = ((self.faded + i) as f32 / self.fade_length as f32).min(1.0);
                *m = *m * w + *o * (1.0 - w);
            }
            self.faded += frames;
            if self.faded >= self.fade_length
                && let Some(done) = self.fading.take()
            {
                // There is a slot: it was checked before the crossfade began.
                let _ = self.outgoing.push(done);
            }
        } else {
            self.unit.process(mono);
        }
        // After a stop, a seek or a long rest the old sound must not leak into what plays
        // next: once it has died away, the amp starts from rest again.
        if silent_in && self.fading.is_none() && mono.iter().all(|x| x.abs() < SILENT) {
            self.unit.amp.reset();
            self.rested = true;
        }
        left[..frames].copy_from_slice(mono);
        right[..frames].copy_from_slice(mono);
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|i| 0.3 * (i as f32 * 0.03).sin() * (-(i as f32) / 20_000.0).exp())
            .collect()
    }

    fn render(p: &mut AmpProcessor, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        for chunk in input.chunks(128) {
            let (mut l, mut r) = (chunk.to_vec(), chunk.to_vec());
            p.process(&[], &mut l, &mut r);
            assert_eq!(l, r);
            out.extend(l);
        }
        out
    }

    /// The insert plays what the amp does, trimmed; changing the knobs and the preset while
    /// it plays doesn't allocate on the audio thread.
    #[test]
    fn the_insert_is_the_amp_and_changes_without_allocating() {
        let settings = AmpSettings::preset(Preset::Crunch);
        let (mut handle, mut processor) = AmpHandle::new(settings, 48_000, false).unwrap();
        let input = tone(24_000);
        let out = render(&mut processor, &input);
        let mut amp = BuiltinAmp::new(Preset::Crunch, 48_000).unwrap();
        let mut expected = input.clone();
        for chunk in expected.chunks_mut(128) {
            amp.process(chunk);
        }
        let trim = crate::guitar::amp_trim(Preset::Crunch);
        for (a, b) in out.iter().zip(&expected) {
            assert!((a - b * trim).abs() < 1e-6);
        }

        handle
            .set(AmpSettings {
                controls: Controls {
                    gain: 9.0,
                    ..settings.controls
                },
                ..settings
            })
            .unwrap();
        handle.set(AmpSettings::preset(Preset::HighGain)).unwrap();
        let (mut l, mut r) = (vec![0.1f32; 128], vec![0.1f32; 128]);
        audio::set_audio_thread(true);
        let before = audio::audio_thread_allocations();
        for _ in 0..20 {
            processor.process(&[], &mut l, &mut r);
        }
        let after = audio::audio_thread_allocations();
        audio::set_audio_thread(false);
        assert_eq!(after, before);
        assert!(processor.fading.is_none(), "the crossfade is over");
        assert_eq!(processor.unit.amp.preset(), Preset::HighGain);
        assert_eq!(processor.unit.amp.controls(), Preset::HighGain.controls());
        // The old amp came back to be freed here.
        handle.set(AmpSettings::preset(Preset::Clean)).unwrap();
        assert_eq!(handle.settings().preset, Preset::Clean);
    }

    #[test]
    fn settings_round_trip_through_the_song() {
        let settings = AmpSettings {
            preset: Preset::Bass,
            controls: Controls {
                gain: 3.5,
                volume_db: -4.0,
                bass: 7.0,
                middle: 2.0,
                treble: 9.5,
            },
        };
        assert_eq!(AmpSettings::from_spec(&settings.to_spec()), settings);
        // Knobs a song doesn't have take the preset's own setting.
        let mut spec = settings.to_spec();
        spec.treble = f32::NAN;
        spec.preset = "unknown".into();
        let read = AmpSettings::from_spec(&spec);
        assert_eq!(read.preset, Preset::Clean);
        assert_eq!(read.controls.treble, Preset::Clean.controls().treble);
        assert!(
            settings
                .to_json()
                .starts_with(r#"{"preset":"bass","gain":3.5,"#)
        );
        let json: serde_json::Value = serde_json::from_str(&settings.to_json()).unwrap();
        let keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "bass", "defaults", "gain", "middle", "preset", "treble", "volume"
            ]
        );
        assert_eq!(json["defaults"]["gain"], Preset::Bass.controls().gain);
    }
}
