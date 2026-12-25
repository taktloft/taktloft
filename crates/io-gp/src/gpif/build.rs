// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Building bars, beats and notes from the templates.

use super::drums;
use super::xml::missing;
use super::{
    BarTemplate, BeatTemplate, Importer, NoteContext, NoteTemplate, Result, SIMILE, Store,
};
use crate::UNKNOWN_DRUM;
use model::{Bar, Beat, InstrumentKind, Note, NotePitch, Voice};

impl Importer {
    pub(super) fn build_bar(
        &mut self,
        template: &BarTemplate,
        context: &NoteContext,
        store: &Store,
    ) -> Result<Bar> {
        let mut voices = Vec::new();
        for (slot, &voice_id) in template.voices.iter().enumerate() {
            if voice_id < 0 {
                continue;
            }
            let beat_ids = store
                .voices
                .get(&voice_id)
                .ok_or_else(|| missing("bar", -1, "voice", voice_id))?;
            if beat_ids.is_empty() {
                continue;
            }
            let mut beats = Vec::with_capacity(beat_ids.len());
            for &beat_id in beat_ids {
                let beat = store
                    .beats
                    .get(&beat_id)
                    .ok_or_else(|| missing("voice", -1, "beat", beat_id))?;
                beats.push(self.build_beat(beat, context, store)?);
            }
            voices.push(Voice {
                slot: slot as u8,
                beats,
            });
        }
        let mut bar = Bar {
            simile: None,
            clef_octave: template.clef_octave,
            clef: template.clef,
            voices,
        };
        if template.simile.is_some_and(|sign| !bar.take_simile(sign)) {
            self.skip(SIMILE.to_string());
        }
        Ok(bar)
    }

    fn build_beat(
        &mut self,
        template: &BeatTemplate,
        context: &NoteContext,
        store: &Store,
    ) -> Result<Beat> {
        if !context.first_bar
            && template
                .bank
                .as_deref()
                .is_some_and(|bank| bank != context.soundbank)
        {
            self.skip("Beat/Bank (sound changes)".to_string());
        }
        let id = self.ids.next_id();
        let mut notes = Vec::with_capacity(template.notes.len());
        for &note_id in &template.notes {
            let note = store
                .notes
                .get(&note_id)
                .ok_or_else(|| missing("beat", -1, "note", note_id))?;
            if let Some(note) = self.build_note(note, context) {
                notes.push(note);
            }
        }
        Ok(Beat {
            id,
            duration: template.duration,
            grace: template.grace,
            dynamic: template.dynamic,
            stroke: template.stroke,
            marks: template.marks.clone(),
            chord: template
                .chord
                .and_then(|number| context.chords.get(&number).copied()),
            lyrics: template.lyrics.clone(),
            text: template.text.clone(),
            notes,
        })
    }

    /// Builds a note for a staff. Returns `None` (and records a warning) for a note whose
    /// pitch can't be determined.
    fn build_note(&mut self, template: &NoteTemplate, context: &NoteContext) -> Option<Note> {
        let stored_midi = template.midi.or(template.concert_midi);
        let pitch = match context.kind {
            InstrumentKind::Drums => match (template.articulation, template.element) {
                (Some(piece), _) => {
                    if usize::from(piece) >= context.drum_pieces {
                        self.warn("drum note refers to a drum piece the kit doesn't have");
                    }
                    NotePitch::Drum { piece }
                }
                (None, Some(element)) => {
                    let (piece, known) = drums::piece(
                        context.instrument,
                        element,
                        template.variation,
                        template.midi,
                    );
                    if !known {
                        self.warn(UNKNOWN_DRUM);
                    }
                    NotePitch::Drum { piece }
                }
                (None, None) => {
                    self.warn("drum note without a drum piece (dropped)");
                    return None;
                }
            },
            InstrumentKind::Fretted => match (template.string, template.fret) {
                (Some(string), Some(fret)) if usize::from(string) < context.tuning.len() => {
                    if let Some(midi) = template.midi {
                        // Whether Guitar Pro's MIDI pitch includes the capo isn't known yet;
                        // accept both.
                        let open = u16::from(context.tuning[usize::from(string)]) + u16::from(fret);
                        let midi = u16::from(midi);
                        if midi != open && midi != open + u16::from(context.capo_fret) {
                            self.warn("fretted note: stored MIDI pitch differs from tuning + fret");
                        }
                    }
                    NotePitch::Fretted { string, fret }
                }
                _ => {
                    match stored_midi {
                        Some(midi) => {
                            self.warn("fretted note without a valid string and fret (imported as a pitch)");
                            NotePitch::Pitched { midi }
                        }
                        None => {
                            self.warn("note without a pitch (dropped)");
                            return None;
                        }
                    }
                }
            },
            InstrumentKind::Pitched => match stored_midi {
                Some(midi) => NotePitch::Pitched { midi },
                None => {
                    self.warn("note without a pitch (dropped)");
                    return None;
                }
            },
        };
        let mut effects = template.effects.clone();
        if let NotePitch::Fretted { string, fret } = pitch {
            let open = context.tuning.get(usize::from(string)).copied();
            effects.trill = effects.trill.and_then(|trill| {
                let own = template
                    .midi
                    .map_or(i32::from(open?) + i32::from(fret), i32::from);
                u8::try_from(i32::from(fret) + i32::from(trill) - own).ok()
            });
        }
        Some(Note {
            id: self.ids.next_id(),
            pitch,
            tied: template.tied,
            effects,
        })
    }
}
