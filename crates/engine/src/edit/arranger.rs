// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The arranger: duplicate, move and delete bars and sections.

use std::ops::Range;

use document::{Document, Error, Op, SectionText, VoiceRef};
use model::{Id, Score};

use super::automation;
use super::selection::master_range;
use super::{CursorRef, EditCode, EditCommand, Outcome, Problem};

pub(super) fn perform(doc: &mut Document, command: &EditCommand) -> Result<Outcome, Error> {
    let cursor = command.cursor;
    let score = doc.score();
    match command.code {
        EditCode::Duplicate => {
            let Some(range) = command
                .selection
                .as_ref()
                .and_then(|s| master_range(score, s))
            else {
                return Ok(Outcome::stopped(Problem::NothingSelected, "", cursor));
            };
            let before = score.master_bars.get(range.end).map(|b| b.id);
            duplicate(doc, range, before, cursor)
        }
        EditCode::SectionDuplicate | EditCode::SectionMove | EditCode::SectionDelete => {
            let Some(tail) = command.section else {
                return Ok(Outcome::stopped(Problem::NothingSelected, "", cursor));
            };
            let Some(range) = section_range(score, tail.section) else {
                return Err(Error::NotFound("section", tail.section));
            };
            match command.code {
                EditCode::SectionDuplicate => duplicate(doc, range, tail.before, cursor),
                EditCode::SectionMove => move_range(doc, range, tail.before, cursor),
                _ => delete_range(doc, range, cursor),
            }
        }
        _ => Ok(Outcome::at(cursor)),
    }
}

/// The master bars of a section: from its first bar to the next section's first bar.
pub(crate) fn section_range(score: &Score, section: Id) -> Option<Range<usize>> {
    let index = score.sections.iter().position(|s| s.id == section)?;
    let start = score.sections[index].first_bar;
    let end = score
        .sections
        .get(index + 1)
        .map_or(score.master_bars.len(), |s| s.first_bar);
    Some(start..end)
}

fn delete_range(
    doc: &mut Document,
    range: Range<usize>,
    cursor: CursorRef,
) -> Result<Outcome, Error> {
    let score = doc.score();
    if range.len() >= score.master_bars.len() {
        return Ok(Outcome::stopped(Problem::LastBar, "", cursor));
    }
    let next = score
        .master_bars
        .get(range.end)
        .or_else(|| score.master_bars.get(range.start.saturating_sub(1)))
        .map(|b| b.id)
        .unwrap_or(cursor.bar);
    let ids: Vec<Id> = score.master_bars[range].iter().map(|b| b.id).collect();
    doc.group(|doc| {
        for bar in ids {
            doc.apply(Op::DeleteMasterBar { bar })?;
        }
        Ok(())
    })?;
    Ok(Outcome::at(CursorRef {
        bar: next,
        beat: None,
        ..cursor
    }))
}

fn move_range(
    doc: &mut Document,
    range: Range<usize>,
    before: Option<Id>,
    cursor: CursorRef,
) -> Result<Outcome, Error> {
    let score = doc.score();
    let ids: Vec<Id> = score.master_bars[range.clone()]
        .iter()
        .map(|b| b.id)
        .collect();
    // Moving into itself, or in front of the bar that follows it, changes nothing.
    if let Some(before) = before
        && ids.contains(&before)
    {
        return Ok(Outcome::at(cursor));
    }
    let first = ids[0];
    doc.group(|doc| {
        for &bar in &ids {
            doc.apply(Op::MoveMasterBar { bar, before })?;
        }
        Ok(())
    })?;
    Ok(Outcome::at(CursorRef {
        bar: first,
        beat: None,
        ..cursor
    }))
}

/// Copies the master bars of `range` in front of `before` (the end of the song if `None`):
/// the bars' properties, section marks (with their grooves), content of every staff, tempo changes,
/// automation points and meter regions that lie wholly inside the range. A region that crosses the range's edge stops
/// the copy.
fn duplicate(
    doc: &mut Document,
    range: Range<usize>,
    before: Option<Id>,
    cursor: CursorRef,
) -> Result<Outcome, Error> {
    let score = doc.score();
    let index_of = |id: Id| score.master_bar_index(id);
    for staff in score.tracks.iter().flat_map(|t| &t.staves) {
        for region in &staff.regions {
            let (Some(a), Some(b)) = (index_of(region.first_bar), index_of(region.last_bar)) else {
                continue;
            };
            let overlaps = a < range.end && b >= range.start;
            let inside = a >= range.start && b < range.end;
            if overlaps && !inside {
                return Ok(Outcome::stopped(Problem::RegionCrossesSection, "", cursor));
            }
        }
    }
    let props: Vec<_> = score.master_bars[range.clone()]
        .iter()
        .map(|b| b.properties())
        .collect();
    let marks: Vec<(usize, SectionText, Option<model::Groove>)> = score
        .sections
        .iter()
        .filter(|s| range.contains(&s.first_bar))
        .map(|s| {
            (
                s.first_bar - range.start,
                SectionText {
                    letter: s.letter.clone(),
                    name: s.name.clone(),
                },
                s.groove,
            )
        })
        .collect();
    let tempo: Vec<(usize, timing::Rational, model::Tempo)> = score
        .tempo_changes
        .iter()
        .filter(|c| range.contains(&c.bar))
        .map(|c| (c.bar - range.start, c.offset, c.tempo()))
        .collect();
    // The automation points inside the range, per lane (target and points as bar offset,
    // offset into the bar, value, shape).
    let lanes: Vec<(model::AutomationTarget, Vec<automation::NewPoint>)> = score
        .automation
        .iter()
        .map(|lane| {
            let points = lane
                .points
                .iter()
                .filter(|p| range.contains(&p.bar))
                .map(|p| (p.bar - range.start, p.offset, p.value, p.shape))
                .collect();
            (lane.target, points)
        })
        .filter(|(_, points): &(_, Vec<_>)| !points.is_empty())
        .collect();
    // Content of the master-grid bars of every staff.
    let mut contents: Vec<(Id, usize, u8, Vec<model::Beat>)> = Vec::new();
    let mut signs: Vec<(Id, usize, model::Simile)> = Vec::new();
    for staff in score.tracks.iter().flat_map(|t| &t.staves) {
        for (offset, bar) in staff.bars[range.clone()].iter().enumerate() {
            let mut played = bar;
            if let Some(sign) = score.simile(staff, range.start + offset) {
                // The copy has other bars before it: a sign that repeats those before the
                // range is written out, the others stay.
                if offset >= sign.back() {
                    signs.push((staff.id, offset, sign));
                } else {
                    played = score.played_bar(staff, range.start + offset);
                }
            }
            for voice in &played.voices {
                contents.push((staff.id, offset, voice.slot, voice.beats.clone()));
            }
        }
    }
    // Regions wholly inside: staff, first and last bar (offsets), the local bars.
    let mut regions = Vec::new();
    for staff in score.tracks.iter().flat_map(|t| &t.staves) {
        for region in &staff.regions {
            let (Some(a), Some(b)) = (index_of(region.first_bar), index_of(region.last_bar)) else {
                continue;
            };
            if a >= range.start && b < range.end {
                regions.push((staff.id, a - range.start, b - range.start, region.clone()));
            }
        }
    }
    doc.group(|doc| {
        doc.apply(Op::InsertMasterBars {
            before,
            bars: props,
        })?;
        let ids = doc.created().to_vec();
        for (offset, text, groove) in marks {
            doc.apply(Op::SetSection {
                bar: ids[offset],
                section: Some(text),
            })?;
            if groove.is_some() {
                doc.apply(Op::SetSectionGroove {
                    bar: ids[offset],
                    groove,
                })?;
            }
        }
        for (staff, offset, slot, beats) in contents {
            doc.apply(Op::SetVoice {
                voice: VoiceRef {
                    staff,
                    bar: ids[offset],
                    voice: slot,
                },
                beats,
            })?;
        }
        for (staff, offset, simile) in signs {
            doc.apply(Op::SetSimile {
                staff,
                bar: ids[offset],
                simile: Some(simile),
            })?;
        }
        for (offset, at, tempo) in tempo {
            doc.apply(Op::AddTempoChange {
                bar: ids[offset],
                offset: at,
                tempo,
            })?;
        }
        for (target, points) in lanes {
            // The new bars' indices: the copy sits in front of `before`.
            let first = match before {
                Some(before) => doc
                    .score()
                    .master_bar_index(before)
                    .map(|i| i - ids.len())
                    .ok_or(Error::NotFound("bar", before))?,
                None => doc.score().master_bars.len() - ids.len(),
            };
            let points: Vec<_> = points
                .into_iter()
                .map(|(bar, offset, value, shape)| (first + bar, offset, value, shape))
                .collect();
            automation::write(doc, target, 0..0, &points)?;
        }
        for (staff, a, b, region) in regions {
            doc.apply(Op::AddMeterRegion {
                staff,
                first_bar: ids[a],
                last_bar: ids[b],
                time_signatures: region.bars.iter().map(|l| l.time_signature).collect(),
            })?;
            // The region first, then its local bars.
            let created = doc.created().to_vec();
            for (local, new) in region.bars.iter().zip(created.iter().skip(1)) {
                for voice in &local.bar.voices {
                    doc.apply(Op::SetVoice {
                        voice: VoiceRef {
                            staff,
                            bar: *new,
                            voice: voice.slot,
                        },
                        beats: voice.beats.clone(),
                    })?;
                }
            }
        }
        Ok(ids)
    })
    .map(|ids| {
        Outcome::at(CursorRef {
            bar: ids[0],
            beat: None,
            ..cursor
        })
    })
}
