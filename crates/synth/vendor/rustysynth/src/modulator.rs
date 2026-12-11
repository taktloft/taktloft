// Taktloft patch (not in upstream RustySynth 1.3.8): SoundFont 2 modulators that depend only
// on the note-on velocity and the key number, evaluated when a note starts. See ../TAKTLOFT.md.

use std::io::Read;

use crate::binary_reader::BinaryReader;
use crate::generator_type::GeneratorType;

/// The source of the default modulator "note-on velocity to initial attenuation" (SF2.04 §8.4.1):
/// concave, negative, unipolar, controller 2. The synthesizer applies it itself (960 cB).
const DEFAULT_VELOCITY_ATTENUATION: u16 = 0x0502;
/// Its amount in centibels.
const DEFAULT_VELOCITY_ATTENUATION_AMOUNT: f32 = 960.0;

/// A modulator record of a `pmod` or `imod` chunk (10 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Modulator {
    pub(crate) source: u16,
    pub(crate) destination: u16,
    pub(crate) amount: i16,
    pub(crate) amount_source: u16,
    pub(crate) transform: u16,
}

impl Modulator {
    /// The modulators of a chunk of `size` bytes. A chunk of the wrong size gives none (such a
    /// file played before modulators were read at all).
    pub(crate) fn read_from_chunk<R: Read>(
        reader: &mut R,
        size: usize,
    ) -> Result<Vec<Modulator>, std::io::Error> {
        if size == 0 || size % 10 != 0 {
            BinaryReader::discard_data(reader, size)?;
            return Ok(Vec::new());
        }
        let mut modulators = Vec::new();
        for _ in 0..size / 10 - 1 {
            modulators.push(Modulator {
                source: BinaryReader::read_u16(reader)?,
                destination: BinaryReader::read_u16(reader)?,
                amount: BinaryReader::read_i16(reader)?,
                amount_source: BinaryReader::read_u16(reader)?,
                transform: BinaryReader::read_u16(reader)?,
            });
        }
        // The last one is the terminator.
        BinaryReader::discard_data(reader, 10)?;
        Ok(modulators)
    }

    /// Whether the modulator can be evaluated when a note starts: both sources are the note-on
    /// velocity, the key number or none, and the destination is a generator. Controller
    /// sources (mod wheel, pitch wheel, ...) change while a note sounds; the synthesizer has
    /// its own for the default ones.
    pub(crate) fn is_static(&self) -> bool {
        let fixed =
            |source: u16| source == 0 || (source & 0x80 == 0 && matches!(source & 0x7F, 2 | 3));
        fixed(self.source)
            && fixed(self.amount_source)
            && (self.destination as usize) < GeneratorType::COUNT
    }

    /// The same modulator apart from its amount (the SF2 spec's "identical").
    pub(crate) fn same_as(&self, other: &Modulator) -> bool {
        self.source == other.source
            && self.destination == other.destination
            && self.amount_source == other.amount_source
            && self.transform == other.transform
    }

    /// Whether it replaces the default velocity-to-attenuation modulator.
    fn replaces_default_attenuation(&self) -> bool {
        self.source == DEFAULT_VELOCITY_ATTENUATION
            && self.destination == GeneratorType::INITIAL_ATTENUATION
            && self.amount_source == 0
            && self.transform == 0
    }

    /// What it adds to its destination generator for a note, in the generator's unit.
    fn value(&self, key: i32, velocity: i32) -> f32 {
        let value = f32::from(self.amount)
            * source_value(self.source, key, velocity)
            * source_value(self.amount_source, key, velocity);
        if self.transform == 2 {
            value.abs()
        } else {
            value
        }
    }
}

/// The unit curves of SF2.04 §8.2: 0 to 1 over the controller value 0 to 127.
fn curve(kind: u16, i: i32) -> f32 {
    let i = i.clamp(0, 127);
    match kind {
        // Concave: -40/96 log10((127 - i) / 127); 1 at the end.
        1 if i >= 127 => 1.0,
        1 => (-(40.0 / 96.0) * ((127 - i) as f32 / 127.0).log10()).min(1.0),
        // Convex: 1 + 40/96 log10(i / 127); 0 at the start.
        2 if i == 0 => 0.0,
        2 => (1.0 + (40.0 / 96.0) * (i as f32 / 127.0).log10()).max(0.0),
        // Switch.
        3 => f32::from(i >= 64),
        _ => i as f32 / 127.0,
    }
}

/// The value 0..1 (unipolar) or -1..1 (bipolar) a source enumerator gives for a note; 1 for
/// "no controller".
fn source_value(source: u16, key: i32, velocity: i32) -> f32 {
    if source == 0 {
        return 1.0;
    }
    let value = if source & 0x7F == 2 { velocity } else { key }.clamp(0, 127);
    let (kind, negative, bipolar) = (source >> 10, source & 0x100 != 0, source & 0x200 != 0);
    match (bipolar, negative) {
        (false, false) => curve(kind, value),
        (false, true) => curve(kind, 127 - value),
        // Bipolar curves are odd around the middle of the range.
        (true, false) => bipolar_curve(kind, value),
        (true, true) => -bipolar_curve(kind, value),
    }
}

fn bipolar_curve(kind: u16, value: i32) -> f32 {
    match kind {
        0 => 2.0 * value as f32 / 127.0 - 1.0,
        3 => {
            if value >= 64 {
                1.0
            } else {
                -1.0
            }
        }
        _ if value < 64 => -curve(kind, 127 - value * 2),
        _ => curve(kind, (value - 64) * 2),
    }
}

/// What the modulators of a preset zone and an instrument zone add to the generators of a note,
/// in each generator's unit. Preset modulators add to instrument ones; identical modulators
/// therefore just sum, so the lists are walked one after the other.
pub(crate) fn offsets(
    preset: &[Modulator],
    instrument: &[Modulator],
    key: i32,
    velocity: i32,
) -> [i32; GeneratorType::COUNT] {
    let mut offsets = [0_f32; GeneratorType::COUNT];
    for m in preset.iter().chain(instrument) {
        offsets[m.destination as usize] += m.value(key, velocity);
    }
    // The synthesizer always applies the default velocity-to-attenuation modulator; one in
    // the instrument with the same source replaces it, so take its share back.
    if instrument
        .iter()
        .any(Modulator::replaces_default_attenuation)
    {
        offsets[GeneratorType::INITIAL_ATTENUATION as usize] -= DEFAULT_VELOCITY_ATTENUATION_AMOUNT
            * source_value(DEFAULT_VELOCITY_ATTENUATION, key, velocity);
    }
    offsets.map(|x| x.round() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(source: u16, destination: u16, amount: i16, amount_source: u16) -> Modulator {
        Modulator {
            source,
            destination,
            amount,
            amount_source,
            transform: 0,
        }
    }

    #[test]
    fn the_default_attenuation_curve_is_the_synthesizers_velocity_law() {
        // 40 log10(127 / v) dB, i.e. 400 log10(127 / v) cB.
        for v in [1, 20, 64, 100, 127] {
            let cb = DEFAULT_VELOCITY_ATTENUATION_AMOUNT
                * source_value(DEFAULT_VELOCITY_ATTENUATION, 60, v);
            let expected = (400.0 * (127.0 / v as f32).log10()).min(960.0);
            assert!((cb - expected).abs() < 1.0, "{v}: {cb} vs {expected}");
        }
    }

    #[test]
    fn linear_sources_are_unipolar_or_bipolar_and_may_run_backwards() {
        assert_eq!(source_value(0x0002, 60, 127), 1.0);
        assert_eq!(source_value(0x0002, 60, 0), 0.0);
        assert_eq!(source_value(0x0102, 60, 127), 0.0);
        assert!((source_value(0x0203, 127, 0) - 1.0).abs() < 1e-6);
        assert!((source_value(0x0203, 0, 0) + 1.0).abs() < 1e-6);
        assert!((source_value(0x0303, 127, 0) + 1.0).abs() < 1e-6);
        assert_eq!(source_value(0, 60, 60), 1.0);
    }

    #[test]
    fn velocity_to_filter_adds_with_an_amount_source_and_ignores_controllers() {
        let list = [
            m(0x0002, 11, 6500, 0),
            m(0x0103, 30, 2000, 0x0002),
            // Mod wheel (controller 1) to vibrato depth: a controller, not evaluated.
            m(0x0081, 6, 50, 0),
        ];
        assert!(list[0].is_static() && list[1].is_static() && !list[2].is_static());
        let o = offsets(&list, &[], 127, 127);
        assert_eq!(o[11], 6500);
        // Negative key source: 1 - 127/127 = 0.
        assert_eq!(o[30], 0);
        let o = offsets(&list, &[], 0, 127);
        assert_eq!(o[30], 2000);
        assert_eq!(offsets(&list, &[], 0, 0)[30], 0);
    }

    #[test]
    fn an_instrument_modulator_replaces_the_default_attenuation_and_a_preset_one_adds() {
        let replace = m(DEFAULT_VELOCITY_ATTENUATION, 48, 0, 0);
        let add = m(DEFAULT_VELOCITY_ATTENUATION, 48, 800, 0);
        // Replaced by amount 0, plus 800 from the preset: 800 - 960 on top of the built-in 960.
        let o = offsets(&[add], &[replace], 60, 1);
        let unit = source_value(DEFAULT_VELOCITY_ATTENUATION, 60, 1);
        assert_eq!(o[48], (-160.0 * unit).round() as i32);
        // Without a replacement the built-in one stays and the preset adds to it.
        let o = offsets(&[add], &[], 60, 127);
        assert_eq!(o[48], 0);
    }
}
