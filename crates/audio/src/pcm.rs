// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Samples as the bytes a device takes (little endian), for backends that hand out raw
//! buffers (`exclusive.rs`).

/// How a sample is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Encoding {
    Float32,
    Int32,
    Int24,
    Int16,
}

/// Bytes per sample.
pub(crate) fn bytes(encoding: Encoding) -> usize {
    match encoding {
        Encoding::Float32 | Encoding::Int32 => 4,
        Encoding::Int24 => 3,
        Encoding::Int16 => 2,
    }
}

/// Writes `samples` into `out`, as many as fit. Samples beyond full scale are cut off, not
/// wrapped around. Doesn't allocate.
pub(crate) fn encode(samples: &[f32], encoding: Encoding, out: &mut [u8]) {
    let full = |s: f32, scale: f64| (f64::from(s).clamp(-1.0, 1.0) * scale).round() as i32;
    for (&s, out) in samples.iter().zip(out.chunks_exact_mut(bytes(encoding))) {
        match encoding {
            Encoding::Float32 => out.copy_from_slice(&s.to_le_bytes()),
            Encoding::Int32 => out.copy_from_slice(&full(s, 2_147_483_647.0).to_le_bytes()),
            Encoding::Int24 => {
                let [a, b, c, _] = full(s, 8_388_607.0).to_le_bytes();
                out.copy_from_slice(&[a, b, c]);
            }
            Encoding::Int16 => {
                out.copy_from_slice(&(full(s, 32_767.0) as i16).to_le_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(samples: &[f32], encoding: Encoding) -> Vec<u8> {
        let mut out = vec![0xAA; samples.len() * bytes(encoding)];
        encode(samples, encoding, &mut out);
        out
    }

    #[test]
    fn samples_are_written_little_endian_at_full_scale() {
        let samples = [0.0, 1.0, -1.0];
        assert_eq!(
            encoded(&samples, Encoding::Int16),
            [0, 0, 0xFF, 0x7F, 0x01, 0x80]
        );
        assert_eq!(
            encoded(&samples, Encoding::Int24),
            [0, 0, 0, 0xFF, 0xFF, 0x7F, 0x01, 0, 0x80]
        );
        assert_eq!(
            encoded(&samples, Encoding::Int32),
            [0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0x7F, 0x01, 0, 0, 0x80]
        );
        assert_eq!(encoded(&[0.5], Encoding::Float32), 0.5_f32.to_le_bytes());
    }

    #[test]
    fn too_loud_is_cut_off_and_nan_is_silent() {
        assert_eq!(encoded(&[3.0], Encoding::Int16), [0xFF, 0x7F]);
        assert_eq!(encoded(&[-3.0], Encoding::Int16), [0x01, 0x80]);
        assert_eq!(encoded(&[f32::NAN], Encoding::Int16), [0, 0]);
    }
}
