// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! From a score to a MIDI file: the notes the playback compiler makes, in ticks.
//!
//! The first track holds the title, the tempo map, the time and key signatures and the section
//! names. Then comes one track per staff; the staves of an instrument share its name and its
//! channel. Ramps of the tempo and curves of bends, fades and automation are written as small
//! steps, because MIDI only knows steps.

use std::collections::{BTreeMap, HashMap};

use model::{Id, Score, Track};
use playback::automation::{Knot, Target, value_at, value_before};
use playback::staff::StaffBars;
use playback::{NoteCurve, Occurrence, Part, Performance, PlayedNote, TempoMap};
use timing::{Rational, TimeSignature};

use crate::channels::{Channels, Sounding, needs_own, place, share_out};
use crate::smf::{BEND_CENTER, DRUM_CHANNEL, Event, File, Kind, control, meta, write};

/// Ticks in a quarter note: 2, 3 and 5 divide it often enough for every usual note value.
const DIVISION: u16 = 960;
const WHOLE: f64 = DIVISION as f64 * 4.0;

/// How often a curve is looked at, in seconds.
const CURVE_STEP: f64 = 0.01;
/// Ranges of the pitch wheel in semitones, the smallest that is enough is used: 2 is what every
/// instrument starts with, also those that don't listen when a file asks for more.
const BEND_RANGES: [f64; 3] = [2.0, 12.0, 24.0];

/// Events with their place among those of the same time.
#[derive(Default)]
struct Events(Vec<(u64, Rank, Kind)>);

/// What comes first of the things at one time.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Setup,
    Off,
    Control,
    Text,
    On,
}

impl Events {
    fn add(&mut self, at: u64, rank: Rank, kind: Kind) {
        self.0.push((at, rank, kind));
    }

    fn meta(&mut self, at: u64, kind: u8, data: impl Into<Vec<u8>>) {
        let data = data.into();
        let rank = if kind == meta::LYRIC {
            Rank::Text
        } else {
            Rank::Setup
        };
        self.add(at, rank, Kind::Meta { kind, data });
    }

    fn control(&mut self, at: u64, rank: Rank, channel: u8, controller: u8, value: u8) {
        self.add(
            at,
            rank,
            Kind::Control {
                channel,
                controller,
                value,
            },
        );
    }

    fn sorted(mut self) -> Vec<Event> {
        self.0.sort_by_key(|(at, rank, _)| (*at, *rank));
        self.0
            .into_iter()
            .map(|(at, _, kind)| Event { at, kind })
            .collect()
    }
}

/// `position` in whole notes from the start as ticks.
fn ticks(position: Rational) -> u64 {
    (position.to_f64() * WHOLE).round().max(0.0) as u64
}

struct Exporter<'a> {
    score: &'a Score,
    performance: Performance,
}

/// Writes the tracks at these indices (`None`: all) as a MIDI file. `progress` hears how far it
/// is (0 to 1); when it answers `false`, writing stops and the answer is `None`.
pub fn export(
    mut score: Score,
    tracks: Option<&[usize]>,
    progress: &mut dyn FnMut(f64) -> bool,
) -> Option<Vec<u8>> {
    if let Some(wanted) = tracks {
        score.keep_tracks(wanted);
    }
    let exporter = Exporter {
        performance: Performance::compile(&score),
        score: &score,
    };
    let sounding: Vec<Vec<Sounding>> = exporter
        .performance
        .parts
        .iter()
        .map(|part| exporter.sounding(part))
        .collect();
    let bends: Vec<Option<bool>> = exporter
        .performance
        .parts
        .iter()
        .zip(&sounding)
        .map(|(part, notes)| (!part.drums).then(|| needs_own(notes).contains(&true)))
        .collect();
    let channels = share_out(&bends);
    let mut chunks = vec![exporter.conductor()];
    let count = score.tracks.len().max(1) as f64;
    let parts = exporter.performance.parts.iter().zip(&score.tracks);
    for (index, ((part, track), (notes, channels))) in
        parts.zip(sounding.iter().zip(&channels)).enumerate()
    {
        if !progress(index as f64 / count) {
            return None;
        }
        chunks.extend(exporter.track(part, track, notes, channels));
    }
    progress(1.0).then(|| {
        write(&File {
            format: 1,
            division: DIVISION,
            tracks: chunks,
        })
    })
}

impl Exporter<'_> {
    fn tempo(&self) -> &TempoMap {
        &self.performance.tempo
    }

    fn at_seconds(&self, seconds: f64) -> u64 {
        (self.tempo().position(seconds) * WHOLE).round().max(0.0) as u64
    }

    /// The notes' times and curves, in the order of the part's notes.
    fn sounding(&self, part: &Part) -> Vec<Sounding> {
        // The first of equal curves in a row: a bent chord has one per note.
        let mut first: Vec<usize> = Vec::with_capacity(part.curves.len());
        for (index, curve) in part.curves.iter().enumerate() {
            let before = index.checked_sub(1);
            let same = before.filter(|&i| part.curves.get(i) == Some(curve));
            first.push(same.and_then(|i| first.get(i).copied()).unwrap_or(index));
        }
        part.notes
            .iter()
            .map(|note| {
                let start = self.at_seconds(note.start);
                let curve = note.curve.map(|i| i as usize);
                let curve = curve.filter(|&i| part.curves.get(i).is_some_and(|c| !c.is_empty()));
                let curve = curve.and_then(|i| first.get(i).copied());
                Sounding {
                    start,
                    end: self.at_seconds(note.start + note.length).max(start + 1),
                    curve,
                }
            })
            .collect()
    }

    // ---- The song ---------------------------------------------------------------------------

    fn conductor(&self) -> Vec<Event> {
        let mut out = Events::default();
        let song = &self.score.meta;
        out.meta(0, meta::NAME, song.title.trim());
        if !song.copyright.trim().is_empty() {
            out.meta(0, meta::COPYRIGHT, song.copyright.trim());
        }
        let mut last = (None, None);
        let pickup = pickup_time(self.score);
        for occurrence in &self.performance.bars {
            let at = ticks(occurrence.start);
            let Some(bar) = self.score.master_bars.get(occurrence.bar) else {
                continue;
            };
            let own = pickup.filter(|_| occurrence.bar == 0);
            let time = own.unwrap_or(bar.time_signature);
            if last.0.replace(time) != Some(time) {
                let power = time.denominator.max(1).ilog2() as u8;
                // The metronome's clicks in 24ths of a quarter note, and 32nds in a quarter.
                let click = (96 >> power).max(1);
                out.meta(at, meta::TIME_SIGNATURE, [time.numerator, power, click, 8]);
            }
            let key = bar.key_signature;
            if last.1.replace(key) != Some(key) {
                let data = [key.accidentals as u8, u8::from(key.minor)];
                out.meta(at, meta::KEY_SIGNATURE, data);
            }
            for section in &self.score.sections {
                if section.first_bar == occurrence.bar {
                    let text = [section.letter.trim(), section.name.trim()].join(" ");
                    out.meta(at, meta::MARKER, text.trim());
                }
            }
        }
        self.write_tempo(&mut out);
        out.sorted()
    }

    fn write_tempo(&self, out: &mut Events) {
        // Every change as it is played, with whether it leads to the next one, and where a
        // fermata begins and ends.
        let mut changes: Vec<(Rational, bool)> = Vec::new();
        // Where the tempo is written, and whether that is worth an event even if it is the same
        // as before.
        let mut places = BTreeMap::from([(Rational::ZERO, false)]);
        for occurrence in &self.performance.bars {
            let here = self.score.tempo_changes.iter();
            changes.extend(
                here.filter(|c| c.bar == occurrence.bar)
                    .map(|c| (occurrence.start + c.offset, c.ramp_to_next)),
            );
            for hold in self.score.holds(occurrence.bar) {
                places.insert(occurrence.start + hold.start, false);
                places.insert(occurrence.start + hold.end, false);
            }
        }
        for (index, &(position, ramp)) in changes.iter().enumerate() {
            // Where a ramp starts is worth an event even if the tempo is the same so far.
            *places.entry(position).or_default() |= ramp && position > Rational::ZERO;
            let Some(&(next, _)) = changes.get(index + 1) else {
                continue;
            };
            if !ramp || next <= position {
                continue;
            }
            // Fine enough that no note is off by more than a few milliseconds.
            let long = next - position > Rational::integer(8);
            let step = Rational::new(1, if long { 16 } else { 64 });
            let mut at = position + step;
            while at < next {
                places.entry(at).or_default();
                at += step;
            }
        }
        let mut last = None;
        for (position, always) in places {
            let microseconds = (60e6 / self.tempo().qpm(position)).round();
            let microseconds = microseconds.clamp(1.0, f64::from(0xFF_FFFF)) as u32;
            if last.replace(microseconds) != Some(microseconds) || always {
                let [_, data @ ..] = microseconds.to_be_bytes();
                out.meta(ticks(position), meta::TEMPO, data);
            }
        }
    }

    // ---- The tracks -------------------------------------------------------------------------

    /// The chunks of a track: one per staff.
    fn track(
        &self,
        part: &Part,
        track: &Track,
        notes: &[Sounding],
        channels: &Channels,
    ) -> Vec<Vec<Event>> {
        let places = place(notes, channels);
        let staff_of = StaffOf::new(self.score, track);
        let range = bend_range(part);
        let mut used: Vec<u8> = channels.extra.clone();
        used.retain(|channel| places.contains(channel));
        used.insert(0, channels.main);
        let mut staves: Vec<Events> = Vec::new();
        for _ in 0..track.staves.len().max(1) {
            let mut out = Events::default();
            out.meta(0, meta::NAME, track.name.trim());
            if channels.port > 0 {
                out.meta(0, meta::PORT, [channels.port]);
            }
            for &channel in &used {
                self.set_up(&mut out, part, track, channel, range);
            }
            staves.push(out);
        }
        // The staves share the channels, so one of them has the pedal.
        if let Some(out) = staves.first_mut() {
            for pedal in &part.pedal {
                let (at, value) = (self.at_seconds(pedal.seconds), u8::from(pedal.down) * 127);
                for &channel in &used {
                    out.control(at, Rank::Control, channel, control::PEDAL, value);
                }
            }
        }
        let mut wheels: HashMap<u8, Wheel> = HashMap::new();
        let mut keys: Vec<(usize, Sounding, u8)> = Vec::new();
        // Notes on one key of one channel can't overlap: the later one ends the earlier one.
        let mut sounds: HashMap<(u8, u8), usize> = HashMap::new();
        for ((index, (note, time)), &channel) in
            part.notes.iter().zip(notes).enumerate().zip(&places)
        {
            let drum = part.drums && note.articulation.is_some_and(playback::drums::is_choke);
            if drum {
                continue;
            }
            if let Some(before) = sounds
                .get(&(channel, note.key))
                .and_then(|&i| keys.get_mut(i))
                && before.1.end > time.start
            {
                if before.1.start == time.start {
                    before.1.end = before.1.end.max(time.end);
                    continue;
                }
                before.1.end = time.start;
            }
            sounds.insert((channel, note.key), keys.len());
            keys.push((index, *time, channel));
        }
        let mut sung = Sung::default();
        for (index, time, channel) in keys {
            let Some(note) = part.notes.get(index) else {
                continue;
            };
            let found = staff_of.0.get(&note.id);
            let staff = found.map_or(0, |f| f.staff);
            let Some(out) = staves.get_mut(staff) else {
                continue;
            };
            let velocity = (note.velocity * 127.0).round().clamp(1.0, 127.0) as u8;
            let key = note.key.min(127);
            let on = Kind::On {
                channel,
                key,
                velocity,
            };
            out.add(time.start, Rank::On, on);
            out.add(time.end, Rank::Off, Kind::Off { channel, key });
            let wheel = wheels.entry(channel).or_default();
            let curve = time.curve.and_then(|i| part.curves.get(i));
            self.write_curve(out, wheel, note, curve, channel, range);
            if let Some(found) = found
                && !found.lyric.is_empty()
                && sung.is_new(&self.performance.bars, found.beat, time.start)
            {
                // A word ends with a space; a syllable inside one has its hyphen.
                let end = if found.lyric.ends_with('-') { "" } else { " " };
                out.meta(time.start, meta::LYRIC, format!("{}{end}", found.lyric));
            }
        }
        staves.into_iter().map(Events::sorted).collect()
    }

    /// Program, bank, volume, pan and the range of the pitch wheel, and the automation.
    fn set_up(&self, out: &mut Events, part: &Part, track: &Track, channel: u8, range: f64) {
        let instrument = &track.instrument;
        let drums = channel == DRUM_CHANNEL;
        // A drum track's bank is its kit, which MIDI chooses by the program.
        let (bank, program) = if drums {
            (0, instrument.midi_bank)
        } else {
            (instrument.midi_bank, instrument.midi_program)
        };
        if bank > 0 {
            out.control(0, Rank::Setup, channel, control::BANK, bank.min(127));
        }
        let program = program.min(127);
        out.add(0, Rank::Setup, Kind::Program { channel, program });
        let mix = self.score.mixer.channel(Some(track.id));
        let sound = &instrument.gp_sound;
        let fader = match mix {
            Some(mix) => mix.volume_db,
            None => sound.mixer_volume.map_or(0.0, model::db_from_gp_fader),
        };
        let pan = mix.map_or(sound.mixer_pan.unwrap_or(0.0), |m| m.pan);
        let lane = |wanted: Target| {
            let curves = &self.performance.automation;
            let curve = curves.iter().find(|c| c.target == wanted);
            curve.map_or(&[][..], |c| &c.knots[..])
        };
        let volume = [
            lane(Target::TrackVolume(part.track)),
            lane(Target::MasterVolume),
        ];
        let of_volume = |values: &[f32]| volume_value(fader + values.iter().sum::<f32>());
        self.write_lanes(out, channel, control::VOLUME, &volume, of_volume);
        let pans = [lane(Target::TrackPan(part.track))];
        self.write_lanes(out, channel, control::PAN, &pans, |values| {
            pan_value(if pans[0].is_empty() {
                pan
            } else {
                values.first().copied().unwrap_or(pan)
            })
        });
        if range > BEND_RANGES[0] {
            for (controller, value) in [
                (control::RPN_HIGH, 0),
                (control::RPN_LOW, 0),
                (control::DATA_ENTRY, range as u8),
                (control::DATA_ENTRY_LOW, 0),
                // No parameter: later data entries mean nothing.
                (control::RPN_HIGH, 127),
                (control::RPN_LOW, 127),
            ] {
                out.control(0, Rank::Setup, channel, controller, value);
            }
        }
    }

    /// Writes a controller that follows automation lanes: `value` makes it from the lanes'
    /// values at one time.
    fn write_lanes(
        &self,
        out: &mut Events,
        channel: u8,
        controller: u8,
        lanes: &[&[Knot]],
        value: impl Fn(&[f32]) -> u8,
    ) {
        let at =
            |seconds: f64| -> Vec<f32> { lanes.iter().map(|l| value_at(l, seconds)).collect() };
        let mut last = value(&at(0.0));
        out.control(0, Rank::Setup, channel, controller, last);
        let mut times: Vec<f64> = lanes
            .iter()
            .flat_map(|l| l.iter().map(|k| k.seconds))
            .collect();
        times.push(0.0);
        times.sort_by(f64::total_cmp);
        times.dedup();
        let mut set = |seconds: f64| {
            let now = value(&at(seconds));
            if now != last {
                last = now;
                let tick = self.at_seconds(seconds);
                out.control(tick, Rank::Control, channel, controller, now);
            }
        };
        for pair in times.windows(2) {
            let &[from, to] = pair else { continue };
            set(from);
            let before: Vec<f32> = lanes.iter().map(|l| value_before(l, to)).collect();
            if before != at(from) {
                // As many steps as the controller has values are enough.
                let steps = ((to - from) / CURVE_STEP).ceil().clamp(1.0, 128.0) as u32;
                for step in 1..steps {
                    set(from + (to - from) * f64::from(step) / f64::from(steps));
                }
            }
        }
        if let Some(&end) = times.last() {
            set(end);
        }
    }

    /// The pitch wheel and the expression of a note; without a curve, both back to their middle
    /// if another note has moved them.
    fn write_curve(
        &self,
        out: &mut Events,
        wheel: &mut Wheel,
        note: &PlayedNote,
        curve: Option<&NoteCurve>,
        channel: u8,
        range: f64,
    ) {
        let steps = match curve {
            Some(_) => (note.length / CURVE_STEP).ceil().clamp(1.0, 20_000.0) as u32,
            None => 1,
        };
        for step in 0..steps {
            let t = note.length * f64::from(step) / f64::from(steps);
            let (pitch, volume) = curve.map_or((0.0, 1.0), |c| {
                (c.pitch_at(t), c.volume_at(t) * c.swell_at(t))
            });
            let bend = (f64::from(BEND_CENTER) * (1.0 + pitch / range)).round();
            let bend = bend.clamp(0.0, f64::from(BEND_CENTER) * 2.0 - 1.0) as u16;
            // Loudness goes with the square of the controller.
            let expression = (127.0 * volume.clamp(0.0, 1.0).sqrt()).round() as u8;
            let at = self.at_seconds(note.start + t);
            if bend != wheel.bend {
                wheel.bend = bend;
                out.add(
                    at,
                    Rank::Control,
                    Kind::Bend {
                        channel,
                        value: bend,
                    },
                );
            }
            if expression != wheel.expression {
                wheel.expression = expression;
                out.control(at, Rank::Control, channel, control::EXPRESSION, expression);
            }
        }
    }
}

/// Where a channel's pitch wheel and expression stand.
struct Wheel {
    bend: u16,
    expression: u8,
}

impl Default for Wheel {
    fn default() -> Wheel {
        Wheel {
            bend: BEND_CENTER,
            expression: 127,
        }
    }
}

/// The smallest range of the pitch wheel that holds the part's bends.
fn bend_range(part: &Part) -> f64 {
    let points = part.curves.iter().flat_map(|c| &c.pitch);
    let vibratos = part.curves.iter().filter_map(|c| c.vibrato);
    let vibrato = vibratos.map(|v| v.depth).fold(0.0, f64::max);
    let widest = points.map(|p| p.1.abs()).fold(0.0, f64::max) + vibrato;
    let [small, middle, wide] = BEND_RANGES;
    match widest {
        w if w <= small => small,
        w if w <= middle => middle,
        _ => wide,
    }
}

/// The time signature a pickup bar has in the file: as long as the bar, so that the next one
/// begins where it should. `None` without a pickup, or for a length no time signature has.
fn pickup_time(score: &Score) -> Option<TimeSignature> {
    let full = score.master_bars.first()?.time_signature;
    let length = score.bar_length(0);
    let denominator = full.denominator.max(u8::try_from(length.den()).ok()?);
    let numerator = length * Rational::integer(denominator.into());
    let numerator = u8::try_from(numerator.num())
        .ok()
        .filter(|_| numerator.den() == 1)?;
    (score.is_pickup(0) && denominator.is_power_of_two()).then_some(TimeSignature {
        numerator,
        denominator,
    })
}

/// The volume controller for decibels, the way back of [`model::db_from_gp_fader`].
fn volume_value(db: f32) -> u8 {
    if db <= model::VOLUME_MIN_DB {
        return 0;
    }
    (127.0 * 0.8 * 10f32.powf(db / 40.0))
        .round()
        .clamp(0.0, 127.0) as u8
}

fn pan_value(pan: f32) -> u8 {
    (64.0 + 63.0 * pan.clamp(-1.0, 1.0)).round() as u8
}

/// Which staff and beat every note of a track belongs to.
struct StaffOf(HashMap<Id, Found>);

struct Found {
    staff: usize,
    beat: Id,
    /// The first line of the lyrics.
    lyric: String,
}

impl StaffOf {
    fn new(score: &Score, track: &Track) -> StaffOf {
        let mut found = HashMap::new();
        for (staff, content) in track.staves.iter().enumerate() {
            for placed in StaffBars::new(score, content).all() {
                for beat in placed.bar.beats() {
                    let lyric = model::lyric_line(&beat.lyrics, 0).trim();
                    let lyric = if lyric == "_" { "" } else { lyric };
                    for note in &beat.notes {
                        let entry = Found {
                            staff,
                            beat: beat.id,
                            lyric: lyric.to_string(),
                        };
                        found.insert(note.id, entry);
                    }
                }
            }
        }
        StaffOf(found)
    }
}

/// Which beats were sung last: a chord, a trill or tremolo picking sings its syllable once.
#[derive(Default)]
struct Sung(HashMap<Id, usize>);

impl Sung {
    fn is_new(&mut self, bars: &[Occurrence], beat: Id, at: u64) -> bool {
        // Half a 32nd early still belongs to the bar: strums and grace notes begin before it.
        let at = at + u64::from(DIVISION) / 16;
        let occurrence = bars.partition_point(|bar| ticks(bar.start) <= at);
        self.0.insert(beat, occurrence) != Some(occurrence)
    }
}
