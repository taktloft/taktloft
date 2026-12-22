// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a score lives in the CRDT store, and how to write it there and read it back.
//!
//! ```text
//! "meta"                       map    title, artist, … (text)
//! "master_bars"                list   one value per master bar, with its section mark
//! "tempo"                      map    tempo change ID → value (anchored to a master bar ID)
//! "automation"                 map    lane ID → value (target, points anchored to master bar IDs)
//! "tracks"                     list   track IDs, in display order
//! "format"                     map    level:<n> → true; the format level (see `crate::FORMAT_LEVEL`)
//! "style"                      map    the stylesheet, one entry per setting (see `style.rs`)
//! "track:<id>"                 map    name, short_name, color, instrument, staves (IDs),
//!                                     notation (absent: standard notation and tab),
//!                                     humanize (i64 percent, absent: 50)
//!                                     adrian (bool, absent: false)
//! "staff:<id>"                 map    tuning, capo,
//!                                     clef             the clef of bars without a b:<bar> entry
//!                                     b:<bar>          what the staff stores per bar (clef)
//!                                     v:<bar>:<voice>  marker: this voice has a list
//!                                     r:<region>       a meter region with its local bars
//!                                     c:<chord>        a chord of the staff (name, diagram)
//! "v:<staff>:<bar>:<voice>"    list   the beats of one voice of one bar, one value each
//! ```
//!
//! All of these are *root* containers, which Loro addresses by name. That matters for the
//! voice lists: when two people fill the same empty bar at the same time, both write into
//! the list of that name and both sets of beats survive. A list created as a child of a map
//! entry would exist twice, and one of them would win.
//!
//! `<bar>` is the ID of a master bar, or of a local bar inside a meter region. Bars are
//! therefore never moved or copied when master bars are inserted, deleted or reordered: the
//! list of master bars changes, and each staff finds its content by ID (plan §9, rule 3).
//! Content whose bar no longer exists stays in the store, invisible, and comes back if the
//! bar does (undo).
//!
//! Names must not contain `/` or NUL (Loro's rule); IDs are written as `origin.counter` in
//! hexadecimal and parts are joined with `:`.

use std::collections::{HashMap, HashSet};

use loro::{LoroDoc, LoroMap, LoroMovableList, LoroValue, ValueOrContainer};
use model::{
    AutomationLane, AutomationPoint, Bar, Beat, Clef, Id, Instrument, InstrumentKind, MasterBar,
    Meta, MeterRegion, Score, Section, Staff, TempoChange, Track, Voice,
};

use crate::Error;
use crate::codec::{self, SectionMark};

pub(crate) const META: &str = "meta";
pub(crate) const MASTER_BARS: &str = "master_bars";
pub(crate) const TEMPO: &str = "tempo";
pub(crate) const AUTOMATION: &str = "automation";
pub(crate) const TRACKS: &str = "tracks";
pub(crate) const FORMAT: &str = "format";

/// A bar has at most this many voices (Guitar Pro's limit, and ours).
pub(crate) const VOICES_PER_BAR: u8 = 4;

pub(crate) fn track_name(track: Id) -> String {
    format!("track:{track}")
}

pub(crate) fn staff_name(staff: Id) -> String {
    format!("staff:{staff}")
}

pub(crate) fn voice_name(staff: Id, bar: Id, voice: u8) -> String {
    format!("v:{staff}:{bar}:{voice}")
}

pub(crate) fn bar_key(bar: Id) -> String {
    format!("b:{bar}")
}

pub(crate) fn voice_key(bar: Id, voice: u8) -> String {
    format!("v:{bar}:{voice}")
}

pub(crate) fn region_key(region: Id) -> String {
    format!("r:{region}")
}

pub(crate) fn chord_key(chord: Id) -> String {
    format!("c:{chord}")
}

pub(crate) fn level_key(level: u32) -> String {
    format!("level:{level}")
}

/// The staff key of the default clef.
pub(crate) const CLEF_KEY: &str = "clef";
/// A track's drum grid lanes (absent: not set). Older readers skip the key.
pub(crate) const DRUM_LANES_KEY: &str = "drum_lanes";
/// The drum grid's collapsed groups (issue #338), next to the lanes: a key of its own, so a
/// reader from before it opens the song with its groups expanded.
pub(crate) const DRUM_COLLAPSED_KEY: &str = "drum_collapsed";
/// Which notation a track shows (issue #141), as bits: 1 standard notation, 2 tab. Absent:
/// both (the default, and what a reader from before it shows).
pub(crate) const NOTATION_KEY: &str = "notation";

/// How much a track's player humanizes (#606): a whole percent, 0 to 100 (in Adrian mode to
/// 300); absent means 50. Older versions don't read it and leave it alone.
pub(crate) const HUMANIZE_KEY: &str = "humanize";
/// Whether the track is in Adrian mode (#713); absent: not. Without it a reader takes at most
/// 100 %.
pub(crate) const ADRIAN_KEY: &str = "adrian";

/// A stored humanize amount.
fn decode_humanize(
    value: &ValueOrContainer,
    mode: model::Humanize,
) -> Result<model::Humanize, Error> {
    match value {
        ValueOrContainer::Value(LoroValue::I64(percent)) => {
            Ok(mode.with_percent((*percent).clamp(0, i64::from(u16::MAX)) as u16))
        }
        _ => Err(damaged("humanize amount")),
    }
}

pub(crate) fn encode_notation(notation: model::Notation) -> i64 {
    i64::from(notation.standard) | (i64::from(notation.tab) << 1)
}

fn decode_notation(value: &ValueOrContainer) -> Result<model::Notation, Error> {
    match value {
        ValueOrContainer::Value(LoroValue::I64(bits)) => Ok(model::Notation {
            standard: bits & 1 != 0,
            tab: bits & 2 != 0,
        }),
        _ => Err(damaged("track notation")),
    }
}

/// The format level the store says its writers have reached: the largest `level:<n>` key.
/// 0 for a store without any (made before levels existed).
pub(crate) fn read_format_level(doc: &LoroDoc) -> u32 {
    let map = doc.get_map(FORMAT);
    let mut level = 0;
    map.for_each(|key, _| {
        if let Some(n) = key
            .strip_prefix("level:")
            .and_then(|n| n.parse::<u32>().ok())
        {
            level = level.max(n);
        }
    });
    level
}

pub(crate) fn has_format_level(doc: &LoroDoc, level: u32) -> bool {
    doc.get_map(FORMAT).get(&level_key(level)).is_some()
}

pub(crate) fn write_format_level(doc: &LoroDoc, level: u32) -> Result<(), Error> {
    doc.get_map(FORMAT).insert(&level_key(level), true)?;
    Ok(())
}

/// What a container holds, read from its name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Container {
    Meta,
    MasterBars,
    Tempo,
    Automation,
    Tracks,
    Format,
    /// The mixer, chains or sounds map (see `mixer.rs`).
    Mixer,
    /// The stylesheet (see `style.rs`).
    Style,
    Track(Id),
    Staff(Id),
    Voice {
        staff: Id,
        bar: Id,
        voice: u8,
    },
}

pub(crate) fn parse_container_name(name: &str) -> Option<Container> {
    match name {
        META => return Some(Container::Meta),
        MASTER_BARS => return Some(Container::MasterBars),
        TEMPO => return Some(Container::Tempo),
        AUTOMATION => return Some(Container::Automation),
        TRACKS => return Some(Container::Tracks),
        FORMAT => return Some(Container::Format),
        crate::mixer::MIXER | crate::mixer::CHAINS | crate::mixer::SOUNDS => {
            return Some(Container::Mixer);
        }
        crate::style::STYLE => return Some(Container::Style),
        _ => {}
    }
    let (kind, rest) = name.split_once(':')?;
    match kind {
        "track" => Some(Container::Track(Id::parse(rest)?)),
        "staff" => Some(Container::Staff(Id::parse(rest)?)),
        "v" => {
            let mut parts = rest.split(':');
            let staff = Id::parse(parts.next()?)?;
            let bar = Id::parse(parts.next()?)?;
            let voice = parts.next()?.parse().ok()?;
            parts
                .next()
                .is_none()
                .then_some(Container::Voice { staff, bar, voice })
        }
        _ => None,
    }
}

/// What an entry of a staff map holds, read from its key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StaffKey {
    Tuning,
    Capo,
    /// The clef of bars that have no entry of their own.
    DefaultClef,
    Bar(Id),
    Voice {
        bar: Id,
        voice: u8,
    },
    Region(Id),
    Chord(Id),
}

/// `None` for keys this version doesn't know; they are left alone.
pub(crate) fn parse_staff_key(key: &str) -> Option<StaffKey> {
    match key {
        "tuning" => return Some(StaffKey::Tuning),
        "capo" => return Some(StaffKey::Capo),
        CLEF_KEY => return Some(StaffKey::DefaultClef),
        _ => {}
    }
    let (kind, rest) = key.split_once(':')?;
    match kind {
        "b" => Some(StaffKey::Bar(Id::parse(rest)?)),
        "r" => Some(StaffKey::Region(Id::parse(rest)?)),
        "c" => Some(StaffKey::Chord(Id::parse(rest)?)),
        "v" => {
            let (bar, voice) = rest.split_once(':')?;
            Some(StaffKey::Voice {
                bar: Id::parse(bar)?,
                voice: voice.parse().ok()?,
            })
        }
        _ => None,
    }
}

// ---- Reading values -------------------------------------------------------------------------

fn damaged(what: &'static str) -> Error {
    Error::Damaged(what)
}

/// The bytes of a binary value; `what` names it in the error message.
fn binary<'a>(value: &'a ValueOrContainer, what: &'static str) -> Result<&'a [u8], Error> {
    match value {
        ValueOrContainer::Value(LoroValue::Binary(bytes)) => Ok(bytes.as_slice()),
        _ => Err(damaged(what)),
    }
}

pub(crate) fn text_value(value: &ValueOrContainer, what: &'static str) -> Result<String, Error> {
    text(value, what)
}

fn text(value: &ValueOrContainer, what: &'static str) -> Result<String, Error> {
    match value {
        ValueOrContainer::Value(LoroValue::String(text)) => Ok(text.to_string()),
        _ => Err(damaged(what)),
    }
}

// ---- Meta -----------------------------------------------------------------------------------

/// The text fields of [`Meta`] with their keys in the store.
fn meta_fields(meta: &mut Meta) -> [(&'static str, &mut String); 10] {
    [
        ("title", &mut meta.title),
        ("subtitle", &mut meta.subtitle),
        ("artist", &mut meta.artist),
        ("album", &mut meta.album),
        ("words", &mut meta.words),
        ("music", &mut meta.music),
        ("copyright", &mut meta.copyright),
        ("tabber", &mut meta.tabber),
        ("instructions", &mut meta.instructions),
        ("notices", &mut meta.notices),
    ]
}

pub(crate) fn read_meta(doc: &LoroDoc) -> Result<Meta, Error> {
    let map = doc.get_map(META);
    let mut meta = Meta::default();
    for (key, field) in meta_fields(&mut meta) {
        if let Some(value) = map.get(key) {
            *field = text(&value, "song information")?;
        }
    }
    Ok(meta)
}

// ---- Master bars, sections, tempo -----------------------------------------------------------

/// The master bars in order, and the sections that start at them.
pub(crate) fn read_master_bars(doc: &LoroDoc) -> Result<(Vec<MasterBar>, Vec<Section>), Error> {
    let list = doc.get_movable_list(MASTER_BARS);
    let mut bars = Vec::with_capacity(list.len());
    let mut sections = Vec::new();
    let mut seen = HashSet::with_capacity(list.len());
    let mut result = Ok(());
    list.for_each(|value| {
        if result.is_err() {
            return;
        }
        let decoded =
            binary(&value, "master bar").and_then(|bytes| Ok(codec::decode_master_bar(bytes)?));
        match decoded {
            Ok((bar, section)) => {
                // The same master bar twice can only come from two people undoing the same
                // deletion at the same time. Bars are found by ID, so only one can be shown:
                // the first, on every replica.
                if !seen.insert(bar.id) {
                    return;
                }
                if let Some(section) = section {
                    sections.push(Section {
                        id: section.id,
                        first_bar: bars.len(),
                        letter: section.letter,
                        name: section.name,
                        groove: section.groove,
                    });
                }
                bars.push(bar);
            }
            Err(error) => result = Err(error),
        }
    });
    result?;
    Ok((bars, sections))
}

/// Master bar ID → position in the list.
pub(crate) fn index_master_bars(bars: &[MasterBar]) -> HashMap<Id, usize> {
    bars.iter()
        .enumerate()
        .map(|(index, bar)| (bar.id, index))
        .collect()
}

/// Position of a master bar in the stored list (which can differ from the read model's index
/// if the list holds a duplicate, see [`read_master_bars`]).
pub(crate) fn find_master_bar(list: &LoroMovableList, bar: Id) -> Result<Option<usize>, Error> {
    for index in 0..list.len() {
        let Some(value) = list.get(index) else {
            break;
        };
        if codec::master_bar_id(binary(&value, "master bar")?)? == bar {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

/// The master bar stored at a position, as its bytes (with its section mark).
pub(crate) fn stored_master_bar(list: &LoroMovableList, index: usize) -> Result<Vec<u8>, Error> {
    match list.get(index) {
        Some(value) => Ok(binary(&value, "master bar")?.to_vec()),
        None => Err(damaged("master bar")),
    }
}

/// The ID of the master bar stored at a position; `None` behind the last one.
pub(crate) fn master_bar_id_at(list: &LoroMovableList, index: usize) -> Result<Option<Id>, Error> {
    match list.get(index) {
        Some(value) => Ok(Some(codec::master_bar_id(binary(&value, "master bar")?)?)),
        None => Ok(None),
    }
}

/// The key of a text field of the song information in the `meta` map.
pub(crate) fn meta_key(field: model::MetaField) -> &'static str {
    use model::MetaField as F;
    match field {
        F::Title => "title",
        F::Subtitle => "subtitle",
        F::Artist => "artist",
        F::Album => "album",
        F::Words => "words",
        F::Music => "music",
        F::Copyright => "copyright",
        F::Tabber => "tabber",
        F::Instructions => "instructions",
        F::Notices => "notices",
    }
}

/// Position of a track in the stored list of tracks (the first, if the list holds a track
/// twice, like [`read_track_ids`] shows it).
pub(crate) fn find_track(list: &LoroMovableList, track: Id) -> Result<Option<usize>, Error> {
    for index in 0..list.len() {
        let Some(value) = list.get(index) else {
            break;
        };
        if codec::decode_id(binary(&value, "track list")?)? == track {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

/// The ID of the track stored at a position; `None` behind the last one.
pub(crate) fn track_id_at(list: &LoroMovableList, index: usize) -> Result<Option<Id>, Error> {
    match list.get(index) {
        Some(value) => Ok(Some(codec::decode_id(binary(&value, "track list")?)?)),
        None => Ok(None),
    }
}

/// The stored value of a tempo change, if it exists.
pub(crate) fn stored_tempo(doc: &LoroDoc, change: Id) -> Result<Option<Vec<u8>>, Error> {
    match doc.get_map(TEMPO).get(&change.to_string()) {
        Some(value) => Ok(Some(binary(&value, "tempo change")?.to_vec())),
        None => Ok(None),
    }
}

/// The tempo changes whose master bar exists, ordered by position.
pub(crate) fn read_tempo(
    doc: &LoroDoc,
    bar_index: &HashMap<Id, usize>,
) -> Result<Vec<TempoChange>, Error> {
    let map = doc.get_map(TEMPO);
    let mut changes = Vec::with_capacity(map.len());
    let mut result = Ok(());
    map.for_each(|_, value| {
        if result.is_err() {
            return;
        }
        let decoded =
            binary(&value, "tempo change").and_then(|bytes| Ok(codec::decode_tempo(bytes)?));
        match decoded {
            Ok(stored) => {
                if let Some(&bar) = bar_index.get(&stored.bar) {
                    changes.push(TempoChange {
                        bar,
                        ..stored.change
                    });
                }
            }
            Err(error) => result = Err(error),
        }
    });
    result?;
    changes.sort_by_key(|change| (change.bar, change.offset, change.id));
    Ok(changes)
}

/// The stored value of an automation lane, if it exists.
pub(crate) fn stored_automation(doc: &LoroDoc, lane: Id) -> Result<Option<Vec<u8>>, Error> {
    match doc.get_map(AUTOMATION).get(&lane.to_string()) {
        Some(value) => Ok(Some(binary(&value, "automation lane")?.to_vec())),
        None => Ok(None),
    }
}

/// The lanes of tracks that exist (`tracks`; the master's lane always), with the points whose
/// master bar exists, ordered by position. Lanes are ordered by ID. If two lanes have the same
/// target (two people added one at the same time), the one with the smaller ID is shown, on
/// every replica, like any object that exists twice (ADR 0003, decision 12).
pub(crate) fn read_automation(
    doc: &LoroDoc,
    bar_index: &HashMap<Id, usize>,
    tracks: &[Id],
) -> Result<Vec<AutomationLane>, Error> {
    let map = doc.get_map(AUTOMATION);
    let mut lanes: Vec<AutomationLane> = Vec::with_capacity(map.len());
    let mut result = Ok(());
    map.for_each(|_, value| {
        if result.is_err() {
            return;
        }
        let decoded = binary(&value, "automation lane")
            .and_then(|bytes| Ok(codec::decode_automation(bytes)?));
        match decoded {
            Ok(stored) => {
                if stored.target.track().is_some_and(|t| !tracks.contains(&t)) {
                    return;
                }
                let mut lane = AutomationLane {
                    id: stored.id,
                    target: stored.target,
                    points: stored
                        .points
                        .iter()
                        .filter_map(|point| {
                            Some(AutomationPoint {
                                id: point.id,
                                bar: *bar_index.get(&point.bar)?,
                                offset: point.offset,
                                value: point.value,
                                shape: point.shape,
                            })
                        })
                        .collect(),
                };
                lane.sort();
                lanes.push(lane);
            }
            Err(error) => result = Err(error),
        }
    });
    result?;
    lanes.sort_by_key(|lane| lane.id);
    let mut seen = HashSet::new();
    lanes.retain(|lane| seen.insert(lane.target));
    Ok(lanes)
}

// ---- Tracks and staves ----------------------------------------------------------------------

pub(crate) fn read_track_ids(doc: &LoroDoc) -> Result<Vec<Id>, Error> {
    let list = doc.get_movable_list(TRACKS);
    let mut ids = Vec::with_capacity(list.len());
    let mut result = Ok(());
    list.for_each(|value| {
        if result.is_err() {
            return;
        }
        match binary(&value, "track list").and_then(|bytes| Ok(codec::decode_id(bytes)?)) {
            Ok(id) => {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            Err(error) => result = Err(error),
        }
    });
    result?;
    Ok(ids)
}

/// A track's own properties and the IDs of its staves. Fields that are missing in the store
/// get neutral defaults, so a half-written track still opens.
pub(crate) fn read_track_properties(doc: &LoroDoc, id: Id) -> Result<(Track, Vec<Id>), Error> {
    let map = doc.get_map(track_name(id));
    let mut track = Track {
        drum_lanes: None,
        notation: Default::default(),
        humanize: Default::default(),
        id,
        name: String::new(),
        short_name: String::new(),
        color: [128, 128, 128],
        instrument: Instrument {
            kind: InstrumentKind::Pitched,
            gp_type: String::new(),
            midi_program: 0,
            midi_bank: 0,
            drum_pieces: Vec::new(),
            pickup: None,
            gp_sound: model::GpSound::default(),
        },
        staves: Vec::new(),
    };
    if let Some(value) = map.get("name") {
        track.name = text(&value, "track name")?;
    }
    if let Some(value) = map.get("short_name") {
        track.short_name = text(&value, "track name")?;
    }
    if let Some(value) = map.get("color") {
        track.color = codec::decode_color(binary(&value, "track colour")?)?;
    }
    if let Some(value) = map.get("instrument") {
        track.instrument = codec::decode_instrument(binary(&value, "instrument")?)?;
    }
    if let Some(value) = map.get(DRUM_LANES_KEY) {
        let mut lanes =
            model::DrumLanes::of(codec::decode_drum_lanes(binary(&value, "drum lanes")?)?);
        if let Some(value) = map.get(DRUM_COLLAPSED_KEY) {
            lanes.collapsed = codec::decode_drum_groups(binary(&value, "drum groups")?)?;
        }
        track.drum_lanes = Some(lanes);
    }
    if let Some(value) = map.get(NOTATION_KEY) {
        track.notation = decode_notation(&value)?;
    }
    if let Some(value) = map.get(ADRIAN_KEY) {
        let ValueOrContainer::Value(LoroValue::Bool(adrian)) = value else {
            return Err(damaged("humanize mode"));
        };
        track.humanize = track.humanize.with_adrian(adrian);
    }
    if let Some(value) = map.get(HUMANIZE_KEY) {
        track.humanize = decode_humanize(&value, track.humanize)?;
    }
    let staves = match map.get("staves") {
        Some(value) => codec::decode_ids(binary(&value, "staff list")?)?,
        None => Vec::new(),
    };
    Ok((track, staves))
}

pub(crate) fn read_track(
    doc: &LoroDoc,
    id: Id,
    master_bars: &[MasterBar],
    bar_index: &HashMap<Id, usize>,
) -> Result<Track, Error> {
    let (mut track, staves) = read_track_properties(doc, id)?;
    for staff in staves {
        track
            .staves
            .push(read_staff(doc, staff, master_bars, bar_index)?);
    }
    Ok(track)
}

/// A staff with all its bars, in one pass over its map.
pub(crate) fn read_staff(
    doc: &LoroDoc,
    id: Id,
    master_bars: &[MasterBar],
    bar_index: &HashMap<Id, usize>,
) -> Result<Staff, Error> {
    let map = doc.get_map(staff_name(id));
    let empty_bar = Bar {
        clef: read_default_clef(&map)?,
        voices: Vec::new(),
    };
    let mut staff = Staff {
        id,
        tuning: Vec::new(),
        capo_fret: 0,
        bars: vec![empty_bar; master_bars.len()],
        regions: Vec::new(),
        chords: Vec::new(),
    };
    let mut voices: Vec<(Id, u8)> = Vec::new();
    let mut result = Ok(());
    map.for_each(|key, value| {
        if result.is_err() {
            return;
        }
        let Some(key) = parse_staff_key(key) else {
            return;
        };
        result = read_staff_entry(key, &value, &mut staff, bar_index, &mut voices);
    });
    result?;
    staff.regions.sort_by_key(|region| region.id);
    staff.chords.sort_by_key(|chord| chord.id);

    for (bar_id, slot) in voices {
        let beats = read_voice(doc, id, bar_id, slot)?;
        let bar = match bar_index.get(&bar_id) {
            Some(&index) => Some(&mut staff.bars[index]),
            None => local_bar_mut(&mut staff, bar_id),
        };
        if let Some(bar) = bar {
            set_voice(bar, slot, beats);
        }
    }
    Ok(staff)
}

/// Takes over one entry of a staff map. Voices are only noted in `voices`: their beats are
/// in lists of their own.
fn read_staff_entry(
    key: StaffKey,
    value: &ValueOrContainer,
    staff: &mut Staff,
    bar_index: &HashMap<Id, usize>,
    voices: &mut Vec<(Id, u8)>,
) -> Result<(), Error> {
    match key {
        // Read before the bars, see `read_staff`.
        StaffKey::DefaultClef => {}
        StaffKey::Tuning => staff.tuning = codec::decode_tuning(binary(value, "tuning")?)?,
        StaffKey::Capo => staff.capo_fret = capo(value)?,
        StaffKey::Bar(bar) => {
            // Clefs of bars that no longer exist are skipped; local bars keep theirs in
            // the region.
            if let Some(&index) = bar_index.get(&bar) {
                staff.bars[index].clef = codec::decode_bar_properties(binary(value, "bar")?)?;
            }
        }
        StaffKey::Voice { bar, voice } => voices.push((bar, voice)),
        StaffKey::Region(_) => {
            staff
                .regions
                .push(codec::decode_region(binary(value, "meter region")?)?);
        }
        StaffKey::Chord(_) => staff
            .chords
            .push(codec::decode_chord(binary(value, "chord")?)?),
    }
    Ok(())
}

fn capo(value: &ValueOrContainer) -> Result<u8, Error> {
    match value {
        ValueOrContainer::Value(LoroValue::I64(fret)) => {
            u8::try_from(*fret).map_err(|_| damaged("capo"))
        }
        _ => Err(damaged("capo")),
    }
}

/// Tuning and capo of a staff, as (tuning, capo fret).
pub(crate) fn read_staff_properties(doc: &LoroDoc, id: Id) -> Result<(Vec<u8>, u8), Error> {
    let map = doc.get_map(staff_name(id));
    let tuning = match map.get("tuning") {
        Some(value) => codec::decode_tuning(binary(&value, "tuning")?)?,
        None => Vec::new(),
    };
    let capo_fret = match map.get("capo") {
        Some(value) => capo(&value)?,
        None => 0,
    };
    Ok((tuning, capo_fret))
}

/// The staff's default clef, for bars that store none; treble if the staff names none.
pub(crate) fn read_default_clef(map: &LoroMap) -> Result<Clef, Error> {
    match map.get(CLEF_KEY) {
        Some(value) => Ok(codec::decode_bar_properties(binary(&value, "clef")?)?),
        None => Ok(Clef::default()),
    }
}

/// The clef a staff stores for a bar; the staff's default clef if it stores none.
pub(crate) fn read_clef(doc: &LoroDoc, staff: Id, bar: Id) -> Result<Clef, Error> {
    let map = doc.get_map(staff_name(staff));
    match map.get(&bar_key(bar)) {
        Some(value) => Ok(codec::decode_bar_properties(binary(&value, "bar")?)?),
        None => read_default_clef(&map),
    }
}

/// One bar of a staff: its clef and every voice that has beats.
pub(crate) fn read_bar(doc: &LoroDoc, staff: Id, bar: Id) -> Result<Bar, Error> {
    Ok(Bar {
        clef: read_clef(doc, staff, bar)?,
        voices: read_voices(doc, staff, bar)?,
    })
}

fn read_voices(doc: &LoroDoc, staff: Id, bar: Id) -> Result<Vec<Voice>, Error> {
    let map = doc.get_map(staff_name(staff));
    let mut voices = Vec::new();
    for slot in 0..VOICES_PER_BAR {
        if map.get(&voice_key(bar, slot)).is_none() {
            continue;
        }
        let beats = read_voice(doc, staff, bar, slot)?;
        if !beats.is_empty() {
            voices.push(Voice { slot, beats });
        }
    }
    Ok(voices)
}

/// The chords of a staff, ordered by ID.
pub(crate) fn read_chords(doc: &LoroDoc, staff: Id) -> Result<Vec<model::Chord>, Error> {
    let map = doc.get_map(staff_name(staff));
    let mut chords = Vec::new();
    let mut result = Ok(());
    map.for_each(|key, value| {
        if result.is_err() || !matches!(parse_staff_key(key), Some(StaffKey::Chord(_))) {
            return;
        }
        match binary(&value, "chord").and_then(|bytes| Ok(codec::decode_chord(bytes)?)) {
            Ok(chord) => chords.push(chord),
            Err(error) => result = Err(error),
        }
    });
    result?;
    chords.sort_by_key(|chord| chord.id);
    Ok(chords)
}

/// The meter regions of a staff with the content of their local bars, ordered by ID.
pub(crate) fn read_regions(doc: &LoroDoc, staff: Id) -> Result<Vec<MeterRegion>, Error> {
    let map = doc.get_map(staff_name(staff));
    let mut regions = Vec::new();
    let mut result = Ok(());
    map.for_each(|key, value| {
        if result.is_err() || !matches!(parse_staff_key(key), Some(StaffKey::Region(_))) {
            return;
        }
        match binary(&value, "meter region").and_then(|bytes| Ok(codec::decode_region(bytes)?)) {
            Ok(region) => regions.push(region),
            Err(error) => result = Err(error),
        }
    });
    result?;
    regions.sort_by_key(|region| region.id);
    for region in &mut regions {
        for local in &mut region.bars {
            local.bar.voices = read_voices(doc, staff, local.id)?;
        }
    }
    Ok(regions)
}

/// The beats of one voice of one bar.
pub(crate) fn read_voice(doc: &LoroDoc, staff: Id, bar: Id, voice: u8) -> Result<Vec<Beat>, Error> {
    let list = doc.get_movable_list(voice_name(staff, bar, voice));
    let mut beats = Vec::with_capacity(list.len());
    let mut result = Ok(());
    list.for_each(|value| {
        if result.is_err() {
            return;
        }
        match binary(&value, "beat").and_then(|bytes| Ok(codec::decode_beat(bytes)?)) {
            // The same beat twice: two people undid the same deletion at the same time, and
            // each undo put the beat back. Only the first is shown, on every replica, and
            // operations find the first as well ([`find_beat`]). The convergence test
            // produces this case regularly.
            Ok(beat) => {
                if !beats.iter().any(|known: &Beat| known.id == beat.id) {
                    beats.push(beat);
                }
            }
            Err(error) => result = Err(error),
        }
    });
    result?;
    Ok(beats)
}

/// Position and content of a beat in a voice list: of the first one with this ID, which is
/// the one [`read_voice`] shows.
pub(crate) fn find_beat(list: &LoroMovableList, beat: Id) -> Result<Option<(usize, Beat)>, Error> {
    for index in 0..list.len() {
        let Some(value) = list.get(index) else {
            break;
        };
        let bytes = binary(&value, "beat")?;
        if codec::beat_id(bytes)? == beat {
            return Ok(Some((index, codec::decode_beat(bytes)?)));
        }
    }
    Ok(None)
}

/// The ID of the beat stored at a position of a voice list; `None` behind the last one.
pub(crate) fn beat_id_at(list: &LoroMovableList, index: usize) -> Result<Option<Id>, Error> {
    match list.get(index) {
        Some(value) => Ok(Some(codec::beat_id(binary(&value, "beat")?)?)),
        None => Ok(None),
    }
}

/// The local bar with this ID in one of the staff's regions.
pub(crate) fn local_bar_mut(staff: &mut Staff, bar: Id) -> Option<&mut Bar> {
    staff
        .regions
        .iter_mut()
        .flat_map(|region| region.bars.iter_mut())
        .find(|local| local.id == bar)
        .map(|local| &mut local.bar)
}

/// Replaces the beats of one voice of a bar. A voice without beats is not kept: the read
/// model only lists voices that have content, ordered by slot.
pub(crate) fn set_voice(bar: &mut Bar, slot: u8, beats: Vec<Beat>) {
    bar.voices.retain(|voice| voice.slot != slot);
    if beats.is_empty() {
        return;
    }
    let position = bar
        .voices
        .iter()
        .position(|voice| voice.slot > slot)
        .unwrap_or(bar.voices.len());
    bar.voices.insert(position, Voice { slot, beats });
}

// ---- Whole scores ---------------------------------------------------------------------------

pub(crate) fn read_score(doc: &LoroDoc) -> Result<Score, Error> {
    let meta = read_meta(doc)?;
    let (master_bars, sections) = read_master_bars(doc)?;
    let bar_index = index_master_bars(&master_bars);
    let tempo_changes = read_tempo(doc, &bar_index)?;
    let track_ids = read_track_ids(doc)?;
    let automation = read_automation(doc, &bar_index, &track_ids)?;
    let mut tracks = Vec::new();
    for id in track_ids {
        tracks.push(read_track(doc, id, &master_bars, &bar_index)?);
    }
    Ok(Score {
        automation,
        mixer: crate::mixer::read_mixer(doc),
        stylesheet: crate::style::read_stylesheet(doc),
        meta,
        master_bars,
        sections,
        tempo_changes,
        tracks,
    })
}

/// Writes a whole score into an empty store. The score must have passed
/// [`crate::check_score`].
pub(crate) fn write_score(doc: &LoroDoc, score: &Score) -> Result<(), Error> {
    let meta_map = doc.get_map(META);
    let mut meta = score.meta.clone();
    for (key, field) in meta_fields(&mut meta) {
        if !field.is_empty() {
            meta_map.insert(key, field.as_str())?;
        }
    }

    let master_bars = doc.get_movable_list(MASTER_BARS);
    let mut sections = score.sections.iter().peekable();
    for (index, bar) in score.master_bars.iter().enumerate() {
        let section = sections.next_if(|section| section.first_bar == index);
        let mark = section.map(|section| SectionMark {
            id: section.id,
            letter: section.letter.clone(),
            name: section.name.clone(),
            groove: section.groove,
        });
        master_bars.push(codec::encode_master_bar(bar, mark.as_ref()))?;
    }

    let tempo = doc.get_map(TEMPO);
    for change in &score.tempo_changes {
        let bar = score.master_bars[change.bar].id;
        tempo.insert(&change.id.to_string(), codec::encode_tempo(change, bar))?;
    }

    let automation = doc.get_map(AUTOMATION);
    for lane in &score.automation {
        let points = lane
            .points
            .iter()
            .map(|point| codec::StoredPoint {
                id: point.id,
                bar: score.master_bars[point.bar].id,
                offset: point.offset,
                value: point.value,
                shape: point.shape,
            })
            .collect();
        let stored = codec::StoredLane {
            id: lane.id,
            target: lane.target,
            points,
        };
        automation.insert(&lane.id.to_string(), codec::encode_automation(&stored))?;
    }

    let tracks = doc.get_movable_list(TRACKS);
    for track in &score.tracks {
        tracks.push(codec::encode_id(track.id))?;
        write_track(doc, track, &score.master_bars)?;
    }
    crate::mixer::write_mixer(doc, &score.mixer)?;
    crate::style::write_stylesheet(doc, &score.stylesheet)?;
    Ok(())
}

fn write_track(doc: &LoroDoc, track: &Track, master_bars: &[MasterBar]) -> Result<(), Error> {
    let map = doc.get_map(track_name(track.id));
    map.insert("name", track.name.as_str())?;
    map.insert("short_name", track.short_name.as_str())?;
    map.insert("color", codec::encode_color(track.color))?;
    map.insert("instrument", codec::encode_instrument(&track.instrument))?;
    if let Some(lanes) = &track.drum_lanes {
        map.insert(DRUM_LANES_KEY, codec::encode_drum_lanes(&lanes.lanes))?;
        if !lanes.collapsed.is_empty() {
            map.insert(
                DRUM_COLLAPSED_KEY,
                codec::encode_drum_groups(&lanes.collapsed),
            )?;
        }
    }
    if track.notation != model::Notation::default() {
        map.insert(NOTATION_KEY, encode_notation(track.notation))?;
    }
    if track.humanize.percent() != model::Humanize::DEFAULT.percent() {
        map.insert(HUMANIZE_KEY, i64::from(track.humanize.percent()))?;
    }
    if track.humanize.is_adrian() {
        map.insert(ADRIAN_KEY, true)?;
    }
    let staff_ids: Vec<Id> = track.staves.iter().map(|staff| staff.id).collect();
    map.insert("staves", codec::encode_ids(&staff_ids))?;
    for staff in &track.staves {
        write_staff(doc, staff, master_bars)?;
    }
    Ok(())
}

fn write_staff(doc: &LoroDoc, staff: &Staff, master_bars: &[MasterBar]) -> Result<(), Error> {
    let map = doc.get_map(staff_name(staff.id));
    map.insert("tuning", codec::encode_tuning(&staff.tuning))?;
    map.insert("capo", i64::from(staff.capo_fret))?;
    for (bar, master) in staff.bars.iter().zip(master_bars) {
        map.insert(&bar_key(master.id), codec::encode_bar_properties(bar.clef))?;
        write_voices(doc, &map, staff.id, master.id, bar)?;
    }
    for chord in &staff.chords {
        map.insert(&chord_key(chord.id), codec::encode_chord(chord))?;
    }
    for region in &staff.regions {
        map.insert(&region_key(region.id), codec::encode_region(region))?;
        for local in &region.bars {
            write_voices(doc, &map, staff.id, local.id, &local.bar)?;
        }
    }
    Ok(())
}

fn write_voices(
    doc: &LoroDoc,
    staff_map: &LoroMap,
    staff: Id,
    bar_id: Id,
    bar: &Bar,
) -> Result<(), Error> {
    for voice in &bar.voices {
        staff_map.insert(&voice_key(bar_id, voice.slot), true)?;
        let list = doc.get_movable_list(voice_name(staff, bar_id, voice.slot));
        for beat in &voice.beats {
            list.push(codec::encode_beat(beat))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(origin: u64, counter: u32) -> Id {
        Id { origin, counter }
    }

    #[test]
    fn container_names_round_trip() {
        let staff = id(0xabc, 1);
        let bar = id(0, 0x2f);
        assert_eq!(voice_name(staff, bar, 3), "v:abc.1:0.2f:3");
        assert_eq!(
            parse_container_name(&voice_name(staff, bar, 3)),
            Some(Container::Voice {
                staff,
                bar,
                voice: 3
            })
        );
        assert_eq!(
            parse_container_name(&staff_name(staff)),
            Some(Container::Staff(staff))
        );
        assert_eq!(
            parse_container_name(&track_name(bar)),
            Some(Container::Track(bar))
        );
        assert_eq!(parse_container_name(META), Some(Container::Meta));
        assert_eq!(
            parse_container_name(MASTER_BARS),
            Some(Container::MasterBars)
        );
        assert_eq!(parse_container_name(TEMPO), Some(Container::Tempo));
        assert_eq!(parse_container_name(TRACKS), Some(Container::Tracks));
        assert_eq!(parse_container_name(FORMAT), Some(Container::Format));
        for unknown in [
            "",
            "comments",
            "v:abc.1:0.2f",
            "v:abc.1:0.2f:3:4",
            "staff:xyz",
        ] {
            assert_eq!(parse_container_name(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn staff_keys_round_trip() {
        let bar = id(7, 0x10);
        assert_eq!(parse_staff_key("tuning"), Some(StaffKey::Tuning));
        assert_eq!(parse_staff_key("capo"), Some(StaffKey::Capo));
        assert_eq!(parse_staff_key("clef"), Some(StaffKey::DefaultClef));
        assert_eq!(parse_staff_key(&bar_key(bar)), Some(StaffKey::Bar(bar)));
        assert_eq!(
            parse_staff_key(&voice_key(bar, 2)),
            Some(StaffKey::Voice { bar, voice: 2 })
        );
        assert_eq!(
            parse_staff_key(&region_key(bar)),
            Some(StaffKey::Region(bar))
        );
        assert_eq!(parse_staff_key("something:new"), None);
        assert_eq!(parse_staff_key("v:7.10"), None);
    }

    #[test]
    fn names_follow_loros_rules() {
        // Loro accepts '/' in the Rust API but fails later, when exporting a compact
        // snapshot (knowledge/loro-crdt.md).
        let names = [
            track_name(id(u64::MAX, u32::MAX)),
            staff_name(id(u64::MAX, u32::MAX)),
            voice_name(id(u64::MAX, u32::MAX), id(0, 0), 3),
        ];
        for name in names {
            assert!(!name.contains('/') && !name.contains('\0'), "{name}");
        }
    }
}
