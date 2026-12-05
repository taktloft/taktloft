// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inspector's API (see [`crate::api`]): what is under the cursor or in the selection as
//! JSON, and the changes the inspector and the edit palette make, each one undo step.

mod effects;
mod plan;
mod read;

use std::time::Instant;

use document::Op;
use model::{Beat, DirectionJump, DirectionTarget, Note, TripletFeel};
use serde_json::{Map, Value, json};

use crate::api::{
    FEEL_NAMES, InspectorSet, JUMP_NAMES, TARGET_NAMES, Target, duration_json, parse,
};
use crate::edit::{self, CursorRef, Problem};
use crate::protocol::Extras;
use crate::{Engine, Error, chords, meter, micros};

use plan::plan;
use read::{bar_json, beats_json, notes_json, track_json, track_of};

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
