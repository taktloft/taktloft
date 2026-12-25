// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the instrument panel shows (issue #192): the strings, the kit and the notes of some
//! bars of a staff with the time they sound, so that the panel follows the cursor and the
//! playback without asking again for every beat.

use model::{InstrumentKind, NotePitch};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::api::{IdText, PieceJson, parse};
use crate::{Engine, Error, to_json};

#[derive(Clone, Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentRequest {
    pub staff: IdText,
    pub first_bar: usize,
    pub bars: usize,
}

/// The instrument of a staff and the notes of some of its bars.
#[derive(Clone, Debug, Serialize, TS)]
pub struct InstrumentNotes {
    #[ts(type = "\"fretted\" | \"drums\" | \"pitched\"")]
    pub kind: &'static str,
    /// MIDI notes of the open strings, lowest first, without the capo; empty unless fretted.
    pub tuning: Vec<u8>,
    pub capo: u8,
    /// The kit of a drum track.
    pub pieces: Vec<PieceJson>,
    pub bars: Vec<InstrumentBar>,
    /// Ordered by staff, bar and voice.
    pub beats: Vec<InstrumentBeat>,
}

/// A master bar. Times are in whole notes from the start of the song as written.
#[derive(Clone, Debug, Serialize, TS)]
pub struct InstrumentBar {
    pub index: usize,
    pub start: f64,
    /// The key signature: how many sharps, negative for flats.
    pub key: i8,
}

/// A beat with notes or a rest. The staves of a track that isn't fretted all count: both hands
/// of a piano.
#[derive(Clone, Debug, Serialize, TS)]
pub struct InstrumentBeat {
    pub staff: String,
    /// The bar it is in (a master or a local bar) and its index as a master bar.
    pub bar: String,
    pub column: usize,
    pub voice: u8,
    pub id: String,
    pub start: f64,
    /// The start for a grace note, which has no time of its own.
    pub end: f64,
    /// It is written in an earlier bar, and a simile sign plays it here again.
    pub repeated: bool,
    pub notes: Vec<InstrumentNote>,
}

#[derive(Clone, Debug, Serialize, TS)]
pub struct InstrumentNote {
    pub id: String,
    /// The sounding pitch, or a drum's General MIDI sound.
    pub midi: u8,
    /// 0 is the lowest string; null unless fretted.
    pub string: Option<u8>,
    pub fret: Option<u8>,
    pub dead: bool,
}

impl Engine {
    /// The instrument of a staff and the notes of the master bars `first_bar` to
    /// `first_bar + bars`, as JSON ([`InstrumentNotes`]).
    pub fn instrument_notes(&self, request: &str) -> Result<String, Error> {
        let request: InstrumentRequest = parse(request)?;
        let score = self.document.score();
        let id = request.staff.id()?;
        let (track, staff) = score
            .tracks
            .iter()
            .flat_map(|track| track.staves.iter().map(move |staff| (track, staff)))
            .find(|(_, staff)| staff.id == id)
            .ok_or(crate::not_found("staff", id))?;
        let starts = score.master_bar_starts();
        let last = request
            .first_bar
            .saturating_add(request.bars)
            .min(score.master_bars.len());
        let bars = score
            .master_bars
            .iter()
            .zip(&starts)
            .enumerate()
            .take(last)
            .skip(request.first_bar)
            .map(|(index, (bar, start))| InstrumentBar {
                index,
                start: start.to_f64(),
                key: bar.key_signature.accidentals,
            })
            .collect();
        let kind = track.instrument.kind;
        let mut beats = Vec::new();
        for shown in &track.staves {
            if kind == InstrumentKind::Fretted && shown.id != staff.id {
                continue;
            }
            for entry in score.staff_timeline(shown) {
                let column = starts
                    .partition_point(|&s| s <= entry.start)
                    .saturating_sub(1);
                if column < request.first_bar || column >= last {
                    continue;
                }
                let repeated = !std::ptr::eq(entry.bar, entry.played);
                for voice in &entry.played.voices {
                    let mut at = entry.start;
                    for beat in &voice.beats {
                        let end = at + beat.bar_fill();
                        beats.push(InstrumentBeat {
                            staff: shown.id.to_string(),
                            bar: entry.id.to_string(),
                            column,
                            voice: voice.slot,
                            id: beat.id.to_string(),
                            start: at.to_f64(),
                            end: end.to_f64(),
                            repeated,
                            notes: beat
                                .notes
                                .iter()
                                .filter_map(|note| note_json(track, shown, note))
                                .collect(),
                        });
                        at = end;
                    }
                }
            }
        }
        Ok(to_json(&InstrumentNotes {
            kind: match kind {
                InstrumentKind::Fretted => "fretted",
                InstrumentKind::Drums => "drums",
                InstrumentKind::Pitched => "pitched",
            },
            tuning: match kind {
                InstrumentKind::Fretted => staff.tuning.clone(),
                _ => Vec::new(),
            },
            capo: staff.capo_fret,
            pieces: track
                .instrument
                .drum_pieces
                .iter()
                .enumerate()
                .map(|(index, piece)| PieceJson {
                    index,
                    name: piece.name.clone(),
                    midi: piece.midi_note,
                    line: piece.staff_line,
                })
                .collect(),
            bars,
            beats,
        }))
    }
}

/// A note as the panel shows it; none for one on a string or a drum its track doesn't have.
fn note_json(
    track: &model::Track,
    staff: &model::Staff,
    note: &model::Note,
) -> Option<InstrumentNote> {
    let (midi, place) = match note.pitch {
        NotePitch::Fretted { string, fret } => {
            let open = *staff.tuning.get(usize::from(string))?;
            let midi = open.saturating_add(staff.capo_fret).saturating_add(fret);
            (midi, Some((string, fret)))
        }
        NotePitch::Pitched { midi } => (midi, None),
        NotePitch::Drum { piece } => {
            let pieces = &track.instrument.drum_pieces;
            (pieces.get(usize::from(piece))?.midi_note, None)
        }
    };
    Some(InstrumentNote {
        id: note.id.to_string(),
        midi,
        string: place.map(|(string, _)| string),
        fret: place.map(|(_, fret)| fret),
        dead: note.effects.dead,
    })
}
