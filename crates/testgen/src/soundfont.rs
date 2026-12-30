// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A small SoundFont, made here.

/// The bytes of a SoundFont of one sustained sine, with the bundled font's velocity curve: for
/// tests that need the player to play, where the bundled font isn't there or takes too long.
pub fn sine_soundfont() -> Vec<u8> {
    fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
        if body.len() % 2 == 1 {
            out.push(0);
        }
        out
    }
    fn list(kind: &[u8; 4], chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut body = kind.to_vec();
        body.extend(chunks.concat());
        chunk(b"LIST", &body)
    }
    fn name(text: &str) -> Vec<u8> {
        let mut out = text.as_bytes().to_vec();
        out.resize(20, 0);
        out
    }
    let shorts =
        |values: &[u16]| -> Vec<u8> { values.iter().flat_map(|v| v.to_le_bytes()).collect() };
    let longs =
        |values: &[u32]| -> Vec<u8> { values.iter().flat_map(|v| v.to_le_bytes()).collect() };
    // 44 periods of 100 frames and the silence the format wants after a sample.
    let samples: Vec<u8> = (0..4460)
        .map(|i| match i {
            0..4400 => ((std::f64::consts::TAU * f64::from(i) / 100.0).sin() * 8000.0) as i16,
            _ => 0,
        })
        .flat_map(i16::to_le_bytes)
        .collect();
    let preset =
        |text: &str, bag: u16| [name(text), shorts(&[0, 0, bag]), longs(&[0, 0, 0])].concat();
    let instrument = |text: &str, bag: u16| [name(text), shorts(&[bag])].concat();
    let sample = |text: &str, ends: [u32; 5], kind: u16| {
        [name(text), longs(&ends), vec![69, 0], shorts(&[0, kind])].concat()
    };
    let info = list(
        b"INFO",
        &[
            chunk(b"ifil", &shorts(&[2, 1])),
            chunk(b"isng", b"EMU8000\0"),
            chunk(b"INAM", b"Sine\0\0"),
        ],
    );
    let data = list(b"sdta", &[chunk(b"smpl", &samples)]);
    let articulation = list(
        b"pdta",
        &[
            chunk(b"phdr", &[preset("Sine", 0), preset("EOP", 1)].concat()),
            chunk(b"pbag", &shorts(&[0, 0, 1, 0])),
            chunk(b"pmod", &[0; 10]),
            // Generator 41: the instrument.
            chunk(b"pgen", &shorts(&[41, 0, 0, 0])),
            chunk(
                b"inst",
                &[instrument("Sine", 0), instrument("EOI", 1)].concat(),
            ),
            chunk(b"ibag", &shorts(&[0, 0, 2, 1])),
            // Velocity to attenuation: 800 cB instead of the standard's 960.
            chunk(b"imod", &shorts(&[0x0502, 48, 800, 0, 0, 0, 0, 0, 0, 0])),
            // Generators 54 and 53: looped, the sample.
            chunk(b"igen", &shorts(&[54, 1, 53, 0, 0, 0])),
            chunk(
                b"shdr",
                &[
                    sample("Sine", [0, 4400, 100, 4300, 44_100], 1),
                    sample("EOS", [0; 5], 0),
                ]
                .concat(),
            ),
        ],
    );
    let body = [b"sfbk".to_vec(), info, data, articulation].concat();
    chunk(b"RIFF", &body)
}
