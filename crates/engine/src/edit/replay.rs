// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where an undo or redo happened (#863): the cursor and the selection that show what it
//! changed, as if the user had selected it.

use std::collections::{BTreeMap, HashMap, HashSet, hash_map::Entry};

use document::{BeatRef, Replay, StepKind, Touched, VoiceRef};
use model::{Beat, Id, NotePitch, Score};

use super::cursor::staff_of;
use super::selection::master_of;
use super::{CursorRef, Selection};

/// More notes than this are selected as a range of beats, not one by one.
const MOST_NOTES: usize = 2000;

/// What a replay touched, in the score as it is now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// Where the cursor goes; `None`: the change isn't in the score.
    pub cursor: Option<CursorRef>,
    pub selection: Option<Selection>,
    /// The beat of each selected note, in the order of `selection.notes`.
    pub note_beats: Vec<BeatRef>,
    /// Whether the change can be seen in the score (else it is a setting of a track or of the
    /// song, and the cursor is on that track).
    pub in_score: bool,
    /// The track it is about, by its position in the song.
    pub track: Option<usize>,
    /// It is about the master's channel, or about this bus (the player's number).
    pub master: bool,
    pub bus: Option<usize>,
    /// The insert it is about, if that is there now.
    pub insert: Option<u64>,
}

/// Where a voice's beats are: the staff's place in the song, the bar's in the staff.
type Position = (usize, usize, u8, usize);

/// A staff's bars by ID, each with its place in the staff.
type BarsById<'a> = HashMap<Id, (usize, &'a model::Bar)>;

/// The bars of the staves asked for, each staff's timeline made once.
struct Bars<'a> {
    score: &'a Score,
    /// Staff → its place in the song, and its bars.
    staves: HashMap<Id, (usize, BarsById<'a>)>,
}

impl<'a> Bars<'a> {
    fn beats(&mut self, voice: VoiceRef) -> Option<(usize, usize, &'a [Beat])> {
        let score = self.score;
        let (order, bars) = match self.staves.entry(voice.staff) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => {
                let (_, staff) = staff_of(score, voice.staff)?;
                let order = score
                    .tracks
                    .iter()
                    .flat_map(|t| &t.staves)
                    .position(|s| s.id == voice.staff)?;
                let bars = score
                    .staff_timeline(staff)
                    .iter()
                    .enumerate()
                    .map(|(index, bar)| (bar.id, (index, bar.bar)))
                    .collect();
                new.insert((order, bars))
            }
        };
        let &(index, bar) = bars.get(&voice.bar)?;
        let beats = bar.voices.iter().find(|v| v.slot == voice.voice);
        Some((*order, index, beats.map_or(&[][..], |v| &v.beats)))
    }

    fn beat(&mut self, target: BeatRef) -> Option<(Position, &'a Beat)> {
        let (staff, bar, beats) = self.beats(target.voice)?;
        let at = beats.iter().position(|b| b.id == target.beat)?;
        Some(((staff, bar, target.voice.voice, at), beats.get(at)?))
    }
}

/// Whether a step of this kind is about whole bars, whatever it did to the beats in them.
fn about_bars(kind: StepKind) -> bool {
    matches!(
        kind,
        StepKind::Groove
            | StepKind::Section
            | StepKind::BarProperties
            | StepKind::TimeSignature
            | StepKind::Meter
            | StepKind::MoveBars
            | StepKind::InsertBars
            | StepKind::DeleteBars
    )
}

/// Whether a change of this kind selects the bars it changed on every staff: they came, moved or
/// were divided anew. For what only stands at a bar (a tempo, a section's name) the bar is
/// selected on the cursor's staff.
fn on_all_staves(kind: StepKind) -> bool {
    matches!(
        kind,
        StepKind::TimeSignature | StepKind::Meter | StepKind::MoveBars | StepKind::InsertBars
    )
}

/// The place of `replay` in `score`; `cursor` is where the cursor was.
pub(crate) fn place(score: &Score, replay: &Replay, cursor: &CursorRef) -> Place {
    let touched = &replay.touched;
    let kind = replay.kind;
    let mut place = if (StepKind::Pan..=StepKind::Sound).contains(&kind) {
        // The mixer's: the score has nothing to show.
        Place::default()
    } else if kind >= StepKind::Instrument {
        // A step about a whole track (adding one brings its notes along).
        staff(score, touched, cursor).unwrap_or_default()
    } else {
        let found = if about_bars(kind) {
            bars(score, touched, cursor).or_else(|| beats(score, touched, cursor))
        } else {
            beats(score, touched, cursor).or_else(|| bars(score, touched, cursor))
        };
        match found {
            Some(mut place) => {
                if let (Some(selection), Some(at)) = (&mut place.selection, &place.cursor)
                    && selection.whole_bars
                    && !on_all_staves(kind)
                {
                    selection.staves = vec![at.staff];
                }
                place.in_score = true;
                place
            }
            None => staff(score, touched, cursor).unwrap_or_default(),
        }
    };
    place.insert = touched.inserts.iter().copied().find(|id| {
        let mut all = score.mixer.chains.iter().flat_map(|(_, chain)| chain);
        all.any(|i| i.id == *id)
    });
    let strip = strip(score, touched);
    (place.master, place.bus) = (strip == Some(Strip::Master), strip.and_then(Strip::bus));
    if let Some(Strip::Track(track)) = strip {
        place.track = Some(track);
        return place;
    }
    place.track = (|| {
        let staff = place.cursor.as_ref()?.staff;
        track_at(score, staff_of(score, staff)?.0.id)
    })();
    place
}

/// A strip of the mixer.
#[derive(Clone, Copy, PartialEq)]
enum Strip {
    Track(usize),
    Bus(usize),
    Master,
}

impl Strip {
    fn bus(self) -> Option<usize> {
        match self {
            Strip::Bus(bus) => Some(bus),
            _ => None,
        }
    }
}

/// The strip a replay is about: that of the sound, the insert or the level, and only then one
/// whose routing changed (a send that went with an insert).
fn strip(score: &Score, touched: &Touched) -> Option<Strip> {
    let tracks = touched.tracks.iter().filter_map(|&id| track_at(score, id));
    let buses = touched.buses.iter().copied();
    let inserts = touched.inserts.iter().filter_map(|id| {
        let insert = score.mixer.chain(None).iter().find(|i| i.id == *id)?;
        Some(insert.bus().map_or(Strip::Master, Strip::Bus))
    });
    let routed = touched.routed.iter().filter_map(|strip| {
        if strip == "master" {
            return Some(Strip::Master);
        }
        if let Some(id) = strip.strip_prefix("t:").and_then(Id::parse) {
            return track_at(score, id).map(Strip::Track);
        }
        score.mixer.bus_number(strip).map(Strip::Bus)
    });
    tracks
        .map(Strip::Track)
        .chain(buses.map(Strip::Bus))
        .chain(inserts)
        .chain(touched.master.then_some(Strip::Master))
        .chain(routed)
        .next()
}

fn track_at(score: &Score, track: Id) -> Option<usize> {
    score.tracks.iter().position(|t| t.id == track)
}

/// The notes and beats a replay changed.
fn beats(score: &Score, touched: &Touched, cursor: &CursorRef) -> Option<Place> {
    let mut bars = Bars {
        score,
        staves: HashMap::new(),
    };
    // Beats by position; for each the notes, or None for the whole beat.
    let mut hits: BTreeMap<Position, (BeatRef, &Beat, Option<HashSet<Id>>)> = BTreeMap::new();
    for &(target, note) in &touched.notes {
        let Some((at, beat)) = bars.beat(target) else {
            continue;
        };
        let here = beat.notes.iter().any(|n| n.id == note);
        let entry = hits
            .entry(at)
            .or_insert_with(|| (target, beat, Some(HashSet::new())));
        if here && let Some(notes) = &mut entry.2 {
            notes.insert(note);
        }
    }
    let changed = touched.replaced.iter().flat_map(|(voice, before)| {
        let now = bars.beats(*voice).map_or(&[][..], |(_, _, beats)| beats);
        let before: HashMap<Id, &Beat> = before.iter().map(|b| (b.id, b)).collect();
        now.iter()
            .filter(|beat| before.get(&beat.id) != Some(beat))
            .map(|beat| BeatRef {
                voice: *voice,
                beat: beat.id,
            })
            .collect::<Vec<_>>()
    });
    let whole: Vec<BeatRef> = changed.chain(touched.beats.iter().copied()).collect();
    for target in whole {
        if let Some((at, beat)) = bars.beat(target) {
            hits.entry(at).or_insert((target, beat, None));
        }
    }
    let (Some((_, first)), Some((_, last))) = (hits.first_key_value(), hits.last_key_value())
    else {
        return gap(&mut bars, touched, cursor);
    };
    // Every beat has notes to select: these notes. Else (a rest, a note that is gone) the
    // beats, from the first to the last.
    let mut notes = Vec::new();
    let mut note_beats = Vec::new();
    let mut each = true;
    for (target, beat, chosen) in hits.values() {
        let before = notes.len();
        for note in &beat.notes {
            if chosen.as_ref().is_none_or(|c| c.contains(&note.id)) {
                notes.push(note.id);
                note_beats.push(*target);
            }
        }
        each &= notes.len() > before;
    }
    if !each || notes.len() > MOST_NOTES {
        notes.clear();
        note_beats.clear();
    }
    let chosen = notes.first().copied();
    let string = first
        .1
        .notes
        .iter()
        .find(|n| chosen.is_none_or(|c| c == n.id))
        .and_then(|n| match n.pitch {
            NotePitch::Fretted { string, .. } => Some(string),
            _ => None,
        });
    // The order of the hits is by staff first: the range goes by the bars.
    let by_bar = |(staff, bar, voice, beat): &Position| (*bar, *beat, *staff, *voice);
    let start = hits.iter().min_by_key(|(at, _)| by_bar(at));
    let end = hits.iter().max_by_key(|(at, _)| by_bar(at));
    let (start, end) = (start.map_or(first, |s| s.1), end.map_or(last, |e| e.1));
    let mut staves: Vec<Id> = hits.values().map(|(t, ..)| t.voice.staff).collect();
    staves.dedup();
    let voices = hits
        .values()
        .fold(0, |all, (t, ..)| all | (1 << t.voice.voice));
    Some(Place {
        cursor: Some(CursorRef {
            staff: first.0.voice.staff,
            bar: first.0.voice.bar,
            voice: first.0.voice.voice,
            beat: Some(first.0.beat),
            string: string.unwrap_or(cursor.string),
        }),
        selection: Some(Selection {
            start_bar: start.0.voice.bar,
            start_beat: Some(start.0.beat),
            end_bar: end.0.voice.bar,
            end_beat: Some(end.0.beat),
            staves,
            voices,
            pieces: None,
            notes: (!notes.is_empty()).then_some(notes),
            whole_bars: false,
            whole_tracks: false,
        }),
        note_beats,
        ..Place::default()
    })
}

/// Beats went away: the cursor goes to the beat after them, or to the end of the voice.
fn gap(bars: &mut Bars, touched: &Touched, cursor: &CursorRef) -> Option<Place> {
    let deleted = touched.beats.iter().map(|b| (b.voice, None));
    let mut places = touched.voices.iter().copied().chain(deleted);
    places.find_map(|(voice, before)| {
        let (_, _, beats) = bars.beats(voice)?;
        Some(Place {
            cursor: Some(CursorRef {
                staff: voice.staff,
                bar: voice.bar,
                voice: voice.voice,
                beat: before.filter(|id| beats.iter().any(|b| b.id == *id)),
                string: cursor.string,
            }),
            ..Place::default()
        })
    })
}

/// The bars a replay changed, on the staves it is about (all of them for a change of the
/// song's bars), or the bar after those that went away.
fn bars(score: &Score, touched: &Touched, cursor: &CursorRef) -> Option<Place> {
    let first_staff = score.tracks.first()?.staves.first()?.id;
    let old = staff_of(score, cursor.staff).map_or(first_staff, |(_, s)| s.id);
    let at = |staff: Id, bar: Id| CursorRef {
        staff,
        bar,
        voice: 0,
        beat: first_beat(score, staff, bar),
        string: cursor.string,
    };
    let lanes = lane_bars(touched);
    let mut found: Vec<(usize, Option<Id>, Id)> = touched
        .bars
        .iter()
        .copied()
        .chain(lanes)
        .filter_map(|(staff, bar)| Some((master_of(score, bar)?, staff, bar)))
        .collect();
    found.sort_by_key(|f| f.0);
    if let (Some(first), Some(last)) = (found.first(), found.last()) {
        let mut staves: Vec<Id> = found.iter().filter_map(|f| f.1).collect();
        staves.retain(|&id| staff_of(score, id).is_some());
        let staff = staves.first().copied().unwrap_or(old);
        if staves.is_empty() {
            staves = score
                .tracks
                .iter()
                .flat_map(|t| &t.staves)
                .map(|s| s.id)
                .collect();
        }
        staves.dedup();
        // Where the staff has bars of its own, the cursor is in one of them, and stays in the one
        // it is in.
        let local = cursor.staff == staff
            && score.master_bar_index(cursor.bar).is_none()
            && super::cursor::locate(score, staff, cursor.bar).is_some()
            && master_of(score, cursor.bar).is_some_and(|m| (first.0..=last.0).contains(&m));
        let there = if local {
            CursorRef {
                beat: cursor.beat.filter(|&beat| has_beat(score, cursor, beat)),
                ..*cursor
            }
        } else {
            at(staff, own_bar(score, staff, first.2))
        };
        // A selection of whole bars is one of the song's bars: a staff's own have the cursor alone.
        let shared = score.master_bar_index(there.bar).is_some();
        return Some(Place {
            cursor: Some(there),
            selection: shared.then_some(Selection {
                start_bar: first.2,
                start_beat: None,
                end_bar: last.2,
                end_beat: None,
                staves,
                voices: 15,
                pieces: None,
                notes: None,
                whole_bars: true,
                whole_tracks: false,
            }),
            ..Place::default()
        });
    }
    let gone = !touched.bars.is_empty() || !touched.next_bars.is_empty();
    let next = touched
        .next_bars
        .iter()
        .find(|b| master_of(score, **b).is_some());
    let bar = next
        .copied()
        .or_else(|| score.master_bars.last().map(|b| b.id))?;
    gone.then(|| Place {
        cursor: Some(at(old, bar)),
        ..Place::default()
    })
}

/// The bar of the staff at the master bar `bar`: its own, where it has a meter of its own there.
fn own_bar(score: &Score, staff: Id, bar: Id) -> Id {
    let own = || {
        let (_, staff) = staff_of(score, staff)?;
        let at = score.master_bar_index(bar)?;
        let covers = |r: &&model::MeterRegion| {
            let ends = (
                score.master_bar_index(r.first_bar),
                score.master_bar_index(r.last_bar),
            );
            matches!(ends, (Some(a), Some(b)) if (a..=b).contains(&at))
        };
        Some(staff.regions.iter().find(covers)?.bars.first()?.id)
    };
    own().unwrap_or(bar)
}

/// Whether the cursor's voice still has the beat it is on.
fn has_beat(score: &Score, cursor: &CursorRef, beat: Id) -> bool {
    super::cursor::locate(score, cursor.staff, cursor.bar)
        .is_some_and(|found| found.beats(cursor.voice).iter().any(|b| b.id == beat))
}

fn first_beat(score: &Score, staff: Id, bar: Id) -> Option<Id> {
    let found = super::cursor::locate(score, staff, bar)?;
    found.beats(0).first().map(|b| b.id)
}

/// The bars of the automation points that differ between a lane as it was and as it is.
fn lane_bars(touched: &Touched) -> Vec<(Option<Id>, Id)> {
    let mut points = Vec::new();
    for (n, lane) in touched.lanes.iter().enumerate() {
        for point in &lane.points {
            let same = touched.lanes.iter().enumerate().any(|(k, other)| {
                k != n && other.id == lane.id && other.points.iter().any(|p| p == point)
            });
            if !same {
                points.push((None, point.bar));
            }
        }
    }
    points
}

/// The staff or track a replay changed: the cursor goes there, in the bar it is in.
fn staff(score: &Score, touched: &Touched, cursor: &CursorRef) -> Option<Place> {
    let staves = touched.staves.iter().filter_map(|&id| staff_of(score, id));
    let tracks = touched.tracks.iter().filter_map(|id| {
        let track = score.tracks.iter().find(|t| t.id == *id)?;
        Some((track, track.staves.first()?))
    });
    let (track, staff) = staves.chain(tracks).next()?;
    // It is on that track already: it stays.
    if track.staves.iter().any(|s| s.id == cursor.staff) {
        return Some(Place {
            cursor: Some(*cursor),
            ..Place::default()
        });
    }
    let master = master_of(score, cursor.bar).unwrap_or(0);
    let bar = score.master_bars.get(master)?.id;
    Some(Place {
        cursor: Some(CursorRef {
            staff: staff.id,
            bar,
            voice: 0,
            beat: first_beat(score, staff.id, bar),
            string: cursor.string,
        }),
        ..Place::default()
    })
}
