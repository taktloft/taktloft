// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the GPIF score XML.
//!
//! GPIF keeps every kind of object in its own flat list (`<MasterBars>`, `<Bars>`, `<Voices>`,
//! `<Beats>`, `<Notes>`, `<Rhythms>`) and links them by ID: a master bar lists one bar per
//! staff, a bar lists its voices, a voice its beats, a beat its notes and its rhythm.
//! Identical beats and notes are stored once and listed many times.
//!
//! The import runs in two steps:
//! 1. Read each list into templates keyed by their GPIF ID.
//! 2. Walk the master bars and build the score, creating a new object (with a new
//!    [`model::Id`]) for
//!    every reference. That is where shared beats and notes become separate objects.
//!
//! Format facts and their sources: `knowledge/gp-file-format.md`.

mod beats;
mod build;
mod drums;
pub(crate) mod master_bars;
mod notes;
mod parse;
pub(crate) mod track_sound;
pub(crate) mod tracks;
mod xml;

use std::collections::{BTreeMap, HashMap};

use model::{
    Bar, BeatMarks, ChannelMix, Chord, Clef, Duration, Dynamic, Grace, Id, IdGen, InstrumentKind,
    Meta, NoteEffects, OctaveSign, Score, Section, Simile, Stroke, Track,
};
use roxmltree::{Document, Node, ParsingOptions};

use crate::{Error, FileInfo, Import};
use master_bars::build_tempo_changes;
use track_sound::{ChannelStrip, strip_lanes};
use tracks::order_tracks;
use xml::{child_text, elements, format_error, gpif_id, missing};

type Result<T> = std::result::Result<T, Error>;

/// Upper limit for the elements and texts of a score: a guard against small files that unpack to
/// millions of empty elements, each of which takes memory (#757). The largest score we know, 28
/// tracks with 200,000 notes as Taktloft exports it, has 15 million.
const MAX_NODES: u32 = 24_000_000;

fn parse_xml(xml: &str, nodes_limit: u32) -> Result<Document<'_>> {
    let options = ParsingOptions {
        nodes_limit,
        ..ParsingOptions::default()
    };
    Ok(Document::parse_with_options(xml, options)?)
}

/// Imports a score from GPIF XML (the contents of `Content/score.gpif`).
pub fn import_gpif(xml: &str) -> Result<Import> {
    let doc = parse_xml(xml, MAX_NODES)?;
    let root = doc.root_element();
    if !root.has_tag_name("GPIF") {
        return Err(format_error(format!(
            "the root element is <{}>, expected <GPIF>",
            root.tag_name().name()
        )));
    }

    let mut im = Importer::default();
    let mut info = FileInfo {
        gp_version: child_text(root, "GPVersion")
            .unwrap_or_default()
            .to_string(),
        gpif_revision: child_text(root, "GPRevision")
            .unwrap_or_default()
            .to_string(),
        ..FileInfo::default()
    };

    let mut meta = Meta::default();
    let mut master_track = None;
    let mut track_nodes = Vec::new();
    let mut master_bar_nodes = Vec::new();
    let mut store = Store::default();

    for node in elements(root) {
        match node.tag_name().name() {
            "GPVersion" | "GPRevision" | "Encoding" => {}
            "Score" => meta = read_meta(node),
            "MasterTrack" => master_track = Some(node),
            "Tracks" => track_nodes = elements(node).collect(),
            "MasterBars" => master_bar_nodes = elements(node).collect(),
            "Bars" => {
                for bar in elements(node) {
                    store.bars.insert(gpif_id(bar)?, im.read_bar(bar)?);
                }
                info.stored.bars = store.bars.len();
            }
            "Voices" => {
                for voice in elements(node) {
                    store.voices.insert(gpif_id(voice)?, im.read_voice(voice)?);
                }
                info.stored.voices = store.voices.len();
            }
            "Beats" => {
                // Beats refer to rhythms, which may come later in the file: read them once
                // all lists are known (below).
                store.beat_nodes = elements(node).collect();
            }
            "Notes" => {
                for note in elements(node) {
                    store.notes.insert(gpif_id(note)?, im.read_note(note)?);
                }
                info.stored.notes = store.notes.len();
            }
            "Rhythms" => {
                for rhythm in elements(node) {
                    store
                        .rhythms
                        .insert(gpif_id(rhythm)?, im.read_rhythm(rhythm)?);
                }
                info.stored.rhythms = store.rhythms.len();
            }
            // Guitar Pro's own views; not needed for the music (plan §6, finding 3).
            "ScoreViews" => {}
            // Guitar Pro 7 and 8 write the list even when the song has no audio track.
            "AudioTracks" => {
                if elements(node).next().is_some() {
                    im.skip("GPIF/AudioTracks".to_string());
                }
            }
            other => im.skip(format!("GPIF/{other}")),
        }
    }

    for beat in std::mem::take(&mut store.beat_nodes) {
        let template = im.read_beat(beat, &store.rhythms)?;
        store.beats.insert(gpif_id(beat)?, template);
    }
    info.stored.beats = store.beats.len();
    info.stored.master_bars = master_bar_nodes.len();

    // Tracks, in the order the master track lists them.
    let mut tracks = Vec::with_capacity(track_nodes.len());
    for node in &track_nodes {
        tracks.push((gpif_id(*node)?, im.read_track(*node)?));
    }
    let mut raw_tempo = Vec::new();
    if let Some(master_track) = master_track {
        let (order, tempo) = im.read_master_track(master_track)?;
        raw_tempo = tempo;
        if let Some(order) = order {
            tracks = order_tracks(tracks, &order)?;
        }
    }
    let mut tracks: Vec<Track> = tracks.into_iter().map(|(_, track)| track).collect();

    // Master bars, and the bars of every staff.
    let mut score = Score {
        meta,
        ..Score::default()
    };
    let staff_count: usize = tracks.iter().map(|t| t.staves.len()).sum();
    let chord_maps = std::mem::take(&mut im.chord_maps);
    let no_chords = HashMap::new();
    for (index, node) in master_bar_nodes.iter().enumerate() {
        let (master_bar, section, bar_ids) = im.read_master_bar(*node)?;
        if let Some((letter, name)) = section {
            score.sections.push(Section {
                id: im.ids.next_id(),
                first_bar: index,
                letter,
                name,
                groove: None,
            });
        }
        score.master_bars.push(master_bar);

        // The list holds one bar per staff, tracks in order, staves in order within a track.
        if bar_ids.len() > staff_count {
            im.warn("master bar lists more bars than there are staves (extra bars ignored)");
        }
        let mut slot = 0;
        for track in &mut tracks {
            for staff in &mut track.staves {
                let bar = match bar_ids.get(slot) {
                    Some(&bar_id) if bar_id >= 0 => {
                        let template = store
                            .bars
                            .get(&bar_id)
                            .ok_or_else(|| missing("master bar", index as i64, "bar", bar_id))?;
                        let context = NoteContext {
                            kind: track.instrument.kind,
                            instrument: &track.instrument.gp_type,
                            tuning: &staff.tuning,
                            capo_fret: staff.capo_fret,
                            drum_pieces: track.instrument.drum_pieces.len(),
                            chords: chord_maps.get(&staff.id).unwrap_or(&no_chords),
                            soundbank: &track.instrument.gp_sound.soundbank,
                            first_bar: index == 0,
                        };
                        im.build_bar(template, &context, &store)?
                    }
                    _ => Bar {
                        simile: None,
                        clef_octave: None,
                        clef: Clef::default(),
                        voices: Vec::new(),
                    },
                };
                staff.bars.push(bar);
                slot += 1;
            }
        }
    }
    if !im.beat_lyrics {
        for track in &mut tracks {
            for (line, start, text) in im
                .track_lyrics
                .remove(&track.staves[0].id)
                .unwrap_or_default()
            {
                model::apply_lyrics_text(&mut track.staves[0], line, start, &text);
            }
        }
    }
    score.tracks = tracks;
    // The first bar's length is known only now if it is a pickup bar.
    if let Some(first) = score.master_bars.first_mut() {
        first.pickup = im.pickup;
    }
    let lengths = score.bar_lengths();
    for track in &score.tracks {
        if let Some(strip) = im.strips.remove(&track.id) {
            let lanes = strip_lanes(&mut im.ids, track.id, &strip, &lengths);
            score.automation.extend(lanes);
        }
    }
    score.mixer.channels = std::mem::take(&mut im.channels);
    score.mixer.channels.sort_by_key(|&(track, _)| track);
    score.tempo_changes = build_tempo_changes(&mut im, &raw_tempo, &lengths)?;

    info.not_imported = im.not_imported;
    info.warnings = im.warnings;
    Ok(Import { score, info })
}

// ---------------------------------------------------------------------------------------------
// Templates: the stored objects, before expansion
// ---------------------------------------------------------------------------------------------

#[derive(Default)]
struct Store<'a, 'input> {
    bars: HashMap<i64, BarTemplate>,
    /// Voice ID → beat IDs.
    voices: HashMap<i64, Vec<i64>>,
    beats: HashMap<i64, BeatTemplate>,
    beat_nodes: Vec<Node<'a, 'input>>,
    notes: HashMap<i64, NoteTemplate>,
    rhythms: HashMap<i64, Duration>,
}

/// What the report calls a simile sign that wasn't read.
const SIMILE: &str = "Bar/SimileMark";

struct BarTemplate {
    clef: Clef,
    clef_octave: Option<OctaveSign>,
    simile: Option<Simile>,
    /// Voice IDs by slot; negative means "no voice in this slot".
    voices: Vec<i64>,
}

struct BeatTemplate {
    duration: Duration,
    grace: Option<Grace>,
    dynamic: Dynamic,
    stroke: Option<Stroke>,
    marks: BeatMarks,
    chord: Option<i64>,
    lyrics: Vec<String>,
    text: String,
    notes: Vec<i64>,
    /// Guitar Pro 6: the sound bank the beat switches to (usually the track's own).
    bank: Option<String>,
}

/// A note's stored properties. Which of them define the pitch depends on the track it ends up
/// in, because the same stored note can be shared by tracks of different kinds.
#[derive(Default)]
struct NoteTemplate {
    string: Option<u8>,
    fret: Option<u8>,
    midi: Option<u8>,
    /// MIDI pitch computed from `<ConcertPitch>`, used when `<Midi>` is missing.
    concert_midi: Option<u8>,
    /// Index into the track's drum pieces.
    articulation: Option<u16>,
    /// Guitar Pro 6's drums: the part of the instrument, and how it is played.
    element: Option<u8>,
    variation: u8,
    tied: bool,
    effects: NoteEffects,
}

/// What a note needs to know about its staff to get its pitch.
struct NoteContext<'a> {
    kind: InstrumentKind,
    /// The kind of instrument, as the file names it.
    instrument: &'a str,
    tuning: &'a [u8],
    capo_fret: u8,
    drum_pieces: usize,
    /// The staff's chords by the number the file gives them, for the beats' references.
    chords: &'a HashMap<i64, Id>,
    /// The track's sound bank (Guitar Pro 6), to tell a beat's sound change from a repeat.
    soundbank: &'a str,
    /// Whether the bar is the song's first. Its beats' banks set the sound the track starts
    /// with; they can disagree with the track's own, because tracks share identical beats.
    first_bar: bool,
}

/// What a `<Properties>` element of a staff (or an older track) holds.
#[derive(Default)]
struct StaffProperties {
    tuning: Vec<u8>,
    capo: u8,
    /// The file's number of each chord and the chord (with a placeholder ID).
    chords: Vec<(i64, Chord)>,
}

/// A tempo automation before it is converted with the time signature of its bar.
struct RawTempo {
    bar: usize,
    /// Fraction of the bar (0 = start, 1 = end).
    position: f64,
    beats_per_minute: f64,
    /// Guitar Pro's tempo unit code (1–5), if given.
    unit: Option<u8>,
    linear: bool,
    /// The text written before the tempo mark ("Moderate"), often empty.
    text: String,
}

#[derive(Default)]
struct Importer {
    ids: IdGen,
    /// Per staff: the file's number of each chord → the chord's ID.
    chord_maps: HashMap<Id, HashMap<i64, Id>>,
    /// Per first staff of a track: its lyric lines as (line, first bar, text), for songs whose
    /// beats carry no lyrics of their own.
    track_lyrics: HashMap<Id, Vec<(usize, usize, String)>>,
    /// Whether any beat has lyrics of its own (Guitar Pro 7 writes both; the beats win).
    beat_lyrics: bool,
    /// Per track: its channel strip, for the volume and pan changes after the start.
    strips: HashMap<Id, ChannelStrip>,
    /// The mixer channels of the tracks that are muted or solo.
    channels: Vec<(Option<Id>, ChannelMix)>,
    /// Whether the first bar is a pickup bar.
    pickup: bool,
    not_imported: BTreeMap<String, usize>,
    warnings: BTreeMap<String, usize>,
}

impl Importer {
    fn skip(&mut self, what: String) {
        *self.not_imported.entry(what).or_default() += 1;
    }

    fn warn(&mut self, what: &str) {
        *self.warnings.entry(what.to_string()).or_default() += 1;
    }
}

fn read_meta(node: Node) -> Meta {
    let field = |name: &str| child_text(node, name).unwrap_or_default().to_string();
    Meta {
        title: field("Title"),
        subtitle: field("SubTitle"),
        artist: field("Artist"),
        album: field("Album"),
        words: field("Words"),
        music: field("Music"),
        copyright: field("Copyright"),
        tabber: field("Tabber"),
        instructions: field("Instructions"),
        notices: field("Notices"),
    }
    // The rest of <Score> is page layout (headers, footers, zoom, systems per line), which
    // belongs to printing (M4).
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_elements_than_the_limit_are_refused() {
        // The document itself, <GPIF> and three elements in it.
        let xml = "<GPIF><A/><A/><A/></GPIF>";
        assert!(parse_xml(xml, 5).is_ok());
        let error = parse_xml(xml, 4).unwrap_err();
        assert!(matches!(
            error,
            Error::Xml(roxmltree::Error::NodesLimitReached)
        ));
    }
}
