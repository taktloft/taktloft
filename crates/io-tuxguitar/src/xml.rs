// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! TuxGuitar's format 2: a ZIP archive with `version.txt` and the song in `content.xml`. Bars
//! leave out what didn't change, except for a few elements.

use std::io::{Cursor, Read};
use std::str::FromStr;

use roxmltree::{Document, Node, ParsingOptions};
use timing::Rational;

use crate::song::{
    Beat, Channel, Chord, Clef, DEFAULT_VELOCITY, Duration, Effects, Feel, GraceNote, HarmonicKind,
    Header, Measure, Note, Song, Tempo, Track, Transition, Voice,
};
use crate::{Error, Result, damaged};

const VERSION_FILE: &str = "version.txt";
const VERSION_PREFIX: &str = "TuxGuitar_file_format";
const CONTENT_FILE: &str = "content.xml";

/// Upper limits for the unpacked song and for its elements and texts: a guard against archives
/// that unpack to gigabytes, or to millions of empty elements. A song with 200,000 notes has at
/// most 3 million.
const MAX_CONTENT_BYTES: u64 = 128 * 1024 * 1024;
const MAX_NODES: u32 = 4_000_000;

/// The unit of `<preciseStart>`: so many in a whole note.
const WHOLE: i64 = 11_531_520;

fn entry(file: &[u8], name: &str, limit: u64) -> Option<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(file)).ok()?;
    let entry = archive.by_name(name).ok()?;
    let mut text = String::new();
    entry.take(limit + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= limit).then_some(text)
}

/// The version of a TuxGuitar 2 file, e.g. "2.0".
pub(crate) fn version(file: &[u8]) -> Option<String> {
    if !file.starts_with(b"PK") {
        return None;
    }
    let text = entry(file, VERSION_FILE, 1024)?;
    Some(text.trim().strip_prefix(VERSION_PREFIX)?.trim().to_string())
}

pub(crate) fn read(file: &[u8], version: &str) -> Result<Song> {
    // TuxGuitar reads newer minor versions too, without what they added.
    if version.split('.').next() != Some("2") {
        return Err(Error::Version(version.to_string()));
    }
    let content = entry(file, CONTENT_FILE, MAX_CONTENT_BYTES)
        .ok_or_else(|| damaged(format!("{CONTENT_FILE} is missing or can't be unpacked")))?;
    read_content(&content)
}

pub(crate) fn read_content(content: &str) -> Result<Song> {
    let options = ParsingOptions {
        nodes_limit: MAX_NODES,
        ..ParsingOptions::default()
    };
    let document =
        Document::parse_with_options(content, options).map_err(|e| damaged(e.to_string()))?;
    let song = child(document.root_element(), "TGSong").ok_or_else(|| damaged("no song in it"))?;
    read_song(song)
}

fn children<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |n| n.has_tag_name(name))
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> Option<Node<'a, 'i>> {
    children(node, name).next()
}

fn text(node: Node, name: &'static str) -> String {
    let text = child(node, name).and_then(|n| n.text());
    text.unwrap_or_default().to_string()
}

fn parse<T: FromStr>(text: &str) -> Result<T> {
    let number = text.trim().parse();
    number.map_err(|_| damaged(format!("\"{text}\" is not a valid number here")))
}

fn number<T: FromStr>(node: Node) -> Result<T> {
    parse(node.text().unwrap_or_default())
}

/// The number in a child element, if there is one.
fn child_number(node: Node, name: &'static str) -> Result<Option<i32>> {
    child(node, name).map(number).transpose()
}

/// The number in an attribute; `default` without it.
fn attribute(node: Node, name: &str, default: i32) -> Result<i32> {
    node.attribute(name).map_or(Ok(default), parse)
}

fn is_true(node: Node, name: &str) -> bool {
    node.attribute(name) == Some("true")
}

fn read_song(node: Node) -> Result<Song> {
    let mut song = Song {
        name: text(node, "name"),
        artist: text(node, "artist"),
        album: text(node, "album"),
        author: text(node, "author"),
        date: text(node, "date"),
        copyright: text(node, "copyright"),
        writer: text(node, "writer"),
        transcriber: text(node, "transcriber"),
        comments: text(node, "comments"),
        ..Song::default()
    };
    for node in children(node, "TGChannel") {
        song.channels.push(Channel {
            id: child_number(node, "id")?.unwrap_or(0),
            bank: child_number(node, "bank")?.unwrap_or(0),
            program: child_number(node, "program")?.unwrap_or(0),
            volume: child_number(node, "volume")?.unwrap_or(127),
            balance: child_number(node, "balance")?.unwrap_or(64),
            effects: ["chorus", "reverb", "phaser", "tremolo"]
                .into_iter()
                .map(|name| child_number(node, name))
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .any(|value| value.unwrap_or(0) != 0),
        });
    }
    let mut last = Header::default();
    for node in children(node, "TGMeasureHeader") {
        last = read_header(node, &last)?;
        song.headers.push(last.clone());
    }
    for node in children(node, "TGTrack") {
        song.tracks.push(read_track(node)?);
    }
    Ok(song)
}

fn read_header(node: Node, last: &Header) -> Result<Header> {
    let mut header = Header {
        numerator: last.numerator,
        denominator: last.denominator,
        tempo: last.tempo,
        ..Header::default()
    };
    if let Some(time) = child(node, "timeSignature") {
        header.numerator = attribute(time, "numerator", 4)?;
        header.denominator = attribute(time, "denominator", 4)?;
    }
    if let Some(tempo) = child(node, "tempo") {
        header.tempo = Tempo {
            value: number(tempo)?,
            base: attribute(tempo, "base", 4)?,
            dotted: is_true(tempo, "dotted"),
        };
    }
    header.repeat_open = child(node, "repeatOpen").is_some();
    header.repeat_close = child_number(node, "repeatClose")?.unwrap_or(0);
    if let Some(endings) = child(node, "repeatAlternative") {
        for ending in children(endings, "alternative") {
            if let 1..=8 = number::<i32>(ending)? {
                header.endings |= 1 << (number::<u32>(ending)? - 1);
            }
        }
    }
    header.marker = child(node, "marker").map(|m| m.text().unwrap_or_default().to_string());
    header.feel = match text(node, "tripletFeel").as_str() {
        "eighth" => Feel::Eighth,
        "sixteenth" => Feel::Sixteenth,
        _ => Feel::None,
    };
    Ok(header)
}

fn read_track(node: Node) -> Result<Track> {
    let mut track = Track {
        name: text(node, "name"),
        channel: child_number(node, "channelId")?.unwrap_or(0),
        offset: child_number(node, "offset")?.unwrap_or(0),
        solo: text(node, "soloMute") == "solo",
        mute: text(node, "soloMute") == "mute",
        ..Track::default()
    };
    if let Some(color) = child(node, "color") {
        let part = |name| Ok(attribute(color, name, 0)?.clamp(0, 255) as u8);
        track.color = [part("R")?, part("G")?, part("B")?];
    }
    for string in children(node, "TGString") {
        track.strings.push(number(string)?);
    }
    if let Some(lyrics) = child(node, "TGLyric") {
        let text = lyrics.text().unwrap_or_default().to_string();
        track.lyrics = Some((attribute(lyrics, "from", 1)?, text));
    }
    let (mut clef, mut key) = (Clef::Treble, 0);
    for node in children(node, "TGMeasure") {
        if let Some(node) = child(node, "clef") {
            clef = match node.text() {
                Some("bass") => Clef::Bass,
                Some("tenor") => Clef::Tenor,
                Some("alto") => Clef::Alto,
                _ => Clef::Treble,
            };
        }
        key = child_number(node, "keySignature")?.unwrap_or(key);
        let beats = children(node, "TGBeat").map(read_beat);
        track.measures.push(Measure {
            clef,
            key,
            beats: beats.collect::<Result<_>>()?,
        });
    }
    Ok(track)
}

fn read_beat(node: Node) -> Result<Beat> {
    let mut beat = Beat::default();
    if let Some(start) = child(node, "preciseStart") {
        // The song starts at one quarter.
        let start = number::<i64>(start)?
            .checked_sub(WHOLE / 4)
            .filter(|start| (0..1 << 48).contains(start))
            .ok_or_else(|| damaged("a beat outside of the song"))?;
        beat.start = Some(Rational::new(start, WHOLE));
    }
    if let Some(stroke) = child(node, "stroke") {
        let value = attribute(stroke, "value", 0)?;
        beat.stroke = match stroke.attribute("direction") {
            Some("up") => Some((true, value)),
            Some("down") => Some((false, value)),
            _ => None,
        };
    }
    beat.pick_up = match text(node, "pickStroke").as_str() {
        "up" => Some(true),
        "down" => Some(false),
        _ => None,
    };
    if let Some(chord) = child(node, "chord") {
        let frets = children(chord, "string").map(|string| match string.text() {
            None | Some("") => Ok(-1),
            Some(fret) => parse(fret),
        });
        beat.chord = Some(Chord {
            name: text(chord, "name"),
            first_fret: child_number(chord, "firstFret")?.unwrap_or(1),
            frets: frets.collect::<Result<_>>()?,
        });
    }
    beat.text = text(node, "text");
    for voice in children(node, "voice") {
        beat.voices.push(read_voice(voice)?);
    }
    Ok(beat)
}

fn read_voice(node: Node) -> Result<Option<Voice>> {
    let mut voice = Voice::default();
    if let Some(duration) = child(node, "duration") {
        voice.duration = Duration {
            value: attribute(duration, "value", 4)?,
            dots: match duration.attribute("dotted") {
                Some("dotted") => 1,
                Some("doubleDotted") => 2,
                _ => 0,
            },
            division: match child(duration, "divisionType") {
                Some(d) => (attribute(d, "enters", 1)?, attribute(d, "times", 1)?),
                None => (1, 1),
            },
        };
    }
    let mut velocity = DEFAULT_VELOCITY;
    for note in children(node, "note") {
        velocity = attribute(note, "velocity", velocity)?;
        voice.notes.push(Note {
            fret: attribute(note, "value", 0)?,
            string: attribute(note, "string", 0)?,
            tied: is_true(note, "tiedNote"),
            velocity,
            effects: read_effects(note)?,
        });
    }
    // A voice without notes is there (a rest) only if it says so.
    let empty = match node.attribute("empty") {
        Some(empty) => empty == "true",
        None => voice.notes.is_empty(),
    };
    Ok((!empty).then_some(voice))
}

fn read_effects(note: Node) -> Result<Effects> {
    let has = |name| child(note, name).is_some();
    let mut effects = Effects {
        vibrato: has("vibrato"),
        dead: has("deadNote"),
        slide: has("slide"),
        hammer: has("hammer"),
        ghost: has("ghostNote"),
        accent: has("accentuatedNote"),
        heavy_accent: has("heavyAccentuatedNote"),
        palm_mute: has("palmMute"),
        staccato: has("staccato"),
        tapping: has("tapping"),
        slapping: has("slapping"),
        popping: has("popping"),
        fade_in: has("fadeIn"),
        let_ring: has("letRing"),
        ..Effects::default()
    };
    effects.bend = child(note, "bend").map(points).transpose()?;
    effects.tremolo_bar = child(note, "tremoloBar").map(points).transpose()?;
    if let Some(harmonic) = child(note, "harmonic") {
        let kind = match harmonic.attribute("type") {
            Some("N.H") => Some(HarmonicKind::Natural),
            Some("A.H") => Some(HarmonicKind::Artificial),
            Some("T.H") => Some(HarmonicKind::Tapped),
            Some("P.H") => Some(HarmonicKind::Pinch),
            Some("S.H") => Some(HarmonicKind::Semi),
            _ => None,
        };
        let data = attribute(harmonic, "data", 0)?;
        effects.harmonic = kind.map(|kind| (kind, data));
    }
    if let Some(grace) = child(note, "grace") {
        effects.grace = Some(GraceNote {
            fret: attribute(grace, "fret", 0)?,
            duration: attribute(grace, "duration", 64)?,
            transition: match grace.attribute("transition") {
                Some("slide") => Transition::Slide,
                Some("bend") => Transition::Bend,
                Some("hammer") => Transition::Hammer,
                _ => Transition::None,
            },
            on_beat: is_true(grace, "onBeat"),
            dead: is_true(grace, "dead"),
        });
    }
    if let Some(trill) = child(note, "trill") {
        effects.trill = Some(attribute(trill, "fret", 0)?);
    }
    if let Some(picking) = child(note, "tremoloPicking") {
        effects.tremolo_picking = Some(attribute(picking, "duration", 0)?);
    }
    Ok(effects)
}

fn points(node: Node) -> Result<Vec<(i32, i32)>> {
    let point = |p| Ok((attribute(p, "position", 0)?, attribute(p, "value", 0)?));
    children(node, "point").map(point).collect()
}
