// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

/// A sine per track whose pitch depends on the track, gated by its notes.
struct Tone {
    step: f32,
    phase: f32,
    held: u32,
}

impl Processor for Tone {
    fn name(&self) -> &str {
        "tone"
    }
    fn process(&mut self, events: &[Event], left: &mut [f32], right: &mut [f32]) {
        let mut next = 0;
        for i in 0..left.len() {
            while next < events.len() && events[next].frame as usize == i {
                match events[next].kind {
                    EventKind::NoteOn { .. } => self.held += 1,
                    EventKind::NoteOff { .. } => self.held = self.held.saturating_sub(1),
                    EventKind::AllNotesOff => self.held = 0,
                    EventKind::Action { .. }
                    | EventKind::PitchBend { .. }
                    | EventKind::Expression { .. }
                    | EventKind::Sustain { .. }
                    | EventKind::Preset { .. } => {}
                }
                next += 1;
            }
            self.phase += self.step;
            let v = if self.held > 0 { self.phase.sin() } else { 0.0 };
            left[i] = v;
            right[i] = -v;
        }
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

fn many_tracks(workers: usize) -> Graph {
    let tracks = (0..12)
        .map(|k| Track {
            name: format!("t{k}"),
            instrument: Box::new(Tone {
                step: 0.01 * (k + 1) as f32,
                phase: 0.0,
                held: 0,
            }),
            inserts: vec![Insert::new(1, Box::new(Half))],
            sequence: Sequence::new(
                &[Note {
                    start: 0.1 * k as f64,
                    length: 0.5,
                    channel: 0,
                    key: 60,
                    velocity: 1.0,
                }],
                2.0,
                1000.0,
            ),
            gain: 0.5,
        })
        .collect();
    Graph::with_workers(tracks, vec![Insert::new(2, Box::new(Half))], workers)
}

#[test]
fn parallel_rendering_equals_serial_rendering() {
    let render = |workers| {
        let mut g = many_tracks(workers);
        assert_eq!(g.workers(), workers);
        g.set_playing(true);
        g.start();
        let (mut l, mut r) = (vec![0.0; 3000], vec![0.0; 3000]);
        // Small blocks, like a device at 64 frames.
        for (lc, rc) in l.chunks_mut(64).zip(r.chunks_mut(64)) {
            g.render(lc, rc);
        }
        g.stop();
        assert_eq!(g.into_processors().len(), 12 * 2 + 1);
        (l, r)
    };
    let serial = render(0);
    assert!(serial.0.iter().any(|&x| x != 0.0));
    assert_eq!(render(3), serial);
    assert_eq!(render(7), serial);
}

#[test]
fn stems_add_up_to_the_mix_and_leave_it_as_it_is() {
    let render = |stems: bool| {
        let mut g = many_tracks(2);
        g.mixer().set_master(0.8);
        g.mixer().set_pan(3, -0.5);
        if stems {
            g.keep_stems();
        }
        g.set_playing(true);
        g.start();
        let (mut l, mut r) = (vec![0.0; 3000], vec![0.0; 3000]);
        let mut parts = vec![(Vec::new(), Vec::new()); 12];
        for (lc, rc) in l.chunks_mut(128).zip(r.chunks_mut(128)) {
            g.render(lc, rc);
            for (track, (pl, pr)) in parts.iter_mut().enumerate() {
                if let Some((sl, sr)) = g.stem(track) {
                    assert_eq!(sl.len(), lc.len());
                    pl.extend_from_slice(sl);
                    pr.extend_from_slice(sr);
                }
            }
        }
        g.stop();
        (l, r, parts)
    };
    let (l, r, none) = render(false);
    assert!(none.iter().all(|(pl, _)| pl.is_empty()));
    let (ls, rs, parts) = render(true);
    assert_eq!((&ls, &rs), (&l, &r), "the mix doesn't change");
    // The master chain halves the mix; the parts don't go through it.
    for i in 0..l.len() {
        let sum_l: f32 = parts.iter().map(|(pl, _)| pl[i]).sum();
        let sum_r: f32 = parts.iter().map(|(_, pr)| pr[i]).sum();
        assert!((sum_l * 0.5 - l[i]).abs() < 1e-5, "frame {i}");
        assert!((sum_r * 0.5 - r[i]).abs() < 1e-5, "frame {i}");
    }
    assert!(parts[3].0.iter().any(|&x| x != 0.0));
}
