// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pitch bend, expression and the sustain pedal as MIDI, for instrument plugins: pure conversions that the CLAP
//! and VST3 hosts share, so they can be tested without a plugin.

use std::ops::Range;

use audio::{BEND_RANGE, EventKind};

/// Pitch-bend value at rest (14 bits, centre).
pub(crate) const BEND_CENTRE: u16 = 8192;

/// MIDI controller number of expression.
pub(crate) const CC_EXPRESSION: u8 = 11;

/// MIDI controller number of the sustain pedal.
pub(crate) const CC_SUSTAIN: u8 = 64;

/// VST3's controller number for pitch bend (`ControllerNumbers::kPitchBend`).
pub(crate) const CTRL_PITCH_BEND: i16 = 129;

/// 14-bit pitch-bend value for `semitones`, over ±[`BEND_RANGE`].
pub(crate) fn bend_value(semitones: f32) -> u16 {
    (f32::from(BEND_CENTRE) + semitones.clamp(-BEND_RANGE, BEND_RANGE) / BEND_RANGE * 8192.0)
        .round()
        .clamp(0.0, 16383.0) as u16
}

/// The MIDI pitch-bend message (status, LSB, MSB) for `semitones` on `channel`.
pub(crate) fn bend_message(channel: u8, semitones: f32) -> [u8; 3] {
    let v = bend_value(semitones);
    [0xE0 | (channel & 15), (v & 0x7F) as u8, (v >> 7) as u8]
}

/// CC 11 value for an expression factor. The square root makes the factor act on the
/// loudness, since synthesizers square the expression to get the gain (as the SoundFont
/// synth's expression does).
pub(crate) fn expression_value(value: f32) -> u8 {
    (value.clamp(0.0, 1.0).sqrt() * 127.0).round() as u8
}

/// The MIDI CC 11 message for an expression factor on `channel`.
pub(crate) fn expression_message(channel: u8, value: f32) -> [u8; 3] {
    [
        0xB0 | (channel & 15),
        CC_EXPRESSION,
        expression_value(value),
    ]
}

/// The MIDI CC 64 message for the sustain pedal of `channel`.
pub(crate) fn sustain_message(channel: u8, on: bool) -> [u8; 3] {
    [0xB0 | (channel & 15), CC_SUSTAIN, if on { 127 } else { 0 }]
}

/// When a plugin needs full expression on every channel (#834): before the first event since
/// it started or was stopped. Some synthesizers start with expression at 0 and would play
/// almost silently until the first swell.
#[derive(Debug, Default)]
pub(crate) struct Rest {
    sent: bool,
}

impl Rest {
    /// The channels that get full expression right before an event of this kind.
    pub(crate) fn before(&mut self, kind: &EventKind) -> Range<u8> {
        if matches!(kind, EventKind::AllNotesOff) {
            self.sent = false;
            return 0..0;
        }
        if std::mem::replace(&mut self.sent, true) {
            0..0
        } else {
            0..16
        }
    }
}

/// The messages that set `channel`'s pitch-bend range to [`BEND_RANGE`]: RPN 0 (pitch-bend
/// sensitivity) with the data entry in semitones and cents, then the RPN closed.
pub(crate) fn bend_range_messages(channel: u8) -> [[u8; 3]; 6] {
    let status = 0xB0 | (channel & 15);
    [
        [status, 0x65, 0],
        [status, 0x64, 0],
        [status, 0x06, BEND_RANGE as u8],
        [status, 0x26, 0],
        [status, 0x65, 127],
        [status, 0x64, 127],
    ]
}

/// Which VST3 parameters a plugin maps pitch bend, expression (CC 11) and the sustain pedal
/// (CC 64) to, per channel
/// (from its `IMidiMapping`). Channels the plugin doesn't map are `None`: their events are
/// dropped.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MidiMap {
    bend: [Option<u32>; 16],
    expression: [Option<u32>; 16],
    sustain: [Option<u32>; 16],
}

impl MidiMap {
    /// Asks `lookup(channel, controller)` for each of the 16 channels, the way the host asks
    /// `getMidiControllerAssignment`.
    pub(crate) fn resolve(mut lookup: impl FnMut(i16, i16) -> Option<u32>) -> MidiMap {
        let mut map = MidiMap::default();
        for channel in 0..16 {
            map.bend[channel] = lookup(channel as i16, CTRL_PITCH_BEND);
            map.expression[channel] = lookup(channel as i16, i16::from(CC_EXPRESSION));
            map.sustain[channel] = lookup(channel as i16, i16::from(CC_SUSTAIN));
        }
        map
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.bend
            .iter()
            .chain(&self.expression)
            .chain(&self.sustain)
            .all(Option::is_none)
    }

    /// The parameter and normalised value (0.0–1.0, centre 0.5) for a pitch bend.
    pub(crate) fn bend(&self, channel: u8, semitones: f32) -> Option<(u32, f64)> {
        let id = self.bend[usize::from(channel & 15)]?;
        Some((id, f64::from(bend_value(semitones)) / 16383.0))
    }

    /// The parameter and normalised value for an expression factor.
    pub(crate) fn expression(&self, channel: u8, value: f32) -> Option<(u32, f64)> {
        let id = self.expression[usize::from(channel & 15)]?;
        Some((id, f64::from(expression_value(value)) / 127.0))
    }

    /// The parameter and normalised value for the sustain pedal.
    pub(crate) fn sustain(&self, channel: u8, on: bool) -> Option<(u32, f64)> {
        let id = self.sustain[usize::from(channel & 15)]?;
        Some((id, if on { 1.0 } else { 0.0 }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bend_is_centred_at_rest_and_spans_the_range() {
        assert_eq!(bend_value(0.0), 8192);
        assert_eq!(bend_value(BEND_RANGE), 16383);
        assert_eq!(bend_value(-BEND_RANGE), 0);
        assert_eq!(bend_value(99.0), 16383);
        // One semitone is 1/12 of the half range.
        assert_eq!(bend_value(1.0), 8192 + 683);
    }

    #[test]
    fn bend_message_splits_into_seven_bit_halves_on_the_channel() {
        let m = bend_message(3, 0.0);
        assert_eq!(m, [0xE3, 0, 64]);
        let m = bend_message(17, BEND_RANGE);
        assert_eq!(m, [0xE1, 0x7F, 0x7F]);
    }

    #[test]
    fn expression_follows_a_square_law() {
        assert_eq!(expression_value(1.0), 127);
        assert_eq!(expression_value(0.0), 0);
        assert_eq!(expression_value(0.25), 64);
        assert_eq!(expression_message(2, 1.0), [0xB2, 11, 127]);
    }

    #[test]
    fn the_pedal_is_controller_64_on_or_off() {
        assert_eq!(sustain_message(2, true), [0xB2, 64, 127]);
        assert_eq!(sustain_message(16, false), [0xB0, 64, 0]);
    }

    #[test]
    fn range_is_set_with_rpn_zero() {
        let m = bend_range_messages(5);
        assert_eq!(m[0], [0xB5, 101, 0]);
        assert_eq!(m[1], [0xB5, 100, 0]);
        assert_eq!(m[2], [0xB5, 6, BEND_RANGE as u8]);
        assert_eq!(m[4], [0xB5, 101, 127]);
    }

    #[test]
    fn mapping_is_resolved_per_channel() {
        // A plugin that maps pitch bend on every channel and expression on channel 0 only.
        let map = MidiMap::resolve(|channel, controller| match controller {
            129 => Some(1000 + channel as u32),
            11 if channel == 0 => Some(2000),
            64 if channel == 2 => Some(3000),
            _ => None,
        });
        assert!(!map.is_empty());
        assert_eq!(map.bend(4, 0.0).map(|(id, _)| id), Some(1004));
        let (_, v) = map.bend(4, BEND_RANGE).unwrap();
        assert_eq!(v, 1.0);
        let (_, centre) = map.bend(0, 0.0).unwrap();
        assert!((centre - 0.5).abs() < 1e-4);
        assert_eq!(map.expression(0, 1.0), Some((2000, 1.0)));
        assert_eq!(map.expression(1, 1.0), None);
        assert_eq!(map.sustain(2, true), Some((3000, 1.0)));
        assert_eq!(map.sustain(2, false), Some((3000, 0.0)));
        assert_eq!(map.sustain(0, true), None);
    }

    #[test]
    fn full_expression_comes_once_before_the_first_event_and_again_after_a_stop() {
        let note = EventKind::NoteOn {
            channel: 3,
            key: 60,
            velocity: 0.5,
        };
        // A swell that is under way when the music starts must not be overwritten after it.
        let swell = EventKind::Expression {
            channel: 3,
            value: 0.2,
        };
        let mut rest = Rest::default();
        assert_eq!(rest.before(&EventKind::AllNotesOff), 0..0);
        assert_eq!(rest.before(&swell), 0..16);
        assert_eq!(rest.before(&note), 0..0);
        assert_eq!(rest.before(&swell), 0..0);
        assert_eq!(rest.before(&EventKind::AllNotesOff), 0..0);
        assert_eq!(rest.before(&note), 0..16);
        assert_eq!(rest.before(&note), 0..0);
    }

    #[test]
    fn an_unmapped_plugin_ignores_everything() {
        let map = MidiMap::resolve(|_, _| None);
        assert!(map.is_empty());
        assert_eq!(map.bend(0, 1.0), None);
        assert_eq!(map.expression(0, 0.5), None);
        assert_eq!(map.sustain(0, true), None);
    }
}
