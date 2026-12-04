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

use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;

use model::{
    Bar, Beat, BeatMarks, Bend, Chord, ChordDiagram, Clef, DirectionJump, DirectionTarget,
    DrumPiece, Duration, Dynamic, Fade, Finger, GpSound, Grace, Hairpin, Harmonic, Id, IdGen,
    Instrument, InstrumentKind, KeySignature, MasterBar, Meta, Note, NoteEffects, NotePitch,
    NoteValue, Score, Section, Slap, Staff, Stroke, StrokeDirection, StrokeKind, TempoChange,
    Track, TripletFeel, Tuplet, Voice,
};
use roxmltree::{Document, Node};
use timing::{Rational, TimeSignature};

use crate::{Error, FileInfo, Import, sound};

type Result<T> = std::result::Result<T, Error>;

/// Imports a score from GPIF XML (the contents of `Content/score.gpif`).
pub fn import_gpif(xml: &str) -> Result<Import> {
    let doc = Document::parse(xml)?;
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
    for track in &tracks {
        if let Some(strip) = im.strips.remove(&track.id) {
            let lanes = strip_lanes(&mut im.ids, track.id, &strip, &score.master_bars);
            score.automation.extend(lanes);
        }
    }
    score.tracks = tracks;
    score.tempo_changes = build_tempo_changes(&mut im, &raw_tempo, &score.master_bars)?;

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

struct BarTemplate {
    clef: Clef,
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
    tied: bool,
    effects: NoteEffects,
}

/// What a note needs to know about its staff to get its pitch.
struct NoteContext<'a> {
    kind: InstrumentKind,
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

    // ---- Reading the lists ------------------------------------------------------------------

    fn read_rhythm(&mut self, node: Node) -> Result<Duration> {
        let mut value = None;
        let mut dots = 0;
        let mut tuplet = None;
        for child in elements(node) {
            match child.tag_name().name() {
                "NoteValue" => value = Some(parse_note_value(text(child))?),
                "AugmentationDot" => dots = parse_attr(child, "count")?.unwrap_or(0),
                "PrimaryTuplet" => {
                    let actual: u8 = parse_attr(child, "num")?.unwrap_or(1);
                    let normal: u8 = parse_attr(child, "den")?.unwrap_or(1);
                    if actual == 0 || normal == 0 {
                        return Err(format_error(format!(
                            "rhythm {} has the tuplet {actual}:{normal}",
                            node.attribute("id").unwrap_or("?")
                        )));
                    }
                    if actual != normal {
                        tuplet = Some(Tuplet { actual, normal });
                    }
                }
                other => self.skip(format!("Rhythm/{other}")),
            }
        }
        if dots > 4 {
            return Err(format_error(format!("a rhythm has {dots} dots")));
        }
        let value = value.ok_or_else(|| format_error("a rhythm has no <NoteValue>".into()))?;
        Ok(Duration {
            value,
            dots,
            tuplet,
        })
    }

    fn read_note(&mut self, node: Node) -> Result<NoteTemplate> {
        let mut note = NoteTemplate::default();
        for child in elements(node) {
            match child.tag_name().name() {
                "InstrumentArticulation" => note.articulation = Some(parse(text(child))?),
                "Properties" => {
                    for property in elements(child) {
                        self.read_note_property(property, &mut note)?;
                    }
                }
                // Only the destination matters: it marks the note as continuing the previous
                // one. The origin flag on the previous note says the same thing.
                "Tie" => note.tied = child.attribute("destination") == Some("true"),
                "LetRing" => note.effects.let_ring = true,
                "Vibrato" => note.effects.vibrato = true,
                "Trill" => note.effects.trill = parse(text(child)).ok(),
                "Accent" => note.effects.accent_flags = parse(text(child))?,
                "AntiAccent" => note.effects.ghost = true,
                "XProperties" => {
                    for property in elements(child) {
                        let id = property.attribute("id").unwrap_or("?");
                        self.skip(format!("Note/XProperty {id}"));
                    }
                }
                other => self.skip(format!("Note/{other}")),
            }
        }
        Ok(note)
    }

    fn read_note_property(&mut self, property: Node, note: &mut NoteTemplate) -> Result<()> {
        let name = property.attribute("name").unwrap_or_default();
        let value = |tag: &str| child_text(property, tag).unwrap_or_default();
        let float = |tag: &str| parse::<f32>(value(tag));
        match name {
            "String" => note.string = Some(parse(value("String"))?),
            "Fret" => note.fret = Some(parse(value("Fret"))?),
            "Midi" => note.midi = Some(parse(value("Number"))?),
            "ConcertPitch" => {
                note.concert_midi = child_named(property, "Pitch").and_then(pitch_to_midi)
            }
            // Written pitch for transposing instruments: derived, not needed.
            "TransposedPitch" => {}
            "PalmMuted" => note.effects.palm_mute = true,
            "Muted" => note.effects.dead = true,
            "Tapped" => note.effects.tapped = true,
            "HopoOrigin" => note.effects.hammer_pull = true,
            // Implied by HopoOrigin on the previous note.
            "HopoDestination" => {}
            "Slide" => note.effects.slide_flags = parse(value("Flags"))?,
            "Harmonic" => {}
            "HarmonicType" => harmonic(note).kind = value("HType").to_string(),
            "HarmonicFret" => harmonic(note).fret = float("HFret")?,
            "Bended" => {}
            "BendOriginOffset" => bend(note).origin.0 = float("Float")?,
            "BendOriginValue" => bend(note).origin.1 = float("Float")?,
            "BendMiddleOffset1" => bend(note).middle1.0 = float("Float")?,
            "BendMiddleOffset2" => bend(note).middle2.0 = float("Float")?,
            "BendMiddleValue" => {
                let middle = float("Float")?;
                bend(note).middle1.1 = middle;
                bend(note).middle2.1 = middle;
            }
            "BendDestinationOffset" => bend(note).destination.0 = float("Float")?,
            "BendDestinationValue" => bend(note).destination.1 = float("Float")?,
            other => self.skip(format!("Note/Property {other}")),
        }
        Ok(())
    }

    fn read_beat(&mut self, node: Node, rhythms: &HashMap<i64, Duration>) -> Result<BeatTemplate> {
        let id = gpif_id(node)?;
        let mut duration = None;
        let mut grace = None;
        let mut dynamic = Dynamic::default();
        let mut notes = Vec::new();
        // Pick stroke, brush and arpeggio marks, and a brush's length in MIDI ticks.
        let mut pick = None;
        let mut brush = None;
        let mut arpeggio = None;
        let mut brush_ticks = 0;
        let mut marks = BeatMarks::default();
        let mut chord = None;
        let mut lyrics = Vec::new();
        let mut bank = None;
        // Guitar Pro 6 keeps the whammy bar as beat properties.
        let mut gp6_whammy = Gp6Whammy::default();
        for child in elements(node) {
            match child.tag_name().name() {
                "Chord" => chord = text(child).trim().parse().ok(),
                "Bank" => {
                    let name = text(child).trim();
                    if !name.is_empty() {
                        bank = Some(name.to_string());
                    }
                }
                "Lyrics" => {
                    for line in elements(child).filter(|l| l.has_tag_name("Line")) {
                        lyrics.push(text(line).trim().to_string());
                    }
                    lyrics.truncate(model::MAX_LYRIC_LINES);
                    while lyrics.last().is_some_and(String::is_empty) {
                        lyrics.pop();
                    }
                    self.beat_lyrics |= !lyrics.is_empty();
                }
                "Rhythm" => {
                    let rhythm_id: i64 = parse_attr(child, "ref")?
                        .ok_or_else(|| format_error(format!("beat {id} has no rhythm")))?;
                    let rhythm = rhythms
                        .get(&rhythm_id)
                        .ok_or_else(|| missing("beat", id, "rhythm", rhythm_id))?;
                    duration = Some(*rhythm);
                }
                "Notes" => {
                    notes = id_list(text(child))?
                        .into_iter()
                        .filter(|&n| n >= 0)
                        .collect()
                }
                "GraceNotes" => {
                    grace = match text(child) {
                        "BeforeBeat" => Some(Grace::BeforeBeat),
                        "OnBeat" => Some(Grace::OnBeat),
                        other => {
                            self.skip(format!("Beat/GraceNotes {other}"));
                            None
                        }
                    }
                }
                "Dynamic" => match parse_dynamic(text(child)) {
                    Some(d) => dynamic = d,
                    None => self.skip(format!("Beat/Dynamic {}", text(child))),
                },
                "Properties" => {
                    for property in elements(child) {
                        let marked =
                            || child_named(property, "Direction").and_then(|d| direction(text(d)));
                        match property.attribute("name").unwrap_or_default() {
                            // Guitar Pro's pickup selector for its own sound engine.
                            "PrimaryPickupVolume" | "PrimaryPickupTone" => {}
                            "PickStroke" => pick = marked(),
                            "Brush" => brush = marked(),
                            "Slapped" => marks.slap = Some(Slap::Slap),
                            "Popped" => marks.slap = Some(Slap::Pop),
                            name if name.starts_with("WhammyBar") => {
                                if !gp6_whammy.read(name, property)? {
                                    self.skip(format!("Beat/Property {name}"));
                                }
                            }
                            other => self.skip(format!("Beat/Property {other}")),
                        }
                    }
                }
                "Arpeggio" => arpeggio = direction(text(child)),
                // GP7 names the repeated value as a fraction of the beat; the slash count is
                // that of the note value it stands for (as alphaTab reads it).
                "Tremolo" => match text(child) {
                    "1/4" => marks.tremolo_picking = 1,
                    "1/2" => marks.tremolo_picking = 2,
                    "1/8" => marks.tremolo_picking = 3,
                    other => self.skip(format!("Beat/Tremolo {other}")),
                },
                "Fadding" => match text(child) {
                    "FadeIn" => marks.fade = Some(Fade::In),
                    "FadeOut" => marks.fade = Some(Fade::Out),
                    "VolumeSwell" => marks.fade = Some(Fade::VolumeSwell),
                    other => self.skip(format!("Beat/Fadding {other}")),
                },
                "Hairpin" => match text(child) {
                    "Crescendo" => marks.hairpin = Some(Hairpin::Crescendo),
                    "Decrescendo" => marks.hairpin = Some(Hairpin::Decrescendo),
                    other => self.skip(format!("Beat/Hairpin {other}")),
                },
                "Whammy" => {
                    let point = |offset: &str, value: &str| -> Result<(f32, f32)> {
                        Ok((
                            parse_attr(child, offset)?.unwrap_or(0.0),
                            parse_attr(child, value)?.unwrap_or(0.0),
                        ))
                    };
                    marks.whammy = Some(Bend {
                        origin: point("originOffset", "originValue")?,
                        middle1: point("middleOffset1", "middleValue")?,
                        middle2: point("middleOffset2", "middleValue")?,
                        destination: point("destinationOffset", "destinationValue")?,
                    });
                }
                "XProperties" => {
                    for property in elements(child) {
                        // The length of a brush (strum), from the first string to the last,
                        // in MIDI ticks of 960 per quarter (knowledge/gp-file-format.md).
                        if property.attribute("id") == Some("687935489") {
                            brush_ticks = child_named(property, "Int")
                                .and_then(|i| text(i).trim().parse::<i64>().ok())
                                .unwrap_or(0)
                                .max(0);
                        }
                    }
                }
                // Stem directions and beaming: layout decisions, made by our own layout.
                "TransposedPitchStemOrientation"
                | "ConcertPitchStemOrientation"
                | "UserTransposedPitchStemOrientation" => {}
                other => self.skip(format!("Beat/{other}")),
            }
        }
        let duration = duration.ok_or_else(|| format_error(format!("beat {id} has no rhythm")))?;
        if marks.whammy.is_none() {
            marks.whammy = gp6_whammy.bend();
        }
        // A brush says more than an arpeggio, which says more than a pick direction.
        let stroke = if let Some(direction) = brush {
            Some(Stroke {
                direction,
                kind: StrokeKind::Brush {
                    length: Rational::new(brush_ticks, 3840),
                },
            })
        } else if let Some(direction) = arpeggio {
            Some(Stroke {
                direction,
                kind: StrokeKind::Arpeggio,
            })
        } else {
            pick.map(|direction| Stroke {
                direction,
                kind: StrokeKind::Pick,
            })
        };
        Ok(BeatTemplate {
            duration,
            grace,
            dynamic,
            stroke,
            marks,
            chord,
            lyrics,
            notes,
            bank,
        })
    }

    fn read_voice(&mut self, node: Node) -> Result<Vec<i64>> {
        let mut beats = Vec::new();
        for child in elements(node) {
            match child.tag_name().name() {
                "Beats" => {
                    beats = id_list(text(child))?
                        .into_iter()
                        .filter(|&b| b >= 0)
                        .collect();
                }
                other => self.skip(format!("Voice/{other}")),
            }
        }
        Ok(beats)
    }

    fn read_bar(&mut self, node: Node) -> Result<BarTemplate> {
        let mut bar = BarTemplate {
            clef: Clef::default(),
            voices: Vec::new(),
        };
        for child in elements(node) {
            match child.tag_name().name() {
                "Clef" => {
                    bar.clef = match text(child) {
                        "G2" => Clef::Treble,
                        "F4" => Clef::Bass,
                        "C3" => Clef::Alto,
                        "C4" => Clef::Tenor,
                        "Neutral" => Clef::Neutral,
                        other => {
                            self.skip(format!("Bar/Clef {other}"));
                            Clef::Treble
                        }
                    }
                }
                "Voices" => bar.voices = id_list(text(child))?,
                "XProperties" => {}
                other => self.skip(format!("Bar/{other}")),
            }
        }
        Ok(bar)
    }

    /// Reads a master bar; returns it with its section (letter, name) and its bar IDs.
    #[allow(clippy::type_complexity)]
    fn read_master_bar(
        &mut self,
        node: Node,
    ) -> Result<(MasterBar, Option<(String, String)>, Vec<i64>)> {
        let mut bar = MasterBar {
            id: self.ids.next_id(),
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            key_signature: KeySignature::default(),
            repeat_start: false,
            repeat_end: None,
            alternate_endings: 0,
            targets: Vec::new(),
            jumps: Vec::new(),
            triplet_feel: TripletFeel::None,
            double_bar: false,
            free_time: false,
        };
        let mut section = None;
        let mut bar_ids = Vec::new();
        for child in elements(node) {
            match child.tag_name().name() {
                "Time" => bar.time_signature = parse_time_signature(text(child))?,
                "Key" => {
                    let accidentals = child_text(child, "AccidentalCount").unwrap_or("0");
                    bar.key_signature = KeySignature {
                        accidentals: parse(accidentals)?,
                        minor: child_text(child, "Mode")
                            .is_some_and(|m| m.eq_ignore_ascii_case("minor")),
                    };
                }
                "Bars" => bar_ids = id_list(text(child))?,
                "Section" => {
                    section = Some((
                        child_text(child, "Letter").unwrap_or_default().to_string(),
                        child_text(child, "Text").unwrap_or_default().to_string(),
                    ));
                }
                "Repeat" => {
                    bar.repeat_start = child.attribute("start") == Some("true");
                    if child.attribute("end") == Some("true") {
                        bar.repeat_end = Some(parse_attr(child, "count")?.unwrap_or(2));
                    }
                }
                "AlternateEndings" => {
                    for ending in id_list(text(child))? {
                        if (1..=32).contains(&ending) {
                            bar.alternate_endings |= 1 << (ending - 1);
                        }
                    }
                }
                "Directions" => {
                    for direction in elements(child) {
                        let value = text(direction);
                        match direction.tag_name().name() {
                            "Target" => match parse_target(value) {
                                Some(t) => bar.targets.push(t),
                                None => self.skip(format!("MasterBar/Directions/Target {value}")),
                            },
                            "Jump" => match parse_jump(value) {
                                Some(j) => bar.jumps.push(j),
                                None => self.skip(format!("MasterBar/Directions/Jump {value}")),
                            },
                            other => self.skip(format!("MasterBar/Directions/{other}")),
                        }
                    }
                }
                "TripletFeel" => match parse_triplet_feel(text(child)) {
                    Some(feel) => bar.triplet_feel = feel,
                    None => self.skip(format!("MasterBar/TripletFeel {}", text(child))),
                },
                "DoubleBar" => bar.double_bar = true,
                "FreeTime" => bar.free_time = true,
                // Beaming rules and display scale: layout, made by our own layout.
                "XProperties" => {}
                other => self.skip(format!("MasterBar/{other}")),
            }
        }
        Ok((bar, section, bar_ids))
    }

    fn read_track(&mut self, node: Node) -> Result<Track> {
        let mut track = Track {
            drum_lanes: None,
            notation: Default::default(),
            id: self.ids.next_id(),
            name: String::new(),
            short_name: String::new(),
            color: [128, 128, 128],
            instrument: Instrument {
                kind: InstrumentKind::Pitched,
                gp_type: String::new(),
                midi_program: 0,
                drum_pieces: Vec::new(),
                pickup: None,
                gp_sound: GpSound::default(),
            },
            staves: Vec::new(),
        };
        // Older files keep tuning and capo on the track instead of the staff.
        let mut track_tuning = Vec::new();
        let mut track_capo = 0;
        let mut track_chords = Vec::new();
        let mut percussion = false;
        let mut mixer = ChannelStrip::default();
        let mut lyric_lines = Vec::new();
        // Semitones between written and sounding pitch, from <Transpose> and <PartSounding>.
        let mut transpositions = Vec::new();
        for child in elements(node) {
            match child.tag_name().name() {
                "Lyrics" => {
                    // Five lines, each with its text and the bar it starts in (0-based).
                    for (line, node) in elements(child)
                        .filter(|l| l.has_tag_name("Line"))
                        .take(model::MAX_LYRIC_LINES)
                        .enumerate()
                    {
                        let text = child_text(node, "Text").unwrap_or_default();
                        let start = child_text(node, "Offset")
                            .and_then(|offset| offset.trim().parse().ok())
                            .unwrap_or(0);
                        if !text.trim().is_empty() {
                            lyric_lines.push((line, start, text.to_string()));
                        }
                    }
                }
                "Name" => track.name = text(child).to_string(),
                "ShortName" => track.short_name = text(child).to_string(),
                "Color" => {
                    let rgb = id_list(text(child))?;
                    if let [r, g, b] = rgb[..] {
                        track.color = [r as u8, g as u8, b as u8];
                    }
                }
                "InstrumentSet" => {
                    track.instrument.gp_type =
                        child_text(child, "Type").unwrap_or_default().to_string();
                    if let Some(set) = child_named(child, "Elements") {
                        track.instrument.drum_pieces = read_drum_pieces(set)?;
                    }
                }
                // Guitar Pro 6: the instrument by name, and its General MIDI sound.
                "Instrument" => {
                    track.instrument.gp_type =
                        child.attribute("ref").unwrap_or_default().to_string();
                }
                "GeneralMidi" => {
                    percussion = child.attribute("table") == Some("Percussion");
                    if let Some(program) = child_text(child, "Program") {
                        track.instrument.midi_program = parse(program)?;
                    }
                }
                // Guitar Pro 7 and 8: the track's sounds (several when it changes sound
                // during the song; the first is the one it starts with).
                "Sounds" => {
                    let mut sounds = elements(child).filter(|s| s.has_tag_name("Sound"));
                    if let Some(sound) = sounds.next() {
                        if let Some(program) =
                            child_named(sound, "MIDI").and_then(|midi| child_text(midi, "Program"))
                        {
                            track.instrument.midi_program = parse(program)?;
                        }
                        track.instrument.gp_sound = read_sound(sound);
                    }
                    if sounds.next().is_some() {
                        self.skip("Track/Sounds (sound changes)".to_string());
                    }
                }
                // Guitar Pro 6 keeps the sound here; Guitar Pro 7 only its mixer settings.
                "RSE" => {
                    if let Some(sound) = read_gp6_sound(child)? {
                        track.instrument.gp_sound = sound;
                    }
                    if let Some(strip) = child_named(child, "ChannelStrip") {
                        mixer = read_channel_strip(strip);
                    }
                }
                "Properties" => {
                    let props = self.read_staff_properties(child)?;
                    (track_tuning, track_capo, track_chords) =
                        (props.tuning, props.capo, props.chords);
                }
                "Staves" => {
                    for staff in elements(child).filter(|s| s.has_tag_name("Staff")) {
                        let props = match child_named(staff, "Properties") {
                            Some(properties) => self.read_staff_properties(properties)?,
                            None => StaffProperties::default(),
                        };
                        let id = self.ids.next_id();
                        let (chords, numbers) = self.chords_with_ids(props.chords);
                        self.chord_maps.insert(id, numbers);
                        track.staves.push(Staff {
                            id,
                            tuning: props.tuning,
                            capo_fret: props.capo,
                            bars: Vec::new(),
                            regions: Vec::new(),
                            chords,
                        });
                    }
                }
                // The sounds the track switches to during the song. The sound at the start is
                // the first of <Sounds>, read above.
                "Automations" => {
                    for automation in elements(child).filter(|a| a.has_tag_name("Automation")) {
                        let kind = child_text(automation, "Type").unwrap_or_default();
                        let at_start = child_text(automation, "Bar").unwrap_or("0").trim() == "0"
                            && child_text(automation, "Position").unwrap_or("0").trim() == "0";
                        match kind {
                            "Sound" if at_start => {}
                            "Sound" => self.skip("Track/Sounds (sound changes)".to_string()),
                            other => self.skip(format!("Track/Automation {other}")),
                        }
                    }
                }
                "Transpose" => {
                    let number =
                        |tag| -> Result<i32> { parse(child_text(child, tag).unwrap_or("0")) };
                    transpositions.push(number("Chromatic")? + 12 * number("Octave")?);
                }
                "PartSounding" => {
                    let pitch = child_text(child, "TranspositionPitch").unwrap_or("0");
                    transpositions.push(parse(pitch)?);
                }
                // Playing style, palm-mute amount and accentuation for Guitar Pro's sound
                // engine (S5, #227): only reported when they differ from the default.
                "PlayingStyle" | "PalmMute" | "AutoAccentuation" => {
                    let value = text(child).trim();
                    if !matches!(value, "" | "Default" | "0") {
                        self.skip(format!("Track/{}", child.tag_name().name()));
                    }
                }
                // Guitar Pro's own layout, sound engine and MIDI routing.
                "MIDISettings"
                | "SystemsDefautLayout"
                | "SystemsLayout"
                | "IconId"
                | "AudioEngineState"
                | "ForcedSound"
                | "PlaybackState"
                | "MidiConnection"
                | "UseOneChannelPerString" => {}
                other => self.skip(format!("Track/{other}")),
            }
        }
        if track.staves.is_empty() {
            track.staves.push(Staff {
                id: self.ids.next_id(),
                tuning: Vec::new(),
                capo_fret: 0,
                bars: Vec::new(),
                regions: Vec::new(),
                chords: Vec::new(),
            });
        }
        if !lyric_lines.is_empty() {
            self.track_lyrics.insert(track.staves[0].id, lyric_lines);
        }
        for staff in &mut track.staves {
            if staff.tuning.is_empty() && !track_tuning.is_empty() {
                staff.tuning = track_tuning.clone();
                staff.capo_fret = track_capo;
            }
            // Chords kept on the track belong to every staff that has none of its own.
            if staff.chords.is_empty() && !track_chords.is_empty() {
                let (chords, numbers) = self.chords_with_ids(track_chords.clone());
                staff.chords = chords;
                self.chord_maps.insert(staff.id, numbers);
            }
        }
        track.instrument.kind = if track.instrument.gp_type == "drumKit" || percussion {
            InstrumentKind::Drums
        } else if track.staves.iter().any(|s| !s.tuning.is_empty()) {
            InstrumentKind::Fretted
        } else {
            InstrumentKind::Pitched
        };
        // Guitars and basses sound an octave below their written notes, which the layout
        // already assumes; any other transposition is a transposing instrument (N13, #212).
        let expected = if track.instrument.kind == InstrumentKind::Fretted {
            -12
        } else {
            0
        };
        if transpositions.iter().any(|&t| t != expected) {
            self.skip("Track/Transpose (transposing instrument)".to_string());
        }
        track.instrument.gp_sound.mixer_volume = mixer.volume;
        track.instrument.gp_sound.mixer_pan = mixer.pan;
        self.strips.insert(track.id, mixer);
        if track.instrument.kind != InstrumentKind::Drums {
            track.instrument.drum_pieces.clear();
        }
        if track.instrument.kind == InstrumentKind::Fretted {
            let bass = (32..=39).contains(&track.instrument.midi_program)
                || track.instrument.gp_type.to_lowercase().contains("bass");
            track.instrument.pickup = sound::pickup(&track.instrument.gp_sound, bass);
        }
        Ok(track)
    }

    /// Reads tuning and capo from a `<Properties>` element of a staff (or an older track).
    fn read_staff_properties(&mut self, properties: Node) -> Result<StaffProperties> {
        let mut tuning = Vec::new();
        let mut capo = 0;
        let mut chords = Vec::new();
        for property in elements(properties) {
            if !property.has_tag_name("Property") {
                // <Name> holds the staff's name ("Standard" or empty), which Guitar Pro
                // doesn't show anywhere; anything else is reported.
                if !property.has_tag_name("Name") {
                    self.skip(format!("Staff/{}", property.tag_name().name()));
                }
                continue;
            }
            match property.attribute("name").unwrap_or_default() {
                "Tuning" => {
                    // Drum kits carry a dummy tuning marked <Flat/>... and all zeros.
                    let pitches = id_list(child_text(property, "Pitches").unwrap_or_default())?;
                    if pitches.iter().any(|&p| p != 0) {
                        tuning = pitches
                            .into_iter()
                            .map(|p| u8::try_from(p).map_err(|_| bad_number(&p.to_string())))
                            .collect::<Result<_>>()?;
                    }
                }
                "CapoFret" => capo = parse(child_text(property, "Fret").unwrap_or("0"))?,
                // The chords of the staff: names only, or with a diagram. Both lists number
                // their items; a beat refers to a number of either.
                "ChordCollection" | "DiagramCollection" => {
                    if let Some(items) = child_named(property, "Items") {
                        for item in elements(items).filter(|i| i.has_tag_name("Item")) {
                            let number = gpif_id(item)?;
                            let chord = read_chord_item(item)?;
                            chords.retain(|(known, _): &(i64, Chord)| *known != number);
                            chords.push((number, chord));
                        }
                    }
                }
                "PartialCapoFret" => {
                    if child_text(property, "Fret").is_some_and(|f| f != "0") {
                        self.skip("Staff/Property PartialCapoFret".to_string());
                    }
                }
                // Guitar Pro's chord editor state, fret count of the fretboard view, and the
                // partial capo strings (only meaningful with a partial capo).
                "ChordWorkingSet"
                | "DiagramWorkingSet"
                | "FretCount"
                | "PartialCapoStringFlags"
                | "TuningFlat" => {}
                other => self.skip(format!("Staff/Property {other}")),
            }
        }
        Ok(StaffProperties {
            tuning,
            capo,
            chords,
        })
    }

    /// Gives chords read from a file their IDs; also returns the file's numbers → IDs.
    fn chords_with_ids(&mut self, chords: Vec<(i64, Chord)>) -> (Vec<Chord>, HashMap<i64, Id>) {
        let mut numbers = HashMap::new();
        let mut out = Vec::with_capacity(chords.len());
        for (number, mut chord) in chords {
            chord.id = self.ids.next_id();
            numbers.insert(number, chord.id);
            out.push(chord);
        }
        out.sort_by_key(|chord| chord.id);
        (out, numbers)
    }

    /// Reads the track order and the tempo automations.
    fn read_master_track(&mut self, node: Node) -> Result<(Option<Vec<i64>>, Vec<RawTempo>)> {
        let mut order = None;
        let mut tempo = Vec::new();
        for child in elements(node) {
            match child.tag_name().name() {
                "Tracks" => order = Some(id_list(text(child))?),
                "Automations" => {
                    for automation in elements(child) {
                        let kind = child_text(automation, "Type").unwrap_or_default();
                        if kind != "Tempo" {
                            self.skip(format!("MasterTrack/Automation {kind}"));
                            continue;
                        }
                        let mut values = child_text(automation, "Value")
                            .unwrap_or_default()
                            .split_whitespace();
                        let bar: i64 = parse(child_text(automation, "Bar").unwrap_or("0"))?;
                        if bar < 0 {
                            continue;
                        }
                        tempo.push(RawTempo {
                            bar: bar as usize,
                            position: parse(child_text(automation, "Position").unwrap_or("0"))?,
                            beats_per_minute: parse(values.next().unwrap_or_default())?,
                            unit: values.next().map(parse).transpose()?,
                            linear: child_text(automation, "Linear") == Some("true"),
                            text: child_text(automation, "Text")
                                .unwrap_or_default()
                                .to_string(),
                        });
                    }
                }
                // Guitar Pro's master effects.
                "RSE" => {}
                other => self.skip(format!("MasterTrack/{other}")),
            }
        }
        Ok((order, tempo))
    }

    // ---- Building the score -----------------------------------------------------------------

    fn build_bar(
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
        Ok(Bar {
            clef: template.clef,
            voices,
        })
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
            notes,
        })
    }

    /// Builds a note for a staff. Returns `None` (and records a warning) for a note whose
    /// pitch can't be determined.
    fn build_note(&mut self, template: &NoteTemplate, context: &NoteContext) -> Option<Note> {
        let stored_midi = template.midi.or(template.concert_midi);
        let pitch = match context.kind {
            InstrumentKind::Drums => match template.articulation {
                Some(piece) => {
                    if usize::from(piece) >= context.drum_pieces {
                        self.warn("drum note refers to a drum piece the kit doesn't have");
                    }
                    NotePitch::Drum { piece }
                }
                None => {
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
        Some(Note {
            id: self.ids.next_id(),
            pitch,
            tied: template.tied,
            effects: template.effects.clone(),
        })
    }
}

/// Puts the tracks in the order of the master track's list. Tracks the list doesn't mention
/// keep their file order after the listed ones.
fn order_tracks(mut tracks: Vec<(i64, Track)>, order: &[i64]) -> Result<Vec<(i64, Track)>> {
    let mut ordered = Vec::with_capacity(tracks.len());
    for &id in order {
        if id < 0 {
            continue;
        }
        let index = tracks
            .iter()
            .position(|(gpif, _)| *gpif == id)
            .ok_or_else(|| missing("master track", -1, "track", id))?;
        ordered.push(tracks.remove(index));
    }
    ordered.append(&mut tracks);
    Ok(ordered)
}

fn build_tempo_changes(
    im: &mut Importer,
    raw: &[RawTempo],
    master_bars: &[MasterBar],
) -> Result<Vec<TempoChange>> {
    let mut changes = Vec::with_capacity(raw.len());
    for tempo in raw {
        let Some(master_bar) = master_bars.get(tempo.bar) else {
            im.warn("tempo change after the last bar (ignored)");
            continue;
        };
        // Tempo unit codes, from alphaTab's reading of the format (knowledge/gp-file-format.md):
        // 1 = eighth, 2 = quarter, 3 = dotted quarter, 4 = half, 5 = dotted half.
        let beat_unit = match tempo.unit {
            Some(1) => Rational::new(1, 8),
            Some(2) => Rational::new(1, 4),
            Some(3) => Rational::new(3, 8),
            Some(4) => Rational::new(1, 2),
            Some(5) => Rational::new(3, 4),
            Some(_) => {
                im.warn("tempo with an unknown beat unit (read as quarter notes)");
                Rational::new(1, 4)
            }
            None => {
                im.warn("tempo without a beat unit (read as quarter notes)");
                Rational::new(1, 4)
            }
        };
        // The position is a fraction of the bar. Round it to a 1/1920 grid of the bar length,
        // which is finer than any note Guitar Pro can write.
        let bar_length = master_bar.time_signature.bar_length();
        let grid = 1920;
        let steps = (tempo.position.clamp(0.0, 1.0) * f64::from(grid)).round() as i64;
        let offset = bar_length * Rational::new(steps, grid.into());
        changes.push(TempoChange {
            id: im.ids.next_id(),
            bar: tempo.bar,
            offset,
            quarters_per_minute: tempo.beats_per_minute * beat_unit.to_f64() * 4.0,
            beats_per_minute: tempo.beats_per_minute,
            beat_unit,
            ramp_to_next: tempo.linear,
            text: tempo.text.clone(),
        });
    }
    changes.sort_by_key(|c| (c.bar, c.offset));
    Ok(changes)
}

/// A `<Sound>` of Guitar Pro 7 and 8: name, library path and RSE sound bank, pickup
/// setting and effect chain.
fn read_sound(sound: Node) -> GpSound {
    let rse = child_named(sound, "RSE");
    GpSound {
        soundbank: rse
            .and_then(|rse| child_text(rse, "SoundbankPatch"))
            .unwrap_or_default()
            .to_string(),
        name: child_text(sound, "Name").unwrap_or_default().to_string(),
        category: child_text(sound, "Path").unwrap_or_default().to_string(),
        pickup_setting: rse
            .and_then(|rse| child_named(rse, "Pickups"))
            .and_then(|pickups| child_text(pickups, "OverloudPosition"))
            .and_then(|position| position.trim().parse().ok()),
        effects: rse
            .and_then(|rse| child_named(rse, "EffectChain"))
            .map(effect_ids)
            .unwrap_or_default(),
        mixer_volume: None,
        mixer_pan: None,
    }
}

/// One automation of a channel strip.
struct StripPoint {
    bar: usize,
    /// Fraction of the bar (0 = start, 1 = end).
    position: f64,
    /// As the file stores it: 0-1.
    value: f32,
    linear: bool,
}

/// A track's channel strip: where its fader and pan start, and what changes later.
#[derive(Default)]
struct ChannelStrip {
    /// Start fader (0-1) and pan (-1 to 1).
    volume: Option<f32>,
    pan: Option<f32>,
    /// Whether the start automation (bar 0) is a linear one; false for a start that comes
    /// from the parameter.
    volume_linear: bool,
    pan_linear: bool,
    volume_changes: Vec<StripPoint>,
    pan_changes: Vec<StripPoint>,
}

/// The track's starting fader and pan from its `<ChannelStrip>` (Guitar Pro 7 and 8, inside
/// the track's `<RSE>`): `Parameters` holds 16 values 0–1 whose 12th is the pan (0.5 centre)
/// and 13th the volume; an automation of `DSPParam_11` (pan) or `DSPParam_12` (volume) in bar
/// 0 is the value Guitar Pro shows and wins over the parameter. The other automations of
/// these two types (later bars, or a second one in bar 0) are the changes during the song.
fn read_channel_strip(strip: Node) -> ChannelStrip {
    let number = |text: &str| text.trim().parse::<f32>().ok().filter(|v| v.is_finite());
    let parameter = |index: usize| {
        child_text(strip, "Parameters")
            .and_then(|p| p.split_whitespace().nth(index))
            .and_then(number)
    };
    // All automations of a type, in file order, with the first one in bar 0 apart.
    let automations = |kind: &str| {
        let mut start = None;
        let mut rest = Vec::new();
        let Some(list) = child_named(strip, "Automations") else {
            return (start, rest);
        };
        for a in elements(list)
            .filter(|a| a.has_tag_name("Automation"))
            .filter(|a| child_text(*a, "Type") == Some(kind))
        {
            let Some(value) = child_text(a, "Value").and_then(number) else {
                continue;
            };
            let Some(bar) = child_text(a, "Bar").and_then(|b| b.trim().parse::<i64>().ok()) else {
                continue;
            };
            let Ok(bar) = usize::try_from(bar) else {
                continue;
            };
            let point = StripPoint {
                bar,
                position: child_text(a, "Position")
                    .and_then(|p| p.trim().parse().ok())
                    .unwrap_or(0.0),
                value,
                linear: child_text(a, "Linear") == Some("true"),
            };
            if bar == 0 && start.is_none() {
                start = Some(point);
            } else {
                rest.push(point);
            }
        }
        (start, rest)
    };
    let (volume_start, volume_changes) = automations("DSPParam_12");
    let (pan_start, pan_changes) = automations("DSPParam_11");
    let volume = volume_start
        .as_ref()
        .map(|p| p.value)
        .or_else(|| parameter(12));
    let pan = pan_start
        .as_ref()
        .map(|p| p.value)
        .or_else(|| parameter(11));
    ChannelStrip {
        volume: volume.map(|v| v.clamp(0.0, 1.0)),
        pan: pan.map(|p| (p * 2.0 - 1.0).clamp(-1.0, 1.0)),
        volume_linear: volume_start.is_some_and(|p| p.linear),
        pan_linear: pan_start.is_some_and(|p| p.linear),
        volume_changes,
        pan_changes,
    }
}

/// The volume and pan lanes of a track from its channel strip's later automations. The volume
/// lane holds dB relative to the start volume (the fader starts there), the pan lane the
/// pan itself. Positions are fractions of the bar, rounded to 1/1920 like tempo changes.
fn strip_lanes(
    ids: &mut IdGen,
    track: Id,
    strip: &ChannelStrip,
    master_bars: &[MasterBar],
) -> Vec<model::AutomationLane> {
    use model::{AutomationTarget, CurveShape};
    let shape = |linear| {
        if linear {
            CurveShape::Linear
        } else {
            CurveShape::Step
        }
    };
    let changes =
        |points: &[StripPoint], value: &dyn Fn(f32) -> f32| -> Vec<crate::automation::Change> {
            points
                .iter()
                .filter_map(|p| {
                    let bar = master_bars.get(p.bar)?;
                    let grid = 1920;
                    let steps = (p.position.clamp(0.0, 1.0) * f64::from(grid)).round() as i64;
                    Some(crate::automation::Change {
                        bar: p.bar,
                        offset: bar.time_signature.bar_length() * Rational::new(steps, grid.into()),
                        value: value(p.value),
                        shape: shape(p.linear),
                    })
                })
                .collect()
        };
    let start_db = strip.volume.map_or(0.0, model::db_from_gp_fader);
    let volume = |v: f32| {
        (model::db_from_gp_fader(v.clamp(0.0, 1.0)) - start_db)
            .clamp(model::VOLUME_MIN_DB, model::VOLUME_MAX_DB)
    };
    let pan = |p: f32| (p * 2.0 - 1.0).clamp(-1.0, 1.0);
    let mut lanes = Vec::new();
    lanes.extend(crate::automation::lane(
        ids,
        AutomationTarget::TrackVolume(track),
        (0.0, shape(strip.volume_linear)),
        changes(&strip.volume_changes, &volume),
        master_bars.len(),
    ));
    lanes.extend(crate::automation::lane(
        ids,
        AutomationTarget::TrackPan(track),
        (strip.pan.unwrap_or(0.0), shape(strip.pan_linear)),
        changes(&strip.pan_changes, &pan),
        master_bars.len(),
    ));
    lanes
}

/// The ids of the effects under `node` (empty slots have none), in signal order.
fn effect_ids(node: Node) -> Vec<String> {
    node.descendants()
        .filter(|e| e.has_tag_name("Effect"))
        .filter_map(|e| e.attribute("id"))
        .map(str::to_string)
        .collect()
}

/// A track's `<RSE>` in Guitar Pro 6: sound bank, pickups and the first effect chain. `None`
/// for Guitar Pro 7's `<RSE>`, which only holds the mixer channel.
fn read_gp6_sound(rse: Node) -> Result<Option<GpSound>> {
    let Some(bank) = child_text(rse, "Bank") else {
        return Ok(None);
    };
    let mut pickups = Vec::new();
    if let Some(node) = child_named(rse, "Pickups") {
        for pickup in elements(node).filter(|p| p.has_tag_name("Pickup")) {
            pickups.extend(parse_attr::<i64>(pickup, "id")?);
        }
    }
    let chain = child_named(rse, "EffectChains")
        .and_then(|chains| elements(chains).find(|c| c.has_tag_name("EffectChain")));
    Ok(Some(GpSound {
        soundbank: bank.to_string(),
        name: chain
            .and_then(|c| child_text(c, "Name"))
            .unwrap_or_default()
            .to_string(),
        category: String::new(),
        pickup_setting: sound::setting_from_gp6(&pickups),
        effects: chain.map(effect_ids).unwrap_or_default(),
        mixer_volume: None,
        mixer_pan: None,
    }))
}

/// A chord of a `ChordCollection` (name only) or a `DiagramCollection` (name and fretboard).
/// Frets are given relative to `baseFret`, string 0 being the lowest; a string without an
/// entry is not played. Two positions of one finger on the same fret are a barre.
fn read_chord_item(item: Node) -> Result<Chord> {
    let mut chord = Chord {
        id: Id {
            origin: 0,
            counter: 0,
        },
        name: item.attribute("name").unwrap_or_default().to_string(),
        diagram: ChordDiagram::default(),
        show_diagram: false,
    };
    let Some(diagram) = child_named(item, "Diagram") else {
        return Ok(chord);
    };
    let strings: usize = parse_attr(diagram, "stringCount")?.unwrap_or(6);
    let base: u8 = parse_attr(diagram, "baseFret")?.unwrap_or(0);
    let absolute = |fret: u32| -> u8 {
        if fret == 0 {
            0
        } else {
            u8::try_from(u32::from(base) + fret).unwrap_or(u8::MAX)
        }
    };
    let strings = strings.min(16);
    let mut frets = vec![None; strings];
    for fret in elements(diagram).filter(|f| f.has_tag_name("Fret")) {
        let string: usize = parse_attr(fret, "string")?.unwrap_or(usize::MAX);
        let value: u32 = parse_attr(fret, "fret")?.unwrap_or(0);
        if let Some(slot) = frets.get_mut(string) {
            *slot = Some(absolute(value));
        }
    }
    let mut fingers = vec![None; strings];
    let mut barres: Vec<u8> = Vec::new();
    let mut seen: Vec<(Finger, u8)> = Vec::new();
    if let Some(fingering) = child_named(diagram, "Fingering") {
        for position in elements(fingering).filter(|p| p.has_tag_name("Position")) {
            let finger = match position.attribute("finger") {
                Some("Thumb") => Finger::Thumb,
                Some("Index") => Finger::Index,
                Some("Middle") => Finger::Middle,
                Some("Ring") => Finger::Ring,
                Some("Pinky") => Finger::Pinky,
                _ => continue,
            };
            let string: usize = parse_attr(position, "string")?.unwrap_or(usize::MAX);
            let fret = absolute(parse_attr(position, "fret")?.unwrap_or(0));
            if let Some(slot) = fingers.get_mut(string) {
                *slot = Some(finger);
            }
            if seen.contains(&(finger, fret)) {
                if !barres.contains(&fret) {
                    barres.push(fret);
                }
            } else {
                seen.push((finger, fret));
            }
        }
    }
    if fingers.iter().all(Option::is_none) {
        fingers.clear();
    }
    chord.diagram = ChordDiagram {
        first_fret: base.saturating_add(1),
        frets,
        fingers,
        barres,
    };
    let shown = diagram
        .children()
        .filter(|p| p.has_tag_name("Property"))
        .find(|p| p.attribute("name") == Some("ShowDiagram"))
        .is_none_or(|p| p.attribute("value") == Some("true"));
    chord.show_diagram = shown && chord.diagram.has_shape();
    Ok(chord)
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

/// The drum pieces of a kit: all articulations of all elements, in file order. Notes refer to
/// them by index (`<InstrumentArticulation>`).
fn read_drum_pieces(elements_node: Node) -> Result<Vec<DrumPiece>> {
    let mut pieces = Vec::new();
    for element in elements(elements_node) {
        let Some(articulations) = child_named(element, "Articulations") else {
            continue;
        };
        for articulation in elements(articulations) {
            pieces.push(DrumPiece {
                name: child_text(articulation, "Name")
                    .unwrap_or_default()
                    .to_string(),
                staff_line: parse(child_text(articulation, "StaffLine").unwrap_or("0"))?,
                midi_note: parse(child_text(articulation, "OutputMidiNumber").unwrap_or("0"))?,
            });
        }
    }
    Ok(pieces)
}

fn harmonic(note: &mut NoteTemplate) -> &mut Harmonic {
    note.effects.harmonic.get_or_insert_with(|| Harmonic {
        kind: String::new(),
        fret: 0.0,
    })
}

fn bend(note: &mut NoteTemplate) -> &mut Bend {
    note.effects.bend.get_or_insert_with(Bend::default)
}

/// Guitar Pro 6's whammy bar: one beat property per point value and offset, in the units of
/// Guitar Pro 7's `<Whammy>` attributes. Missing points follow alphaTab's reading: the origin
/// at 0, the destination at the end, and the middle only when it has a value.
#[derive(Default)]
struct Gp6Whammy {
    enabled: bool,
    origin: (Option<f32>, Option<f32>),
    middle_value: Option<f32>,
    middle_offsets: (Option<f32>, Option<f32>),
    destination: (Option<f32>, Option<f32>),
}

impl Gp6Whammy {
    /// Reads one `WhammyBar…` property; `false` if the name is not one of them.
    fn read(&mut self, name: &str, property: Node) -> Result<bool> {
        let float = || parse::<f32>(child_text(property, "Float").unwrap_or("0"));
        match name {
            "WhammyBar" => self.enabled = true,
            // Guitar Pro 6 doesn't say what it means; alphaTab ignores it too.
            "WhammyBarExtend" => {}
            "WhammyBarOriginOffset" => self.origin.0 = Some(float()?),
            "WhammyBarOriginValue" => self.origin.1 = Some(float()?),
            "WhammyBarMiddleValue" => self.middle_value = Some(float()?),
            "WhammyBarMiddleOffset1" => self.middle_offsets.0 = Some(float()?),
            "WhammyBarMiddleOffset2" => self.middle_offsets.1 = Some(float()?),
            "WhammyBarDestinationOffset" => self.destination.0 = Some(float()?),
            "WhammyBarDestinationValue" => self.destination.1 = Some(float()?),
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn bend(&self) -> Option<Bend> {
        if !self.enabled {
            return None;
        }
        let point = |(offset, value): (Option<f32>, Option<f32>), at: f32| {
            (offset.unwrap_or(at), value.unwrap_or(0.0))
        };
        let (middle1, middle2) = match self.middle_value.filter(|&v| v != 0.0) {
            None => ((0.0, 0.0), (0.0, 0.0)),
            Some(value) => {
                let (first, second) = self.middle_offsets;
                let first = first.or(second).unwrap_or(50.0);
                ((first, value), (second.unwrap_or(first), value))
            }
        };
        Some(Bend {
            origin: point(self.origin, 0.0),
            middle1,
            middle2,
            destination: point(self.destination, 100.0),
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Value parsers
// ---------------------------------------------------------------------------------------------

fn parse_note_value(text: &str) -> Result<NoteValue> {
    Ok(match text {
        "Long" => NoteValue::Long,
        "DoubleWhole" => NoteValue::DoubleWhole,
        "Whole" => NoteValue::Whole,
        "Half" => NoteValue::Half,
        "Quarter" => NoteValue::Quarter,
        "Eighth" => NoteValue::Eighth,
        "16th" => NoteValue::Sixteenth,
        "32nd" => NoteValue::ThirtySecond,
        "64th" => NoteValue::SixtyFourth,
        "128th" => NoteValue::OneHundredTwentyEighth,
        "256th" => NoteValue::TwoHundredFiftySixth,
        other => return Err(format_error(format!("unknown note value \"{other}\""))),
    })
}

fn parse_time_signature(text: &str) -> Result<TimeSignature> {
    let (numerator, denominator) = text
        .split_once('/')
        .ok_or_else(|| format_error(format!("bad time signature \"{text}\"")))?;
    let signature = TimeSignature {
        numerator: parse(numerator.trim())?,
        denominator: parse(denominator.trim())?,
    };
    if signature.numerator == 0 || signature.denominator == 0 {
        return Err(format_error(format!("bad time signature \"{text}\"")));
    }
    Ok(signature)
}

/// A stroke direction as Guitar Pro writes it.
fn direction(text: &str) -> Option<StrokeDirection> {
    match text.trim() {
        "Down" => Some(StrokeDirection::Down),
        "Up" => Some(StrokeDirection::Up),
        _ => None,
    }
}

fn parse_dynamic(text: &str) -> Option<Dynamic> {
    Some(match text {
        "PPP" => Dynamic::PPP,
        "PP" => Dynamic::PP,
        "P" => Dynamic::P,
        "MP" => Dynamic::MP,
        "MF" => Dynamic::MF,
        "F" => Dynamic::F,
        "FF" => Dynamic::FF,
        "FFF" => Dynamic::FFF,
        _ => return None,
    })
}

fn parse_triplet_feel(text: &str) -> Option<TripletFeel> {
    Some(match text {
        "NoTripletFeel" => TripletFeel::None,
        "Triplet8th" => TripletFeel::Triplet8th,
        "Triplet16th" => TripletFeel::Triplet16th,
        "Dotted8th" => TripletFeel::Dotted8th,
        "Dotted16th" => TripletFeel::Dotted16th,
        "Scottish8th" => TripletFeel::Scottish8th,
        "Scottish16th" => TripletFeel::Scottish16th,
        _ => return None,
    })
}

fn parse_target(text: &str) -> Option<DirectionTarget> {
    Some(match text {
        "Coda" => DirectionTarget::Coda,
        "DoubleCoda" => DirectionTarget::DoubleCoda,
        "Segno" => DirectionTarget::Segno,
        "SegnoSegno" => DirectionTarget::SegnoSegno,
        "Fine" => DirectionTarget::Fine,
        _ => return None,
    })
}

/// Guitar Pro writes "DaSegno…" for what musicians call "Dal Segno".
fn parse_jump(text: &str) -> Option<DirectionJump> {
    Some(match text {
        "DaCapo" => DirectionJump::DaCapo,
        "DaCapoAlCoda" => DirectionJump::DaCapoAlCoda,
        "DaCapoAlDoubleCoda" => DirectionJump::DaCapoAlDoubleCoda,
        "DaCapoAlFine" => DirectionJump::DaCapoAlFine,
        "DaSegno" => DirectionJump::DalSegno,
        "DaSegnoAlCoda" => DirectionJump::DalSegnoAlCoda,
        "DaSegnoAlDoubleCoda" => DirectionJump::DalSegnoAlDoubleCoda,
        "DaSegnoAlFine" => DirectionJump::DalSegnoAlFine,
        "DaSegnoSegno" => DirectionJump::DalSegnoSegno,
        "DaSegnoSegnoAlCoda" => DirectionJump::DalSegnoSegnoAlCoda,
        "DaSegnoSegnoAlDoubleCoda" => DirectionJump::DalSegnoSegnoAlDoubleCoda,
        "DaSegnoSegnoAlFine" => DirectionJump::DalSegnoSegnoAlFine,
        "DaCoda" => DirectionJump::DaCoda,
        "DaDoubleCoda" => DirectionJump::DaDoubleCoda,
        _ => return None,
    })
}

/// MIDI pitch from `<Pitch><Step>C</Step><Accidental/><Octave>3</Octave></Pitch>`.
/// Guitar Pro numbers octaves so that MIDI = 12 × octave + pitch class (C3 = 36), checked
/// against the `<Midi>` property of the benchmark file.
fn pitch_to_midi(pitch: Node) -> Option<u8> {
    let class: i32 = match child_text(pitch, "Step")? {
        "C" => 0,
        "D" => 2,
        "E" => 4,
        "F" => 5,
        "G" => 7,
        "A" => 9,
        "B" => 11,
        _ => return None,
    };
    let accidental = match child_text(pitch, "Accidental").unwrap_or_default() {
        "" => 0,
        "#" => 1,
        "b" => -1,
        "##" | "x" => 2,
        "bb" => -2,
        _ => return None,
    };
    let octave: i32 = child_text(pitch, "Octave")?.parse().ok()?;
    u8::try_from(12 * octave + class + accidental)
        .ok()
        .filter(|&m| m <= 127)
}

// ---------------------------------------------------------------------------------------------
// XML helpers
// ---------------------------------------------------------------------------------------------

fn elements<'a, 'input>(node: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(|n| n.is_element())
}

fn child_named<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    elements(node).find(|c| c.has_tag_name(name))
}

/// Trimmed text of an element (CDATA included); empty if it has none.
fn text<'a>(node: Node<'a, '_>) -> &'a str {
    node.text().unwrap_or_default().trim()
}

fn child_text<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    child_named(node, name).map(text)
}

fn gpif_id(node: Node) -> Result<i64> {
    let id = node
        .attribute("id")
        .ok_or_else(|| format_error(format!("a <{}> has no id", node.tag_name().name())))?;
    parse(id)
}

fn parse<T: FromStr>(text: &str) -> Result<T> {
    text.trim().parse().map_err(|_| bad_number(text))
}

fn parse_attr<T: FromStr>(node: Node, name: &str) -> Result<Option<T>> {
    node.attribute(name).map(parse).transpose()
}

/// A whitespace-separated list of integers, as GPIF uses for references.
fn id_list(text: &str) -> Result<Vec<i64>> {
    text.split_whitespace().map(parse).collect()
}

fn format_error(message: String) -> Error {
    Error::Format(message)
}

fn bad_number(text: &str) -> Error {
    format_error(format!("\"{text}\" is not a valid number here"))
}

fn missing(from: &str, from_id: i64, what: &str, id: i64) -> Error {
    if from_id >= 0 {
        format_error(format!(
            "{from} {from_id} refers to {what} {id}, which doesn't exist"
        ))
    } else {
        format_error(format!(
            "a {from} refers to {what} {id}, which doesn't exist"
        ))
    }
}
