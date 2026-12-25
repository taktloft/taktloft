// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a track.

use super::{Channel, Gp5, Result, TrackState};
use model::{Clef, GpSound, Instrument, InstrumentKind, Notation, Staff, Track};

impl Gp5<'_> {
    pub(super) fn read_track(
        &mut self,
        programs: &[[Channel; 16]; 4],
    ) -> Result<(Track, TrackState)> {
        let d = &mut self.data;
        let flags = d.u8()?;
        let name = d.string_in_field(40)?;
        let strings = d.count(7, "string count")?;
        let mut stored_tuning = Vec::with_capacity(strings);
        for i in 0..7 {
            let pitch = d.i32()?;
            if i < strings {
                stored_tuning.push(u8::try_from(pitch).unwrap_or(0).min(127));
            }
        }
        let port = d.i32()?.saturating_sub(1);
        let channel = d.i32()?.saturating_sub(1);
        d.skip(4)?; // effects channel
        d.skip(4)?; // fret count
        let capo = d.i32()?;
        let color = d.take(4)?;
        let color = [color[0], color[1], color[2]];
        let drums = flags & 0x01 != 0;
        // Which notation the track shows (issue #141): 0x01 tab, 0x02 standard notation.
        // Guitar Pro 3 and 4 always show both, drums without a tab.
        let mut staff_flags = if drums { 0x02 } else { 0x03 };
        let mut clef_mode = 0;
        if self.version >= 500 {
            staff_flags = d.u8()?;
            d.skip(1 + 1)?;
            d.skip(1)?; // MIDI bank
            d.skip(1)?;
            clef_mode = d.i32()?;
            d.skip(4 + 4 + 10 + 1 + 1)?;
            d.skip(16)?; // RSE instrument, sound bank and effect numbers
        }
        // The effect preset, e.g. "British Vintage - Screamer Overdrive" in "Amp Tones".
        // Guitar Pro 5 has no pickup selector.
        let mut gp_sound = GpSound::default();
        if self.version >= 510 {
            d.skip(4)?; // RSE equalizer
            gp_sound.name = d.string_int_byte()?;
            gp_sound.category = d.string_int_byte()?;
        }

        let channel = usize::try_from(port)
            .ok()
            .zip(usize::try_from(channel).ok())
            .and_then(|(port, channel)| programs.get(port)?.get(channel).copied());
        let program = channel.map_or(0, |c| c.program);
        gp_sound.mixer_volume = channel.map(|c| f32::from(c.volume.min(16)) / 16.0);
        gp_sound.mixer_pan = channel.map(|c| ((f32::from(c.balance) - 8.0) / 8.0).clamp(-1.0, 1.0));
        let lowest = stored_tuning.last().copied().unwrap_or(64);
        let clef = if drums {
            Clef::Neutral
        } else if clef_mode == 12 || lowest < 35 {
            // Guitar Pro 3–5 show a bass clef when a string is below B1.
            Clef::Bass
        } else {
            Clef::Treble
        };
        let kind = if drums {
            InstrumentKind::Drums
        } else if strings > 0 {
            InstrumentKind::Fretted
        } else {
            InstrumentKind::Pitched
        };
        let track = Track {
            drum_lanes: None,
            humanize: Default::default(),
            notation: Notation {
                // Neither: standard notation, which every track can show.
                standard: staff_flags & 0x02 != 0 || staff_flags & 0x01 == 0,
                tab: staff_flags & 0x01 != 0,
                slash: false,
            },
            id: self.ids.next_id(),
            name: name.clone(),
            short_name: String::new(),
            color,
            instrument: Instrument {
                kind,
                gp_type: if drums {
                    "drumKit".into()
                } else {
                    String::new()
                },
                midi_program: program,
                midi_bank: 0,
                drum_pieces: if drums {
                    model::drums::import_kit()
                } else {
                    Vec::new()
                },
                pickup: None,
                gp_sound,
            },
            staves: vec![Staff {
                id: self.ids.next_id(),
                // The model wants the lowest string first.
                tuning: if drums {
                    Vec::new()
                } else {
                    stored_tuning.iter().rev().copied().collect()
                },
                capo_fret: u8::try_from(capo).unwrap_or(0),
                bars: Vec::new(),
                regions: Vec::new(),
                chords: Vec::new(),
            }],
        };
        let state = TrackState {
            drums,
            strings,
            clef,
            last_fret: [[0; 7]; 2],
            chords: Vec::new(),
            volume_changes: Vec::new(),
            balance_changes: Vec::new(),
        };
        Ok((track, state))
    }
}
