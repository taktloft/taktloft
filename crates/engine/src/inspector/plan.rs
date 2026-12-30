// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Turning one inspector change into operations: [`plan`] reads what changed and answers the
//! operations of the one undo step.

use document::{BeatRef, NewTrack, Op, SectionText, TrackProperty, VoiceRef};
use model::{Dynamic, Id, KeySignature, MasterBarProperties, MetaField, Score, Tempo};
use timing::{Rational, TimeSignature};

use crate::api::{
    self, Changes, DurationJson, MAX_REPEAT, Scope, TempoJson, parse_duration, parse_dynamic,
};
use crate::change_instrument::change_instrument;
use crate::edit::{self, CursorRef, Problem, Selection};
use crate::{Error, MAX_FRET, tracks};

use super::effects::{apply_beat_fx, apply_marks, apply_note_fx, drop_strings, refret, slur_ends};
use super::pickup;
use super::read::{parse_groove, track_of};
use super::strings;
use super::{
    parse_clef, parse_color, parse_feel, parse_fermata, parse_jump, parse_list, parse_pedal,
    parse_simile, parse_target, rejected,
};

/// The master bars a signature change reaches: the target's, and with `UntilNextChange` the
/// ones after it that had the same value, up to the first that differs.
fn signature_range<T: PartialEq>(
    score: &Score,
    index: usize,
    scope: Scope,
    value: impl Fn(&model::MasterBar) -> T,
) -> Vec<usize> {
    let old = value(&score.master_bars[index]);
    let mut range = vec![index];
    if scope == Scope::UntilNextChange {
        for (k, bar) in score.master_bars.iter().enumerate().skip(index + 1) {
            if value(bar) != old {
                break;
            }
            range.push(k);
        }
    }
    range
}

/// A place in a bar from a request's `[numerator, denominator]` (default: the bar's start).
fn tempo_position(offset: Option<[i64; 2]>) -> Result<Rational, Error> {
    match offset {
        None => Ok(Rational::ZERO),
        Some([n, d]) if n >= 0 && d > 0 => Ok(Rational::new(n, d)),
        Some(_) => Err(Error::Request("not a tempo position".into())),
    }
}

/// The operation that sets (`Some`) or removes (`None`) the tempo change `existing` (by ID, else
/// the one at the bar and offset), moving it to `index` and `offset`; nothing for a removal
/// where there is none.
fn tempo_op(
    score: &Score,
    index: usize,
    offset: Rational,
    existing: Option<Id>,
    tempo: Option<&TempoJson>,
) -> Result<Option<Op>, Error> {
    let bar = score.master_bars[index].id;
    let existing = match existing {
        Some(id) => Some(
            score
                .tempo_changes
                .iter()
                .find(|c| c.id == id)
                .ok_or(crate::not_found("tempo change", id))?,
        ),
        None => score
            .tempo_changes
            .iter()
            .find(|c| c.bar == index && c.offset == offset),
    };
    Ok(match (tempo, existing) {
        (None, Some(change)) => Some(Op::RemoveTempoChange { change: change.id }),
        (None, None) => None,
        (Some(t), existing) => {
            let [n, d] = t.beat_unit;
            if t.beats_per_minute <= 0.0 || n <= 0 || d <= 0 {
                return Err(Error::Request("not a tempo".into()));
            }
            let unit = Rational::new(n, d);
            let tempo = Tempo {
                quarters_per_minute: t.beats_per_minute * unit.to_f64() * 4.0,
                beats_per_minute: t.beats_per_minute,
                beat_unit: unit,
                ramp_to_next: t.ramp,
                text: match (&t.text, existing) {
                    (Some(text), _) => text.trim().to_string(),
                    (None, Some(change)) => change.text.clone(),
                    (None, None) => String::new(),
                },
            };
            Some(match existing {
                Some(change) => Op::SetTempoChange {
                    change: change.id,
                    bar,
                    offset,
                    tempo,
                },
                None => Op::AddTempoChange { bar, offset, tempo },
            })
        }
    })
}

/// Adds a change of a beat's pedal mark to `ops`, which may change something else of that beat.
fn merge_pedal(ops: &mut Vec<Op>, op: Op) {
    if let Op::SetBeatProperties { beat, properties } = &op {
        for planned in ops.iter_mut() {
            match planned {
                Op::SetBeatProperties {
                    beat: same,
                    properties: other,
                } if same == beat => {
                    other.marks.pedal = properties.marks.pedal;
                    return;
                }
                _ => {}
            }
        }
    }
    ops.push(op);
}

pub(super) fn plan(
    score: &Score,
    entry: &edit::EntryState,
    cursor: &CursorRef,
    selection: Option<&Selection>,
    ch: &Changes,
    notices: &mut Vec<(Problem, String)>,
) -> Result<Vec<Op>, Error> {
    let _ = entry;
    let mut ops: Vec<Op> = Vec::new();
    let bar_index = edit::master_index(score, cursor.bar).filter(|&i| i < score.master_bars.len());
    let need_bar = || bar_index.ok_or(crate::not_found("bar", cursor.bar));

    // Beats and notes.
    if ch.duration.is_some() || ch.dynamic.is_some() || ch.beat_effects.is_some() {
        let beats = edit::target_beats(score, cursor, selection);
        if beats.is_empty() {
            return Err(rejected(Problem::NothingSelected, ""));
        }
        let duration = ch
            .duration
            .as_ref()
            .map(|d: &DurationJson| parse_duration(d))
            .transpose()?;
        let dynamic = ch.dynamic.as_deref().map(parse_dynamic).transpose()?;
        for (n, (target, beat)) in beats.iter().enumerate() {
            let mut p = beat.properties();
            if let Some(d) = duration {
                edit::grace::set_duration(&mut p, d);
            }
            if let Some(d) = dynamic {
                p.dynamic = d;
            }
            if let Some(fx) = &ch.beat_effects {
                apply_beat_fx(&mut p, fx, n == 0)?;
                apply_marks(&mut p.marks, fx, slur_ends(&beats, n))?;
            }
            if p != beat.properties() {
                ops.push(Op::SetBeatProperties {
                    beat: *target,
                    properties: p,
                });
            }
        }
    }
    if let Some(kind) = ch.beat_effects.as_ref().and_then(|fx| fx.fermata.as_ref()) {
        let kind = kind.as_deref().map(parse_fermata).transpose()?;
        let place = edit::fermata::place(score, cursor, selection)
            .ok_or_else(|| rejected(Problem::NoBeat, ""))?;
        ops.push(edit::fermata::set(score, place, kind));
    }
    if let Some(mark) = ch.beat_effects.as_ref().and_then(|fx| fx.pedal.as_ref()) {
        let mark = mark.as_deref().map(parse_pedal).transpose()?;
        let marks = edit::pedal::set(score, cursor, selection, mark)
            .ok_or_else(|| rejected(Problem::KeyboardOnly, ""))?;
        for op in marks {
            merge_pedal(&mut ops, op);
        }
    }
    if let Some(fx) = &ch.note_effects {
        let notes = edit::target_notes(score, cursor, selection);
        if notes.is_empty() {
            return Err(rejected(Problem::NothingSelected, ""));
        }
        for (target, note) in notes {
            let mut changed = note.clone();
            apply_note_fx(&mut changed, fx)?;
            if !edit::pedal::on_staff(score, target.beat.voice.staff) {
                changed.effects.finger = note.effects.finger;
            }
            if changed.tied != note.tied {
                ops.push(Op::SetTie {
                    note: target,
                    tied: changed.tied,
                });
            }
            if changed.effects != note.effects {
                ops.push(Op::SetNoteEffects {
                    note: target,
                    effects: changed.effects,
                });
            }
        }
    }

    // Bars.
    let master = |index: usize| {
        let bar = &score.master_bars[index];
        (bar.id, bar.properties())
    };
    if let Some(change) = &ch.time_signature {
        let [numerator, denominator] = change.value;
        if numerator == 0 || denominator == 0 || !denominator.is_power_of_two() || denominator > 64
        {
            return Err(Error::Request("not a time signature".into()));
        }
        let index = need_bar()?;
        for k in signature_range(score, index, change.scope, |b| b.time_signature) {
            let (id, mut properties) = master(k);
            properties.time_signature = TimeSignature {
                numerator,
                denominator,
            };
            ops.push(Op::SetMasterBarProperties {
                bar: id,
                properties,
            });
        }
    }
    if let Some(change) = &ch.clef {
        let value = (parse_clef(&change.value.name)?, change.value.octaves);
        let until_next = change.scope == Scope::UntilNextChange;
        let clefs = edit::clef::set(score, cursor, selection, value, until_next);
        ops.extend(clefs.map_err(|problem| rejected(problem, ""))?);
    }
    if let Some(change) = &ch.key_signature {
        if !(-7..=7).contains(&change.value.accidentals) {
            return Err(Error::Request("not a key signature".into()));
        }
        let index = need_bar()?;
        for k in signature_range(score, index, change.scope, |b| b.key_signature) {
            let (id, mut properties) = master(k);
            properties.key_signature = KeySignature {
                accidentals: change.value.accidentals,
                minor: change.value.minor,
            };
            ops.push(Op::SetMasterBarProperties {
                bar: id,
                properties,
            });
        }
    }
    if let Some(bar) = &ch.bar {
        let (id, mut properties): (Id, MasterBarProperties) = master(need_bar()?);
        if let Some(v) = bar.repeat_start {
            properties.repeat_start = v;
        }
        if let Some(v) = bar.repeat_end {
            if v.is_some_and(|n| n > MAX_REPEAT) {
                return Err(Error::Request(format!(
                    "a range is played at most {MAX_REPEAT} times"
                )));
            }
            properties.repeat_end = v.filter(|n| *n >= 2);
        }
        if let Some(names) = &bar.targets {
            properties.targets = parse_list(names, parse_target)?;
        }
        if let Some(names) = &bar.jumps {
            properties.jumps = parse_list(names, parse_jump)?;
        }
        if let Some(v) = bar.alternate_endings {
            properties.alternate_endings = v;
        }
        if let Some(v) = &bar.triplet_feel {
            properties.triplet_feel = parse_feel(v)?;
        }
        if let Some(v) = bar.double_bar {
            properties.double_bar = v;
        }
        if let Some(v) = bar.free_time {
            properties.free_time = v;
        }
        if let Some(on) = bar.pickup
            && on != properties.pickup
        {
            if id != score.master_bars[0].id {
                return Err(Error::Request("only the first bar can be a pickup".into()));
            }
            properties.pickup = on;
            let (moves, by) = if on {
                pickup::without_filler(score)
            } else {
                pickup::filled_up(score)
            };
            ops.extend(moves);
            // The fermatas stay over their beats; one over a rest that goes, goes.
            for fermata in &mut properties.fermatas {
                fermata.offset += by;
            }
            properties.fermatas.retain(|f| f.offset >= Rational::ZERO);
        }
        if let Some(sign) = &bar.simile {
            let sign = sign.as_deref().map(parse_simile).transpose()?;
            let signs = edit::simile::set(score, cursor, selection, sign);
            ops.extend(signs.map_err(|problem| rejected(problem, ""))?);
        }
        if let Some(text) = &bar.text {
            let content = edit::locate(score, cursor.staff, cursor.bar).map(|here| here.bar);
            let Some((voice, beat)) = content.and_then(|b| edit::first_beat(b, cursor.voice))
            else {
                return Err(rejected(Problem::NoBeat, ""));
            };
            let mut properties = beat.properties();
            properties.text = edit::typed(text);
            ops.push(Op::SetBeatProperties {
                beat: BeatRef {
                    voice: VoiceRef {
                        staff: cursor.staff,
                        bar: cursor.bar,
                        voice,
                    },
                    beat: beat.id,
                },
                properties,
            });
        }
        ops.push(Op::SetMasterBarProperties {
            bar: id,
            properties,
        });
    }
    if let Some(tempo) = &ch.tempo {
        let index = need_bar()?;
        let offset = tempo_position(ch.tempo_offset)?;
        let existing = match &ch.tempo_change {
            Some(id) => Some(id.id()?),
            None => None,
        };
        ops.extend(tempo_op(score, index, offset, existing, tempo.as_ref())?);
    }
    // Several tempo edits of the lane panel: all in this one command, so one undo step.
    for edit in ch.tempo_edits.iter().flatten() {
        let bar = edit.bar.id()?;
        let index = edit::master_index(score, bar)
            .filter(|&i| i < score.master_bars.len())
            .ok_or(crate::not_found("bar", bar))?;
        let offset = tempo_position(edit.offset)?;
        ops.extend(tempo_op(
            score,
            index,
            offset,
            Some(edit.change.id()?),
            edit.tempo.as_ref(),
        )?);
    }
    if let Some(section) = &ch.section {
        let bar = score.master_bars[need_bar()?].id;
        ops.push(Op::SetSection {
            bar,
            section: section.as_ref().map(|s| SectionText {
                letter: s.letter.clone(),
                name: s.name.clone(),
            }),
        });
    }

    if let Some(groove) = &ch.groove {
        let index = need_bar()?;
        let section = score.section_at(index).ok_or_else(|| {
            Error::Request("a groove belongs to a section: name this bar's section first".into())
        })?;
        ops.push(Op::SetSectionGroove {
            bar: score.master_bars[section.first_bar].id,
            groove: groove.as_ref().map(parse_groove).transpose()?,
        });
    }

    // Tracks and staves.
    if let Some(track) = &ch.track {
        let id = match &track.track {
            Some(id) => id.id()?,
            None => {
                track_of(score, cursor.staff)
                    .ok_or(crate::not_found("staff", cursor.staff))?
                    .1
                    .id
            }
        };
        if let Some(name) = &track.name {
            ops.push(Op::SetTrackProperty {
                track: id,
                property: TrackProperty::Name(name.clone()),
            });
        }
        if let Some(name) = &track.short_name {
            ops.push(Op::SetTrackProperty {
                track: id,
                property: TrackProperty::ShortName(name.clone()),
            });
        }
        if let Some(color) = &track.color {
            ops.push(Op::SetTrackProperty {
                track: id,
                property: TrackProperty::Color(parse_color(color)?),
            });
        }
        if track.drum_lanes.is_some() || track.drum_collapsed.is_some() {
            let current = &score
                .tracks
                .iter()
                .find(|t| t.id == id)
                .ok_or(crate::not_found("track", id))?;
            let kit = &current.instrument.drum_pieces;
            let collapsed = track
                .drum_collapsed
                .as_ref()
                .map(|names| crate::drums::parse_groups(names))
                .transpose()?;
            let lanes = match &track.drum_lanes {
                Some(Some(lanes)) => Some(model::DrumLanes {
                    lanes: crate::drums::parse_lanes(kit, lanes)?,
                    // New lanes keep the groups collapsed as they were.
                    collapsed: collapsed.unwrap_or_else(|| {
                        current
                            .drum_lanes
                            .as_ref()
                            .map(|l| l.collapsed.clone())
                            .unwrap_or_default()
                    }),
                }),
                Some(None) => None,
                None => {
                    let mut lanes = current.drum_lanes.clone().ok_or_else(|| {
                        Error::Request("collapsed groups need the drum lanes".into())
                    })?;
                    lanes.collapsed = collapsed.unwrap_or_default();
                    Some(lanes)
                }
            };
            ops.push(Op::SetTrackProperty {
                track: id,
                property: TrackProperty::DrumLanes(lanes),
            });
        }
        if let Some(instrument) = &track.instrument {
            let current = score
                .tracks
                .iter()
                .find(|t| t.id == id)
                .ok_or(crate::not_found("track", id))?;
            ops.extend(change_instrument(
                score, current, instrument, track.bank, notices,
            )?);
        } else if let Some(bank) = track.bank {
            let current = score
                .tracks
                .iter()
                .find(|t| t.id == id)
                .ok_or(crate::not_found("track", id))?;
            if bank > 127 {
                return Err(Error::Request(format!("no bank or kit {bank}: 0–127")));
            }
            ops.push(Op::SetTrackProperty {
                track: id,
                property: TrackProperty::Instrument(model::Instrument {
                    midi_bank: bank,
                    ..current.instrument.clone()
                }),
            });
        }
        if let Some(notation) = track.notation {
            let current = score
                .tracks
                .iter()
                .find(|t| t.id == id)
                .ok_or(crate::not_found("track", id))?;
            let fretted = current.instrument.kind == model::InstrumentKind::Fretted;
            // Nothing chosen shows standard notation: that is what it has so far.
            let standard = current.notation.shown(fretted).standard;
            ops.push(Op::SetTrackProperty {
                track: id,
                property: TrackProperty::Notation(model::Notation {
                    standard: notation.standard.unwrap_or(standard),
                    tab: notation.tab.unwrap_or(current.notation.tab),
                    slash: notation.slash.unwrap_or(current.notation.slash),
                }),
            });
        }
        if track.humanize.is_some() || track.adrian_mode.is_some() {
            let current = score
                .tracks
                .iter()
                .find(|t| t.id == id)
                .ok_or(crate::not_found("track", id))?;
            let mut humanize = current.humanize;
            if let Some(on) = track.adrian_mode {
                humanize = humanize.with_adrian(on);
            }
            if let Some(percent) = track.humanize {
                if percent > humanize.max() {
                    return Err(Error::Request(format!(
                        "humanize is a percent, 0 to {}, not {percent}",
                        humanize.max()
                    )));
                }
                humanize = humanize.with_percent(percent);
            }
            if humanize != current.humanize {
                ops.push(Op::SetTrackProperty {
                    track: id,
                    property: TrackProperty::Humanize(humanize),
                });
            }
        }
        if let Some(grand) = track.grand_staff {
            let current = score
                .tracks
                .iter()
                .find(|t| t.id == id)
                .ok_or(crate::not_found("track", id))?;
            if grand {
                ops.extend(tracks::split_staff(current)?);
            } else {
                let mut stats = fingering::Stats::default();
                ops.extend(tracks::merge_staves(score, current, &mut stats)?);
                crate::edit::fingering_notices(&stats, notices);
            }
        }
    }
    if let Some(tuning) = &ch.tuning {
        let staff = tuning.staff.id()?;
        if tuning.strings.is_empty() || tuning.strings.len() > 12 {
            return Err(Error::Request("a staff has 1 to 12 strings".into()));
        }
        let capo = staff_capo(score, staff)?;
        if let Some(shift) = tuning.shift {
            let keep_pitches = match tuning.keep.as_str() {
                "frets" => false,
                "pitches" => true,
                other => return Err(Error::Request(format!("not a keep rule: {other}"))),
            };
            if shift.unsigned_abs() > 11 {
                return Err(Error::Request("a shift of strings is at most 11".into()));
            }
            let (moves, removed) = strings::restring(
                score,
                staff,
                &tuning.strings,
                capo,
                i32::from(shift),
                keep_pitches,
            )?;
            if removed > 0 {
                notices.push((Problem::NotesRemoved, removed.to_string()));
            }
            ops.extend(moves);
            ops.extend(strings::reshape_chords(
                score,
                staff,
                tuning.strings.len(),
                i32::from(shift),
            ));
        } else {
            match tuning.keep.as_str() {
                "frets" => {
                    let (removals, removed) = drop_strings(score, staff, tuning.strings.len());
                    if removed > 0 {
                        notices.push((Problem::NotesRemoved, removed.to_string()));
                    }
                    ops.extend(removals);
                }
                "pitches" => ops.extend(refret(score, staff, &tuning.strings, capo)?),
                other => return Err(Error::Request(format!("not a keep rule: {other}"))),
            }
        }
        ops.push(Op::SetTuning {
            staff,
            tuning: tuning.strings.clone(),
        });
    }
    if let Some(capo) = &ch.capo {
        let staff = capo.staff.id()?;
        if capo.fret > MAX_FRET {
            return Err(Error::Request("the capo is too high".into()));
        }
        match capo.keep.as_str() {
            "frets" => {}
            "pitches" => {
                let tuning = staff_tuning(score, staff)?;
                ops.extend(refret(score, staff, &tuning, capo.fret)?);
            }
            other => return Err(Error::Request(format!("not a keep rule: {other}"))),
        }
        ops.push(Op::SetCapo {
            staff,
            fret: capo.fret,
        });
    }

    // Song information.
    if let Some(song) = &ch.song {
        let fields = [
            (MetaField::Title, &song.title),
            (MetaField::Subtitle, &song.subtitle),
            (MetaField::Artist, &song.artist),
            (MetaField::Album, &song.album),
            (MetaField::Words, &song.words),
            (MetaField::Music, &song.music),
            (MetaField::Copyright, &song.copyright),
            (MetaField::Tabber, &song.tabber),
            (MetaField::Instructions, &song.instructions),
            (MetaField::Notices, &song.notices),
        ];
        for (field, text) in fields {
            if let Some(text) = text
                && score.meta.get(field) != text
            {
                ops.push(Op::SetMeta {
                    field,
                    text: text.clone(),
                });
            }
        }
    }

    // The stylesheet.
    if let Some(change) = &ch.stylesheet {
        ops.extend(crate::stylesheet::change_ops(&score.stylesheet, change)?);
    }

    // The track list.
    if let Some(add) = &ch.add_track {
        let new: NewTrack = tracks::new_track(
            &add.instrument,
            add.name.clone(),
            add.short_name.clone(),
            score.tracks.len(),
            add.bank,
        )?;
        let position = |id: &api::IdText| -> Result<usize, Error> {
            let id = id.id()?;
            score
                .tracks
                .iter()
                .position(|t| t.id == id)
                .ok_or(crate::not_found("track", id))
        };
        let before = match (&add.after, &add.before) {
            (Some(_), Some(_)) => {
                return Err(Error::Request(
                    "addTrack takes `after` or `before`, not both".into(),
                ));
            }
            (Some(after), None) => score.tracks.get(position(after)? + 1).map(|t| t.id),
            (None, Some(before)) => Some(score.tracks[position(before)?].id),
            (None, None) => None,
        };
        ops.push(Op::AddTrack { before, track: new });
    }
    if let Some(remove) = &ch.remove_track {
        let id = remove.id()?;
        if score.tracks.len() <= 1 {
            return Err(rejected(Problem::LastTrack, ""));
        }
        ops.push(Op::RemoveTrack { track: id });
    }
    if let Some(change) = &ch.move_track {
        ops.push(Op::MoveTrack {
            track: change.track.id()?,
            before: change.before.as_ref().map(api::IdText::id).transpose()?,
        });
    }
    let _: Option<Dynamic> = None;
    Ok(ops)
}

fn staff_capo(score: &Score, staff: Id) -> Result<u8, Error> {
    let (_, track) = track_of(score, staff).ok_or(crate::not_found("staff", staff))?;
    Ok(track
        .staves
        .iter()
        .find(|s| s.id == staff)
        .map_or(0, |s| s.capo_fret))
}

fn staff_tuning(score: &Score, staff: Id) -> Result<Vec<u8>, Error> {
    let (_, track) = track_of(score, staff).ok_or(crate::not_found("staff", staff))?;
    Ok(track
        .staves
        .iter()
        .find(|s| s.id == staff)
        .map_or_else(Vec::new, |s| s.tuning.clone()))
}
