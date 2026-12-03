// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inspector's API (see [`crate::api`]): what is under the cursor or in the selection as
//! JSON, and the changes the inspector and the edit palette make, each one undo step.

use std::time::Instant;

use document::{NewTrack, Op, SectionText, TrackProperty, VoiceRef};
use model::{
    Beat, BeatProperties, DirectionJump, DirectionTarget, Dynamic, Fade, Grace, Hairpin, Harmonic,
    Id, InstrumentKind, KeySignature, MasterBarProperties, MetaField, Note, NotePitch, Score, Slap,
    Stroke, StrokeDirection, StrokeKind, Tempo, Track, TripletFeel, articulation, slide,
};
use serde_json::{Map, Value, json};
use timing::{Rational, TimeSignature};

use crate::api::{
    self, Changes, DurationJson, FEEL_NAMES, GRID_NAMES, GrooveJson, InspectorSet, JUMP_NAMES,
    MAX_REPEAT, PartialBeatFx, PartialNoteFx, Scope, TARGET_NAMES, Target, TempoJson,
    duration_json, dynamic_name, parse, parse_duration, parse_dynamic, tri,
};
use crate::edit::{self, CursorRef, Problem, Selection};
use crate::protocol::Extras;
use crate::{Engine, Error, MAX_FRET, chords, meter, micros, techniques, tracks};

fn rejected(problem: Problem, detail: impl Into<String>) -> Error {
    Error::Rejected(problem, detail.into())
}

fn color_text(color: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}

fn parse_color(text: &str) -> Result<[u8; 3], Error> {
    let hex = text.strip_prefix('#').unwrap_or(text);
    if hex.len() != 6 {
        return Err(Error::Request(format!("not a colour: {text}")));
    }
    let byte = |k: usize| {
        u8::from_str_radix(&hex[k..k + 2], 16)
            .map_err(|_| Error::Request(format!("not a colour: {text}")))
    };
    Ok([byte(0)?, byte(2)?, byte(4)?])
}

fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |c| {
        c.to_lowercase().collect::<String>() + chars.as_str()
    })
}

fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |c| {
        c.to_uppercase().collect::<String>() + chars.as_str()
    })
}

// ---- Reading ---------------------------------------------------------------------------------

fn track_json(score: &Score, index: usize, track: &Track) -> Value {
    let kind = match track.instrument.kind {
        InstrumentKind::Fretted => "fretted",
        InstrumentKind::Drums => "drums",
        InstrumentKind::Pitched => "pitched",
    };
    let pickup = track.instrument.pickup.and_then(|p| {
        model::Pickup::ALL
            .iter()
            .find(|(_, candidate)| *candidate == p)
            .map(|(name, _)| *name)
    });
    let _ = score;
    json!({
        "id": track.id.to_string(),
        "index": index,
        "name": track.name,
        "shortName": track.short_name,
        "color": color_text(track.color),
        "instrument": {
            "kind": kind,
            "gpType": track.instrument.gp_type,
            "program": track.instrument.midi_program,
            "pickup": pickup,
        },
        "notation": {
            "standard": track.notation.standard,
            "tab": track.notation.tab,
        },
        "staves": track.staves.iter().map(|s| json!({
            "id": s.id.to_string(),
            "tuning": s.tuning,
            "capo": s.capo_fret,
        })).collect::<Vec<_>>(),
        "drumPieces": track.instrument.drum_pieces.iter().enumerate().map(|(k, p)| json!({
            "index": k,
            "name": p.name,
            "midi": p.midi_note,
            "line": p.staff_line,
        })).collect::<Vec<_>>(),
    })
}

fn groove_json(g: &model::Groove) -> Value {
    json!({
        "grid": GRID_NAMES[g.grid as usize],
        "swingPermille": g.swing_permille(),
        "template": g.template.map(|t| t.key()),
        "amount": g.amount,
    })
}

fn parse_groove(g: &GrooveJson) -> Result<model::Groove, Error> {
    let grid = match GRID_NAMES.iter().position(|n| *n == g.grid) {
        Some(0) => model::SwingGrid::Eighth,
        Some(_) => model::SwingGrid::Sixteenth,
        None => return Err(Error::Request(format!("not a swing grid: {}", g.grid))),
    };
    if !(500..=750).contains(&g.swing_permille) || g.amount > 100 {
        return Err(Error::Request(
            "swing is 50 to 75 percent and the amount 0 to 100".into(),
        ));
    }
    let template = match &g.template {
        None => None,
        Some(key) => Some(
            model::GrooveTemplate::from_key(key)
                .ok_or_else(|| Error::Request(format!("not a groove template: {key}")))?,
        ),
    };
    Ok(model::Groove {
        grid,
        swing: model::Groove::swing_from_permille(g.swing_permille),
        template,
        amount: g.amount,
    })
}

fn bar_json(score: &Score, index: usize) -> Value {
    let bar = &score.master_bars[index];
    let tempo_at = |change: &model::TempoChange| (change.bar, change.offset);
    let in_effect = score
        .tempo_changes
        .iter()
        .filter(|c| tempo_at(c) <= (index, Rational::ZERO))
        .max_by(|a, b| tempo_at(a).cmp(&tempo_at(b)));
    let here = score
        .tempo_changes
        .iter()
        .find(|c| c.bar == index && c.offset.is_zero());
    let section = score.sections.iter().find(|s| s.first_bar == index);
    // The groove is the one of the section the bar belongs to, which may start earlier.
    let in_section = score.section_at(index);
    json!({
        "index": index,
        "id": bar.id.to_string(),
        "timeSignature": [bar.time_signature.numerator, bar.time_signature.denominator],
        "keySignature": {"accidentals": bar.key_signature.accidentals, "minor": bar.key_signature.minor},
        "tempo": in_effect.map(|c| json!({
            "beatsPerMinute": c.beats_per_minute,
            "beatUnit": [c.beat_unit.num(), c.beat_unit.den()],
            "ramp": c.ramp_to_next,
            "text": c.text,
        })),
        "tempoChangeHere": here.map(|c| c.id.to_string()),
        "section": section.map(|s| json!({"id": s.id.to_string(), "letter": s.letter, "name": s.name})),
        "groove": in_section.and_then(|s| s.groove).map(|g| groove_json(&g)),
        "grooveSection": in_section.map(|s| json!({"id": s.id.to_string(), "firstBar": s.first_bar})),
        "repeatStart": bar.repeat_start,
        "repeatEnd": bar.repeat_end,
        "alternateEndings": bar.alternate_endings,
        "targets": bar.targets.iter().map(|&t| TARGET_NAMES[t as usize]).collect::<Vec<_>>(),
        "jumps": bar.jumps.iter().map(|&j| JUMP_NAMES[j as usize]).collect::<Vec<_>>(),
        "tripletFeel": FEEL_NAMES[bar.triplet_feel as usize],
        "doubleBar": bar.double_bar,
    })
}

fn stroke_name(stroke: Option<Stroke>) -> Value {
    match stroke {
        None => Value::Null,
        Some(s) => json!(match (s.direction, s.kind) {
            (StrokeDirection::Down, StrokeKind::Arpeggio) => "arpeggioDown",
            (StrokeDirection::Up, StrokeKind::Arpeggio) => "arpeggioUp",
            (StrokeDirection::Down, StrokeKind::Brush { .. }) => "brushDown",
            (StrokeDirection::Up, StrokeKind::Brush { .. }) => "brushUp",
            (StrokeDirection::Down, StrokeKind::Pick) => "down",
            (StrokeDirection::Up, StrokeKind::Pick) => "up",
        }),
    }
}

/// Each value once, in the order first seen.
fn distinct<I: IntoIterator<Item = Value>>(items: I) -> Value {
    let mut out: Vec<Value> = Vec::new();
    for v in items {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    Value::Array(out)
}

fn beats_json(beats: &[Beat]) -> Value {
    json!({
        "count": beats.len(),
        "duration": tri(beats.iter().map(|b| duration_json(b.duration))),
        // Each duration once, so every tile (value, dot, tuplet) can tell all, none or some
        // apart on its own when the durations differ (issue #315).
        "durations": distinct(beats.iter().map(|b| duration_json(b.duration))),
        "dynamic": tri(beats.iter().map(|b| json!(dynamic_name(b.dynamic)))),
        "rest": tri(beats.iter().map(|b| json!(b.is_rest()))),
        "tremoloPicking": tri(beats.iter().map(|b| json!(b.marks.tremolo_picking))),
        "stroke": tri(beats.iter().map(|b| stroke_name(b.stroke))),
        "fade": tri(beats.iter().map(|b| match b.marks.fade {
            None => Value::Null,
            Some(Fade::In) => json!("in"),
            Some(Fade::Out) => json!("out"),
            Some(Fade::VolumeSwell) => json!("swell"),
        })),
        "hairpin": tri(beats.iter().map(|b| match b.marks.hairpin {
            None => Value::Null,
            Some(Hairpin::Crescendo) => json!("crescendo"),
            Some(Hairpin::Decrescendo) => json!("decrescendo"),
        })),
        "slap": tri(beats.iter().map(|b| match b.marks.slap {
            None => Value::Null,
            Some(Slap::Tap) => json!("tap"),
            Some(Slap::Slap) => json!("slap"),
            Some(Slap::Pop) => json!("pop"),
        })),
        "whammy": tri(beats.iter().map(|b| {
            techniques::preset_json(b.marks.whammy.as_ref(), techniques::whammy_kind)
        })),
        "whammyPoints": tri(beats.iter().map(|b| techniques::points_json(b.marks.whammy.as_ref()))),
        "chord": tri(beats.iter().map(|b| json!(b.chord.map(|c| c.to_string())))),
        // The syllable of each lyric line (always five entries), and whether the beat can
        // carry one (a struck note: no rest, grace beat or tied note).
        "lyrics": tri(beats.iter().map(|b| {
            let lines: Vec<&str> = (0..model::MAX_LYRIC_LINES)
                .map(|line| model::lyric_line(&b.lyrics, line))
                .collect();
            json!(lines)
        })),
        "sung": tri(beats.iter().map(|b| json!(b.is_sung()))),
        "grace": tri(beats.iter().map(|b| match b.grace {
            None => Value::Null,
            Some(Grace::BeforeBeat) => json!("before"),
            Some(Grace::OnBeat) => json!("on"),
        })),
    })
}

fn notes_json(notes: &[Note]) -> Value {
    let flag = |f: fn(&Note) -> bool| tri(notes.iter().map(|n| json!(f(n))));
    json!({
        "count": notes.len(),
        "palmMute": flag(|n| n.effects.palm_mute),
        "letRing": flag(|n| n.effects.let_ring),
        "dead": flag(|n| n.effects.dead),
        "ghost": flag(|n| n.effects.ghost),
        "vibrato": flag(|n| n.effects.vibrato),
        "hammerPull": flag(|n| n.effects.hammer_pull),
        "tapped": flag(|n| n.effects.tapped),
        "tied": flag(|n| n.tied),
        "staccato": flag(|n| n.effects.accent_flags & articulation::STACCATO != 0),
        "tenuto": flag(|n| n.effects.accent_flags & articulation::TENUTO != 0),
        "accent": tri(notes.iter().map(|n| {
            let f = n.effects.accent_flags;
            json!(if f & articulation::HEAVY_ACCENT != 0 { "heavy" } else if f & articulation::ACCENT != 0 { "accent" } else { "none" })
        })),
        "slide": tri(notes.iter().map(|n| {
            let f = n.effects.slide_flags;
            json!(if f & slide::LEGATO != 0 { "legato" } else if f & slide::SHIFT != 0 { "shift" } else { "none" })
        })),
        "harmonic": tri(notes.iter().map(|n| json!(n.effects.harmonic.as_ref().map(|h| lower_first(&h.kind))))),
        "bend": flag(|n| n.effects.bend.is_some()),
        "bendPreset": tri(notes.iter().map(|n| {
            techniques::preset_json(n.effects.bend.as_ref(), techniques::bend_kind)
        })),
        "bendPoints": tri(notes.iter().map(|n| techniques::points_json(n.effects.bend.as_ref()))),
        "trill": tri(notes.iter().map(|n| json!(n.effects.trill))),
        "dynamic": tri(notes.iter().map(|n| json!(n.effects.dynamic.map(dynamic_name)))),
    })
}

fn track_of(score: &Score, staff: Id) -> Option<(usize, &Track)> {
    score
        .tracks
        .iter()
        .enumerate()
        .find(|(_, t)| t.staves.iter().any(|s| s.id == staff))
}

impl Engine {
    /// The song's lyrics for the search (issue #99): per track, master bar and lyric line, the
    /// text sung in that bar, its syllables joined into words (a syllable ending in `-` runs on
    /// into the next one, `_` only extends the one before). JSON:
    /// `[{"track": 0, "bar": 2, "line": 0, "text": "Up the stairs to the loft we go,"}, …]`,
    /// in track, bar and line order. The local bars of a track's own meter are not included.
    pub fn lyrics_text(&self) -> String {
        let score = self.document.score();
        let mut out = Vec::new();
        for (index, track) in score.tracks.iter().enumerate() {
            let Some(staff) = track.staves.first() else {
                continue;
            };
            for (bar_index, bar) in staff.bars.iter().enumerate() {
                for line in 0..model::MAX_LYRIC_LINES {
                    let mut text = String::new();
                    for beat in bar.voices.iter().flat_map(|v| v.beats.iter()) {
                        let syllable = model::lyric_line(&beat.lyrics, line).trim();
                        if syllable.is_empty() || syllable == "_" {
                            continue;
                        }
                        match syllable.strip_suffix('-') {
                            Some(stem) => text.push_str(stem),
                            None => {
                                text.push_str(syllable);
                                text.push(' ');
                            }
                        }
                    }
                    let text = text.trim();
                    if !text.is_empty() {
                        out.push(
                            json!({"track": index, "bar": bar_index, "line": line, "text": text}),
                        );
                    }
                }
            }
        }
        Value::Array(out).to_string()
    }

    /// What the inspector shows for a target (`{"cursor": …}` or `{"selection": …}`): the
    /// song, the track, the bar, the beats and notes, and the duration the next typed beat
    /// gets. Values that differ across a selection are `"mixed"`.
    pub fn inspect(&self, request: &str) -> Result<String, Error> {
        let target: Target = parse(request)?;
        let (cursor, selection) = target.resolve()?;
        let score = self.document.score();
        let meta = &score.meta;
        let mut out = Map::new();
        out.insert(
            "song".into(),
            json!({
                "title": meta.title, "subtitle": meta.subtitle, "artist": meta.artist,
                "album": meta.album, "words": meta.words, "music": meta.music,
                "copyright": meta.copyright, "tabber": meta.tabber,
                "instructions": meta.instructions, "notices": meta.notices,
            }),
        );
        out.insert(
            "stylesheet".into(),
            crate::stylesheet::stylesheet_json(&score.stylesheet),
        );
        out.insert(
            "track".into(),
            track_of(score, cursor.staff).map_or(Value::Null, |(i, t)| track_json(score, i, t)),
        );
        out.insert(
            "meter".into(),
            meter::meter_json(score, &cursor, selection.as_ref()),
        );
        out.insert(
            "chords".into(),
            chords::staff_of(score, cursor.staff).map_or(Value::Null, chords::chords_json),
        );
        out.insert(
            "bar".into(),
            edit::master_index(score, cursor.bar)
                .filter(|&i| i < score.master_bars.len())
                .map_or(Value::Null, |i| bar_json(score, i)),
        );
        let beats: Vec<Beat> = edit::target_beats(score, &cursor, selection.as_ref())
            .into_iter()
            .map(|(_, b)| b)
            .collect();
        let entry = edit::entry_duration_at(score, &self.entry, &cursor);
        // At the end slot (no selection), the ghost rest the view draws there: the beat that
        // Enter adds and a typed fret turns into a note (issue #333). The Note tab shows it.
        let ghost = beats.is_empty()
            && selection.is_none()
            && cursor.beat.is_none()
            && edit::master_index(score, cursor.bar).is_some();
        out.insert(
            "beats".into(),
            if ghost {
                let mut json = beats_json(&[edit::new_beat(entry, Vec::new())]);
                json["ghost"] = json!(true);
                json
            } else if beats.is_empty() {
                Value::Null
            } else {
                beats_json(&beats)
            },
        );
        let notes: Vec<Note> = edit::target_notes(score, &cursor, selection.as_ref())
            .into_iter()
            .map(|(_, n)| n)
            .collect();
        out.insert(
            "notes".into(),
            if notes.is_empty() {
                Value::Null
            } else {
                notes_json(&notes)
            },
        );
        out.insert("entry".into(), duration_json(entry));
        Ok(Value::Object(out).to_string())
    }

    /// Applies the changes of a request (`{"target": …, "set": {…}}`) as one undo step and
    /// answers with the update, like an edit. A change that can't be made answers
    /// [`Error::Rejected`] and changes nothing.
    pub fn inspect_set(&mut self, request: &str) -> Result<Vec<u8>, Error> {
        let started = Instant::now();
        let request: InspectorSet = parse(request)?;
        let (cursor, selection) = request.target.resolve()?;
        let mut notes = Vec::new();
        let ops = plan(
            self.document.score(),
            &self.entry,
            &cursor,
            selection.as_ref(),
            &request.set,
            &mut notes,
        )?;
        let chord_changes = chords::wanted(&request.set);
        let mut chord_error = None;
        // A cursor on a staff that a merge removes goes to the track's first staff, at the
        // start of its bar (issue #141).
        let merged_away = ops.iter().find_map(|op| match op {
            Op::RemoveStaff { track, staff } if *staff == cursor.staff => Some(*track),
            _ => None,
        });
        let mut new_cursor = None;
        let mut meter_error = None;
        let result = self.document.group(|doc| {
            // Checked before it changes anything, so a refusal leaves the document alone.
            if let Some(change) = &request.set.meter {
                match meter::apply(doc, &cursor, selection.as_ref(), change) {
                    Ok(moved) => new_cursor = Some(moved),
                    Err(error) => {
                        meter_error = Some(error);
                        return Ok(());
                    }
                }
            }
            for op in ops {
                doc.apply(op)?;
            }
            if chord_changes {
                // Its own errors (a refusal, a bad request) are not the document's.
                chord_error = chords::apply(doc, &cursor, selection.as_ref(), &request.set).err();
            }
            Ok(())
        });
        if let Some(track) = merged_away.filter(|_| result.is_ok()) {
            let score = self.document.score();
            new_cursor = score.tracks.iter().find(|t| t.id == track).map(|t| {
                let staff = &t.staves[0];
                let beat = edit::master_index(score, cursor.bar)
                    .and_then(|i| staff.bars.get(i))
                    .and_then(|bar| bar.voices.iter().find(|v| v.slot == cursor.voice))
                    .and_then(|voice| voice.beats.first())
                    .map(|beat| beat.id);
                CursorRef {
                    staff: staff.id,
                    beat,
                    ..cursor
                }
            });
        }
        let operation = micros(started);
        let layout_started = Instant::now();
        let (flags, columns) = self.relayout();
        let layout_time = micros(layout_started);
        result?;
        if let Some(error) = meter_error {
            return Err(error);
        }
        if let Some(error) = chord_error {
            return Err(error);
        }
        let problem = notes.first().map(|(p, d)| (*p as u32, d.as_str()));
        // A change of meter replaces the bars the cursor was in.
        let cursor = new_cursor.map(|c| {
            let column = self.column_of(c.bar);
            (c, column)
        });
        Ok(self.encode(
            flags,
            &columns,
            operation,
            layout_time,
            started,
            Extras {
                cursor,
                problem,
                ..Extras::default()
            },
        ))
    }
}

// ---- Writing ----------------------------------------------------------------------------------

fn parse_target(name: &str) -> Result<DirectionTarget, Error> {
    use DirectionTarget::*;
    let at = TARGET_NAMES
        .iter()
        .position(|n| *n == name)
        .ok_or_else(|| Error::Request(format!("not a navigation mark: {name}")))?;
    Ok([Coda, DoubleCoda, Segno, SegnoSegno, Fine][at])
}

fn parse_jump(name: &str) -> Result<DirectionJump, Error> {
    use DirectionJump::*;
    let at = JUMP_NAMES
        .iter()
        .position(|n| *n == name)
        .ok_or_else(|| Error::Request(format!("not a jump: {name}")))?;
    Ok([
        DaCapo,
        DaCapoAlCoda,
        DaCapoAlDoubleCoda,
        DaCapoAlFine,
        DalSegno,
        DalSegnoAlCoda,
        DalSegnoAlDoubleCoda,
        DalSegnoAlFine,
        DalSegnoSegno,
        DalSegnoSegnoAlCoda,
        DalSegnoSegnoAlDoubleCoda,
        DalSegnoSegnoAlFine,
        DaCoda,
        DaDoubleCoda,
    ][at])
}

/// Names to a list without duplicates, in the given order.
fn parse_list<T: PartialEq>(
    names: &[String],
    parse: impl Fn(&str) -> Result<T, Error>,
) -> Result<Vec<T>, Error> {
    let mut out = Vec::new();
    for name in names {
        let value = parse(name)?;
        if !out.contains(&value) {
            out.push(value);
        }
    }
    Ok(out)
}

fn parse_feel(name: &str) -> Result<TripletFeel, Error> {
    let at = FEEL_NAMES
        .iter()
        .position(|n| *n == name)
        .ok_or_else(|| Error::Request(format!("not a triplet feel: {name}")))?;
    Ok([
        TripletFeel::None,
        TripletFeel::Triplet8th,
        TripletFeel::Triplet16th,
        TripletFeel::Dotted8th,
        TripletFeel::Dotted16th,
        TripletFeel::Scottish8th,
        TripletFeel::Scottish16th,
    ][at])
}

fn apply_beat_fx(p: &mut BeatProperties, fx: &PartialBeatFx) -> Result<(), Error> {
    if let Some(n) = fx.tremolo_picking {
        p.marks.tremolo_picking = n.min(3);
    }
    if let Some(stroke) = &fx.stroke {
        p.stroke = match stroke.as_deref() {
            None => None,
            Some(name) => {
                let (direction, kind) = match name {
                    "down" => (StrokeDirection::Down, StrokeKind::Pick),
                    "up" => (StrokeDirection::Up, StrokeKind::Pick),
                    "arpeggioDown" => (StrokeDirection::Down, StrokeKind::Arpeggio),
                    "arpeggioUp" => (StrokeDirection::Up, StrokeKind::Arpeggio),
                    // A brush keeps its length when only its direction changes; a new one
                    // has none, and is played at the natural speed of a strum.
                    "brushDown" | "brushUp" => (
                        if name == "brushDown" {
                            StrokeDirection::Down
                        } else {
                            StrokeDirection::Up
                        },
                        match p.stroke.map(|s| s.kind) {
                            Some(kind @ StrokeKind::Brush { .. }) => kind,
                            _ => StrokeKind::Brush {
                                length: Rational::ZERO,
                            },
                        },
                    ),
                    other => return Err(Error::Request(format!("not a stroke: {other}"))),
                };
                Some(Stroke { direction, kind })
            }
        };
    }
    if let Some(fade) = &fx.fade {
        p.marks.fade = match fade.as_deref() {
            None => None,
            Some("in") => Some(Fade::In),
            Some("out") => Some(Fade::Out),
            Some("swell") => Some(Fade::VolumeSwell),
            Some(other) => return Err(Error::Request(format!("not a fade: {other}"))),
        };
    }
    if let Some(hairpin) = &fx.hairpin {
        p.marks.hairpin = match hairpin.as_deref() {
            None => None,
            Some("crescendo") => Some(Hairpin::Crescendo),
            Some("decrescendo") => Some(Hairpin::Decrescendo),
            Some(other) => return Err(Error::Request(format!("not a hairpin: {other}"))),
        };
    }
    if let Some(slap) = &fx.slap {
        p.marks.slap = match slap.as_deref() {
            None => None,
            Some("tap") => Some(Slap::Tap),
            Some("slap") => Some(Slap::Slap),
            Some("pop") => Some(Slap::Pop),
            Some(other) => return Err(Error::Request(format!("not a slap: {other}"))),
        };
    }
    if let Some(whammy) = &fx.whammy {
        p.marks.whammy = whammy
            .as_ref()
            .map(|w| {
                techniques::whammy_preset(&w.kind, w.amount).ok_or_else(|| {
                    Error::Request(format!("not a whammy bar preset: {} {}", w.kind, w.amount))
                })
            })
            .transpose()?;
    }
    if let Some(points) = &fx.whammy_points {
        p.marks.whammy = points
            .as_ref()
            .map(|points| {
                techniques::curve_from_points(
                    points,
                    -techniques::MAX_WHAMMY,
                    techniques::MAX_WHAMMY,
                )
                .map_err(|e| Error::Request(format!("not a whammy bar curve: {e}")))
            })
            .transpose()?;
    }
    if let Some(grace) = &fx.grace {
        p.grace = match grace.as_deref() {
            None => None,
            Some("before") => Some(Grace::BeforeBeat),
            Some("on") => Some(Grace::OnBeat),
            Some(other) => return Err(Error::Request(format!("not a grace: {other}"))),
        };
    }
    Ok(())
}

fn apply_note_fx(note: &mut Note, fx: &PartialNoteFx) -> Result<(), Error> {
    let e = &mut note.effects;
    let set = |target: &mut bool, value: Option<bool>| {
        if let Some(v) = value {
            *target = v;
        }
    };
    set(&mut e.palm_mute, fx.palm_mute);
    set(&mut e.let_ring, fx.let_ring);
    set(&mut e.dead, fx.dead);
    set(&mut e.ghost, fx.ghost);
    set(&mut e.vibrato, fx.vibrato);
    set(&mut e.hammer_pull, fx.hammer_pull);
    set(&mut e.tapped, fx.tapped);
    set(&mut note.tied, fx.tied);
    let bit = |flags: &mut u8, mask: u8, value: Option<bool>| match value {
        Some(true) => *flags |= mask,
        Some(false) => *flags &= !mask,
        None => {}
    };
    bit(&mut e.accent_flags, articulation::STACCATO, fx.staccato);
    bit(&mut e.accent_flags, articulation::TENUTO, fx.tenuto);
    if let Some(accent) = &fx.accent {
        e.accent_flags &= !(articulation::ACCENT | articulation::HEAVY_ACCENT);
        match accent.as_str() {
            "none" => {}
            "accent" => e.accent_flags |= articulation::ACCENT,
            "heavy" => e.accent_flags |= articulation::HEAVY_ACCENT,
            other => return Err(Error::Request(format!("not an accent: {other}"))),
        }
    }
    if let Some(slide_kind) = &fx.slide {
        e.slide_flags &= !(slide::SHIFT | slide::LEGATO);
        match slide_kind.as_str() {
            "none" => {}
            "shift" => e.slide_flags |= slide::SHIFT,
            "legato" => e.slide_flags |= slide::LEGATO,
            other => return Err(Error::Request(format!("not a slide: {other}"))),
        }
    }
    if let Some(harmonic) = &fx.harmonic {
        let fret = match note.pitch {
            NotePitch::Fretted { fret, .. } => f32::from(fret),
            NotePitch::Pitched { midi } => f32::from(midi),
            NotePitch::Drum { .. } => 0.0,
        };
        e.harmonic = harmonic.as_ref().map(|kind| Harmonic {
            kind: upper_first(kind),
            // A natural harmonic's node is the fret it is played on; the others sound an
            // octave above the fretted note, as Guitar Pro stores them.
            fret: if kind.eq_ignore_ascii_case("natural") {
                fret
            } else {
                12.0
            },
        });
    }
    if let Some(bend) = fx.bend {
        // The checkbox keeps a bend that is there (a preset or imported curve).
        e.bend = bend.then(|| {
            e.bend
                .or_else(|| techniques::bend_preset("bend", 100))
                .unwrap_or_default()
        });
    }
    if let Some(preset) = &fx.bend_preset {
        e.bend = preset
            .as_ref()
            .map(|p| {
                techniques::bend_preset(&p.kind, p.amount).ok_or_else(|| {
                    Error::Request(format!("not a bend preset: {} {}", p.kind, p.amount))
                })
            })
            .transpose()?;
    }
    if let Some(points) = &fx.bend_points {
        e.bend = points
            .as_ref()
            .map(|points| {
                techniques::curve_from_points(points, 0.0, techniques::MAX_BEND)
                    .map_err(|e| Error::Request(format!("not a bend curve: {e}")))
            })
            .transpose()?;
    }
    if let Some(trill) = &fx.trill {
        e.trill = *trill;
    }
    if let Some(dynamic) = &fx.dynamic {
        e.dynamic = dynamic.as_deref().map(parse_dynamic).transpose()?;
    }
    Ok(())
}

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

/// The ops for a change of tuning or capo with the notes fingered again so that they keep
/// their pitch (`keep: "pitches"`). Nothing changes if a note can't be fingered.
fn refret(score: &Score, staff_id: Id, new_tuning: &[u8], new_capo: u8) -> Result<Vec<Op>, Error> {
    let (_, track) = track_of(score, staff_id).ok_or(crate::not_found("staff", staff_id))?;
    let staff = track
        .staves
        .iter()
        .find(|s| s.id == staff_id)
        .ok_or(crate::not_found("staff", staff_id))?;
    let mut ops = Vec::new();
    for entry in score.staff_timeline(staff) {
        for voice in &entry.bar.voices {
            let mut changed = false;
            let mut beats = voice.beats.clone();
            for beat in &mut beats {
                let mut taken: Vec<u8> = Vec::new();
                for note in &mut beat.notes {
                    let NotePitch::Fretted { string, fret } = note.pitch else {
                        continue;
                    };
                    let Some(&open) = staff.tuning.get(usize::from(string)) else {
                        continue;
                    };
                    let sounding = i32::from(open) + i32::from(staff.capo_fret) + i32::from(fret);
                    let fits = |s: usize| {
                        let f = sounding - i32::from(new_tuning[s]) - i32::from(new_capo);
                        (0..=i32::from(MAX_FRET)).contains(&f).then_some(f as u8)
                    };
                    let same = usize::from(string);
                    let choice = if same < new_tuning.len() && !taken.contains(&string) {
                        fits(same).map(|f| (string, f))
                    } else {
                        None
                    }
                    .or_else(|| {
                        (0..new_tuning.len())
                            .filter(|s| !taken.contains(&(*s as u8)))
                            .filter_map(|s| fits(s).map(|f| (s as u8, f)))
                            .min_by_key(|(_, f)| *f)
                    });
                    let Some((new_string, new_fret)) = choice else {
                        return Err(rejected(Problem::NoString, ""));
                    };
                    taken.push(new_string);
                    if (new_string, new_fret) != (string, fret) {
                        changed = true;
                    }
                    note.pitch = NotePitch::Fretted {
                        string: new_string,
                        fret: new_fret,
                    };
                }
            }
            if changed {
                ops.push(Op::SetVoice {
                    voice: VoiceRef {
                        staff: staff_id,
                        bar: entry.id,
                        voice: voice.slot,
                    },
                    beats,
                });
            }
        }
    }
    Ok(ops)
}

/// `RemoveNote` for every note on a string the staff won't have any more.
fn drop_strings(score: &Score, staff_id: Id, strings: usize) -> (Vec<Op>, usize) {
    let mut ops = Vec::new();
    let Some((_, track)) = track_of(score, staff_id) else {
        return (ops, 0);
    };
    let Some(staff) = track.staves.iter().find(|s| s.id == staff_id) else {
        return (ops, 0);
    };
    for entry in score.staff_timeline(staff) {
        for voice in &entry.bar.voices {
            for beat in &voice.beats {
                for note in &beat.notes {
                    if matches!(note.pitch, NotePitch::Fretted { string, .. } if usize::from(string) >= strings)
                    {
                        ops.push(Op::RemoveNote {
                            note: document::NoteRef {
                                beat: document::BeatRef {
                                    voice: VoiceRef {
                                        staff: staff_id,
                                        bar: entry.id,
                                        voice: voice.slot,
                                    },
                                    beat: beat.id,
                                },
                                note: note.id,
                            },
                        });
                    }
                }
            }
        }
    }
    let count = ops.len();
    (ops, count)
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

fn plan(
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
        for (target, beat) in beats {
            let mut p = beat.properties();
            if let Some(d) = duration {
                p.duration = d;
            }
            if let Some(d) = dynamic {
                p.dynamic = d;
            }
            if let Some(fx) = &ch.beat_effects {
                apply_beat_fx(&mut p, fx)?;
            }
            if p != beat.properties() {
                ops.push(Op::SetBeatProperties {
                    beat: target,
                    properties: p,
                });
            }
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
        if let Some(notation) = track.notation {
            ops.push(Op::SetTrackProperty {
                track: id,
                property: TrackProperty::Notation(model::Notation {
                    standard: notation.standard,
                    tab: notation.tab,
                }),
            });
        }
        if let Some(grand) = track.grand_staff {
            let current = score
                .tracks
                .iter()
                .find(|t| t.id == id)
                .ok_or(crate::not_found("track", id))?;
            ops.extend(if grand {
                tracks::split_staff(current)?
            } else {
                tracks::merge_staves(score, current)?
            });
        }
    }
    if let Some(tuning) = &ch.tuning {
        let staff = tuning.staff.id()?;
        if tuning.strings.is_empty() || tuning.strings.len() > 12 {
            return Err(Error::Request("a staff has 1 to 12 strings".into()));
        }
        let capo = staff_capo(score, staff)?;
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
        let new: NewTrack = tracks::new_track(&add.preset, add.name.clone(), score.tracks.len())?;
        let before = match &add.after {
            Some(after) => {
                let after = after.id()?;
                let at = score
                    .tracks
                    .iter()
                    .position(|t| t.id == after)
                    .ok_or(crate::not_found("track", after))?;
                score.tracks.get(at + 1).map(|t| t.id)
            }
            None => None,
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
