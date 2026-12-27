// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Phase 2, per staff: the noteheads of every beat and how they are spelled.

use super::*;

impl<'a> Builder<'a, '_> {
    /// Phase 2 for one drawn staff.
    pub(super) fn shapes_for_staff(&mut self, staff_index: usize) {
        self.row(staff_index, Row::Notes);
        let staff = self.cx.layout.staves[staff_index];
        let model = usize::from(staff.model);
        let mut order: Vec<usize> = (0..self.slots.len())
            .filter(|&i| self.slots[i].model == model)
            // Slashes are the rhythm of the first voice.
            .filter(|&i| staff.kind != StaffKind::Slash || self.slots[i].voice_index == 0)
            .collect();
        order.sort_by_key(|&i| {
            let slot = &self.slots[i];
            (slot.bar, slot.onset, slot.voice_index)
        });

        // Noteheads first: stem directions depend on them.
        let mut heads: Vec<Range<usize>> = vec![0..0; order.len()];
        if staff.kind != StaffKind::Tab {
            let mut accidentals: Vec<(i32, i8)> = Vec::new();
            let mut current_bar = usize::MAX;
            for (k, &slot_index) in order.iter().enumerate() {
                if self.slots[slot_index].bar != current_bar {
                    current_bar = self.slots[slot_index].bar;
                    accidentals.clear();
                }
                heads[k] = self.heads_for(slot_index, staff.kind, &mut accidentals);
            }
        }

        // Beam groups: consecutive beamable beats of one voice in one window. Tab draws the
        // rhythm of the first voice only.
        let mut group_of: Vec<Option<usize>> = vec![None; order.len()];
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut run: Vec<usize> = Vec::new();
        let mut voices: Vec<(usize, u8)> = order
            .iter()
            .map(|&i| (self.slots[i].bar, self.slots[i].voice))
            .collect();
        voices.sort();
        voices.dedup();
        for (bar, voice) in voices {
            let mut previous_window = None;
            for (k, &slot_index) in order.iter().enumerate() {
                let slot = &self.slots[slot_index];
                if slot.bar != bar || slot.voice != voice {
                    continue;
                }
                let beamable = !slot.beat.is_rest()
                    && beam_count(slot.beat.duration.value) > 0
                    && (staff.kind != StaffKind::Tab || slot.voice_index == 0);
                if !beamable || previous_window != Some(slot.window) {
                    if run.len() > 1 {
                        groups.push(std::mem::take(&mut run));
                    }
                    run.clear();
                }
                if beamable {
                    run.push(k);
                    previous_window = Some(slot.window);
                } else {
                    previous_window = None;
                }
            }
            if run.len() > 1 {
                groups.push(std::mem::take(&mut run));
            }
            run.clear();
        }
        for (g, members) in groups.iter().enumerate() {
            for &k in members {
                group_of[k] = Some(g);
            }
        }

        // Stem directions: per group, or per beat.
        let up_for = |members: &[usize], builder: &Self| -> bool {
            let slot = &builder.slots[order[members[0]]];
            match staff.kind {
                StaffKind::Tab => false,
                StaffKind::Slash => true,
                _ if builder.bars[slot.bar].multi_voice => slot.voice_index == 0,
                StaffKind::Percussion => true,
                StaffKind::Standard => {
                    let positions = members
                        .iter()
                        .flat_map(|&k| builder.heads[heads[k].clone()].iter())
                        .map(|head| head.position);
                    let (low, high) = positions.fold((i32::MIN, i32::MAX), |(low, high), p| {
                        (low.max(p), high.min(p))
                    });
                    low == i32::MIN || low + high > 8
                }
            }
        };
        let group_up: Vec<bool> = groups.iter().map(|m| up_for(m, self)).collect();

        let mut shape_of: Vec<usize> = Vec::with_capacity(order.len());
        for (k, &slot_index) in order.iter().enumerate() {
            let up = match group_of[k] {
                Some(g) => group_up[g],
                None => up_for(&[k], self),
            };
            self.voice_of_slot(slot_index);
            let shape = match staff.kind {
                StaffKind::Tab => {
                    self.tab_shape(staff_index, &staff, slot_index, group_of[k].is_some())
                }
                _ => self.standard_shape(
                    staff_index,
                    &staff,
                    slot_index,
                    heads[k].clone(),
                    up,
                    group_of[k].is_some(),
                ),
            };
            let mut shape = shape;
            shape.grouped = group_of[k].is_some();
            shape.group = group_of[k].map(|g| self.groups.len() + g);
            shape.up = up;
            shape_of.push(self.shapes.len());
            self.shapes.push(shape);
        }
        self.display.voice = 0;
        for members in groups {
            self.groups.push(Group {
                shapes: members.iter().map(|&k| shape_of[k]).collect(),
            });
        }
    }

    /// The noteheads of one beat on a five-line staff, top first. Updates the accidentals in
    /// force in the bar (`accidentals`: diatonic number → alteration).
    pub(super) fn heads_for(
        &mut self,
        slot_index: usize,
        kind: StaffKind,
        accidentals: &mut Vec<(i32, i8)>,
    ) -> Range<usize> {
        let slot = &self.slots[slot_index];
        let score = self.cx.score;
        let model = &self.cx.layout.model_staves[slot.model];
        let track = &score.tracks[model.track];
        let key = score.master_bars[self.index].key_signature;
        let value = slot.beat.duration.value;
        let start = self.heads.len();
        if slash::slashed(slot.beat, kind) {
            self.heads.push(slash::head(value));
            return start..self.heads.len();
        }
        for (n, note) in slot.beat.notes.iter().enumerate() {
            if let NotePitch::Drum { piece } = note.pitch {
                let (position, midi) = track
                    .instrument
                    .drum_pieces
                    .get(usize::from(piece))
                    .map_or((4, 38), |p| (i32::from(p.staff_line), p.midi_note));
                self.heads.push(Head {
                    position,
                    glyph: drum_notehead(midi, value),
                    accidental: None,
                    note: n as u16,
                    role: color::INK,
                    x: 0.0,
                    width: 0.0,
                });
                continue;
            }
            if kind == StaffKind::Percussion {
                continue;
            }
            let octave = slot.beat.marks.octave;
            let Some((position, spelled)) = self.written(slot.model, slot.bar, note.pitch, octave)
            else {
                continue;
            };
            let in_force = accidentals
                .iter()
                .find(|(d, _)| *d == spelled.diatonic)
                .map_or_else(
                    || key_alter(key, spelled.diatonic.rem_euclid(7)),
                    |(_, a)| *a,
                );
            let accidental = (spelled.alter != in_force).then(|| {
                accidentals.retain(|(d, _)| *d != spelled.diatonic);
                accidentals.push((spelled.diatonic, spelled.alter));
                match spelled.alter {
                    2 => Smufl::AccidentalDoubleSharp,
                    1 => Smufl::AccidentalSharp,
                    -1 => Smufl::AccidentalFlat,
                    -2 => Smufl::AccidentalDoubleFlat,
                    _ => Smufl::AccidentalNatural,
                }
            });
            let natural_harmonic = note
                .effects
                .harmonic
                .as_ref()
                .is_some_and(|h| h.kind == "Natural");
            let glyph = if natural_harmonic && !note.effects.dead {
                harmonic_notehead(value)
            } else {
                notehead_glyph(value, note.effects.dead)
            };
            self.heads.push(Head {
                position,
                glyph,
                accidental,
                note: n as u16,
                role: self.note_role(slot.model, note.pitch, color::INK),
                x: 0.0,
                width: 0.0,
            });
        }
        self.heads[start..].sort_by_key(|head| head.position);
        start..self.heads.len()
    }

    /// The colour of a note or a fret number: `role`, unless the track's instrument can't play
    /// it.
    pub(super) fn note_role(&self, model: usize, pitch: NotePitch, role: u8) -> u8 {
        if !self.cx.layout.options.checks.notes {
            return role;
        }
        let model = &self.cx.layout.model_staves[model];
        let track = &self.cx.score.tracks[model.track];
        if model::can_play(&track.instrument, &track.staves[model.staff], pitch) {
            role
        } else {
            color::ERROR
        }
    }

    /// Where a pitched note under an octave sign sits on a five-line staff, and how it is spelled; `None` for drum
    /// notes.
    pub(super) fn written(
        &self,
        model: usize,
        bar: usize,
        pitch: NotePitch,
        sign: Option<OctaveSign>,
    ) -> Option<(i32, Spelled)> {
        let key = self.cx.score.master_bars[self.index].key_signature;
        self.written_in(model, self.bars[bar].bar, key, pitch, sign)
    }

    /// [`Self::written`] in any bar of the staff, with its key signature.
    pub(super) fn written_in(
        &self,
        model: usize,
        bar: &Bar,
        key: KeySignature,
        pitch: NotePitch,
        sign: Option<OctaveSign>,
    ) -> Option<(i32, Spelled)> {
        let model = &self.cx.layout.model_staves[model];
        let staff = &self.cx.score.tracks[model.track].staves[model.staff];
        let clef = clef_info(bar.bar_clef(), model.octave_up);
        let midi = match pitch {
            NotePitch::Fretted { string, fret } => {
                let open = staff.tuning.get(usize::from(string)).copied().unwrap_or(40);
                // Guitars and basses are written an octave higher than they sound; other
                // instruments with strings as they sound (#553).
                let octave = if model.octave_up { 12 } else { 0 };
                i32::from(open) + i32::from(staff.capo_fret) + i32::from(fret) + octave
            }
            NotePitch::Pitched { midi } => i32::from(midi),
            NotePitch::Drum { .. } => return None,
        };
        let mut spelled = spell(midi.clamp(0, 127) as u8, key);
        spelled.diatonic = written_at(spelled.diatonic, sign);
        Some((clef.top_line - spelled.diatonic, spelled))
    }
}
