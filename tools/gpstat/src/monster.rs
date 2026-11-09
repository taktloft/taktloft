// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The monster benchmark file (plan §6, finding 4): every track of a Guitar Pro file copied
//! `tracks` times and the song's bars repeated `bars` times. From the benchmark song (7
//! tracks, 363 bars) the defaults give 28 tracks, 726 bars and about 200,000 notes.
//!
//! The file is written the way Guitar Pro itself would store such a song: bars and voices are
//! new objects, while the beats and notes are shared with the originals, because Guitar Pro
//! stores identical beats and notes only once. So the importer has to expand eight times as
//! many references, which is the work the monster is meant to measure.
//!
//! The generator edits the GPIF text directly: it copies the original XML of each element and
//! changes only IDs and references, so everything it doesn't know about survives unchanged.
//!
//! Limits: the copies are identical to the originals. A layout cache keyed by bar content
//! (plan §11) would find every copy in its cache, so layout benchmarks on the monster must
//! also be run with that cache off. Guitar Pro's view caches (`Content/ScoreViews`) are left
//! out because they describe the original song.

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::ops::Range;

use anyhow::{Context, Result, anyhow, bail};
use roxmltree::{Document, Node};
use zip::write::SimpleFileOptions;

const PART_CONFIGURATION: &str = "Content/PartConfiguration";
const SCORE_VIEWS: &str = "Content/ScoreViews/";

/// Builds the monster from the bytes of a `.gp` file and returns the bytes of the new file.
pub fn make_monster(file: &[u8], tracks: usize, bars: usize) -> Result<Vec<u8>> {
    let xml = io_gp::read_score_xml(file)?;
    let monster_xml = multiply_gpif(&xml, tracks, bars)?;

    let mut input = zip::ZipArchive::new(Cursor::new(file))?;
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for index in 0..input.len() {
        let mut entry = input.by_index(index)?;
        let name = entry.name()?.to_string();
        if name.starts_with(SCORE_VIEWS) {
            continue;
        }
        if name == io_gp::SCORE_PATH {
            output.start_file(name, options)?;
            output.write_all(monster_xml.as_bytes())?;
        } else if name == PART_CONFIGURATION {
            let mut data = Vec::new();
            entry.read_to_end(&mut data)?;
            // Leave the file out if its layout isn't the one we know; Guitar Pro then shows
            // its defaults.
            if let Some(data) = multiply_part_configuration(&data, tracks) {
                output.start_file(name, options)?;
                output.write_all(&data)?;
            }
        } else {
            output.raw_copy_file(entry)?;
        }
    }
    Ok(output.finish()?.into_inner())
}

/// Copies tracks and bars in the GPIF XML.
fn multiply_gpif(xml: &str, track_factor: usize, bar_factor: usize) -> Result<String> {
    let doc = Document::parse(xml)?;
    let root = doc.root_element();
    let master_track = child(root, "MasterTrack")?;
    let tracks_node = child(root, "Tracks")?;
    let master_bars_node = child(root, "MasterBars")?;
    let bars_node = child(root, "Bars")?;
    let voices_node = child(root, "Voices")?;

    let tracks: Vec<Node> = elements(tracks_node).collect();
    let master_bars: Vec<Node> = elements(master_bars_node).collect();
    let bar_nodes = by_id(bars_node)?;
    let voice_nodes = by_id(voices_node)?;
    let master_bar_count = master_bars.len() as i64;

    // Track copy k gets the ID (original ID + k × stride).
    let track_ids = tracks
        .iter()
        .map(|t| id_of(*t))
        .collect::<Result<Vec<_>>>()?;
    let track_stride = track_ids.iter().max().copied().unwrap_or(0) + 1;
    let mut next_bar = bar_nodes.keys().max().copied().unwrap_or(0) + 1;
    let mut next_voice = voice_nodes.keys().max().copied().unwrap_or(0) + 1;
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();

    // 1. The master track's list of tracks, in the order: originals, first copies, …
    let track_list = child(master_track, "Tracks")?;
    let order = id_list(text(track_list))?;
    let new_order: Vec<i64> = (0..track_factor as i64)
        .flat_map(|copy| order.iter().map(move |&id| id + copy * track_stride))
        .collect();
    edits.push((
        track_list.range(),
        format!("<Tracks>{}</Tracks>", join(&new_order)),
    ));

    // 2. The track copies, after the last track.
    let mut track_copies = String::new();
    for copy in 1..track_factor as i64 {
        for track in &tracks {
            let id = id_of(*track)?;
            let copied = replace_id(&xml[track.range()], id, id + copy * track_stride);
            track_copies.push('\n');
            track_copies.push_str(&add_name_suffix(&copied, copy + 1));
        }
    }
    let after_tracks = tracks.last().context("the file has no tracks")?.range().end;
    edits.push((after_tracks..after_tracks, track_copies));

    // 3. The master bars, repeated; each new (master bar, track copy) gets copies of the
    //    original bars and voices with new IDs.
    let mut new_master_bars = String::from("<MasterBars>");
    let mut new_bars = String::new();
    let mut new_voices = String::new();
    for pass in 0..bar_factor {
        for master_bar in &master_bars {
            let bar_list = child(*master_bar, "Bars")?;
            let original_bars = id_list(text(bar_list))?;
            let mut bar_ids = Vec::new();
            for copy in 0..track_factor {
                for &bar_id in &original_bars {
                    if (pass == 0 && copy == 0) || bar_id < 0 {
                        bar_ids.push(bar_id);
                        continue;
                    }
                    let bar = *bar_nodes
                        .get(&bar_id)
                        .ok_or_else(|| anyhow!("bar {bar_id} doesn't exist"))?;
                    let voice_list = child(bar, "Voices")?;
                    let mut voice_ids = Vec::new();
                    for voice_id in id_list(text(voice_list))? {
                        if voice_id < 0 {
                            voice_ids.push(voice_id);
                            continue;
                        }
                        let voice = voice_nodes
                            .get(&voice_id)
                            .ok_or_else(|| anyhow!("voice {voice_id} doesn't exist"))?;
                        new_voices.push('\n');
                        new_voices.push_str(&replace_id(&xml[voice.range()], voice_id, next_voice));
                        voice_ids.push(next_voice);
                        next_voice += 1;
                    }
                    let bar_xml = replace_child(
                        xml,
                        bar,
                        voice_list,
                        &format!("<Voices>{}</Voices>", join(&voice_ids)),
                    );
                    new_bars.push('\n');
                    new_bars.push_str(&replace_id(&bar_xml, bar_id, next_bar));
                    bar_ids.push(next_bar);
                    next_bar += 1;
                }
            }
            new_master_bars.push('\n');
            new_master_bars.push_str(&replace_child(
                xml,
                *master_bar,
                bar_list,
                &format!("<Bars>{}</Bars>", join(&bar_ids)),
            ));
        }
    }
    new_master_bars.push_str("\n</MasterBars>");
    edits.push((master_bars_node.range(), new_master_bars));
    let after_bars = elements(bars_node)
        .last()
        .context("the file has no bars")?
        .range()
        .end;
    edits.push((after_bars..after_bars, new_bars));
    let after_voices = elements(voices_node)
        .last()
        .context("the file has no voices")?
        .range()
        .end;
    edits.push((after_voices..after_voices, new_voices));

    // 4. Tempo changes, repeated with the bars.
    if let Ok(automations) = child(master_track, "Automations") {
        let mut copies = String::new();
        for pass in 1..bar_factor as i64 {
            for automation in elements(automations) {
                let bar = child(automation, "Bar")?;
                let index: i64 = text(bar).parse()?;
                copies.push('\n');
                copies.push_str(&replace_child(
                    xml,
                    automation,
                    bar,
                    &format!("<Bar>{}</Bar>", index + pass * master_bar_count),
                ));
            }
        }
        if let Some(last) = elements(automations).last() {
            edits.push((last.range().end..last.range().end, copies));
        }
    }

    apply_edits(xml, edits)
}

/// Applies non-overlapping edits (range of the original text → replacement).
fn apply_edits(xml: &str, mut edits: Vec<(Range<usize>, String)>) -> Result<String> {
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let extra: usize = edits.iter().map(|(_, text)| text.len()).sum();
    let mut out = String::with_capacity(xml.len() + extra);
    let mut position = 0;
    for (range, replacement) in edits {
        if range.start < position {
            bail!("internal error: overlapping edits");
        }
        out.push_str(&xml[position..range.start]);
        out.push_str(&replacement);
        position = range.end;
    }
    out.push_str(&xml[position..]);
    Ok(out)
}

/// The element's XML with one child element replaced.
fn replace_child(xml: &str, element: Node, child: Node, replacement: &str) -> String {
    let outer = element.range();
    let inner = child.range();
    format!(
        "{}{replacement}{}",
        &xml[outer.start..inner.start],
        &xml[inner.end..outer.end]
    )
}

/// Changes the element's own `id="…"` attribute (the first one in its text).
fn replace_id(element_xml: &str, old: i64, new: i64) -> String {
    element_xml.replacen(&format!("id=\"{old}\""), &format!("id=\"{new}\""), 1)
}

/// Appends " (n)" to a track's `<Name>` so the copies can be told apart.
fn add_name_suffix(track_xml: &str, n: i64) -> String {
    const START: &str = "<Name><![CDATA[";
    let Some(start) = track_xml.find(START) else {
        return track_xml.to_string();
    };
    let Some(end) = track_xml[start..].find("]]>") else {
        return track_xml.to_string();
    };
    let at = start + end;
    format!("{} ({n}){}", &track_xml[..at], &track_xml[at..])
}

/// Guitar Pro's `PartConfiguration`: which notation each track shows. Layout (from alphaTab's
/// reader, see knowledge/gp-file-format.md): a big-endian u32 count of score views; per view a
/// bool byte (multi-rest), a u32 count of tracks and one flag byte per track; then a u32 (the
/// active view). Guitar Pro writes one view of all tracks followed by one view per track.
/// Returns `None` if the data doesn't have that shape.
fn multiply_part_configuration(data: &[u8], factor: usize) -> Option<Vec<u8>> {
    let mut reader = data;
    let view_count = read_u32(&mut reader)? as usize;
    let mut views = Vec::with_capacity(view_count);
    for _ in 0..view_count {
        let multi_rest = read_u8(&mut reader)?;
        let count = read_u32(&mut reader)? as usize;
        if reader.len() < count {
            return None;
        }
        let (flags, rest) = reader.split_at(count);
        reader = rest;
        views.push((multi_rest, flags.to_vec()));
    }
    let active_view = read_u32(&mut reader)?;
    let track_count = views.first()?.1.len();
    if !reader.is_empty()
        || views.len() != track_count + 1
        || views[1..].iter().any(|(_, flags)| flags.len() != 1)
    {
        return None;
    }

    let (all_multi_rest, all_flags) = &views[0];
    let mut out = Vec::new();
    out.extend_from_slice(&((track_count * factor + 1) as u32).to_be_bytes());
    out.push(*all_multi_rest);
    out.extend_from_slice(&((track_count * factor) as u32).to_be_bytes());
    for _ in 0..factor {
        out.extend_from_slice(all_flags);
    }
    for _ in 0..factor {
        for (multi_rest, flags) in &views[1..] {
            out.push(*multi_rest);
            out.extend_from_slice(&1u32.to_be_bytes());
            out.extend_from_slice(flags);
        }
    }
    out.extend_from_slice(&active_view.to_be_bytes());
    Some(out)
}

fn read_u8(reader: &mut &[u8]) -> Option<u8> {
    let (&byte, rest) = reader.split_first()?;
    *reader = rest;
    Some(byte)
}

fn read_u32(reader: &mut &[u8]) -> Option<u32> {
    if reader.len() < 4 {
        return None;
    }
    let (bytes, rest) = reader.split_at(4);
    *reader = rest;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

// ---- XML helpers ----------------------------------------------------------------------------

fn elements<'a, 'input>(node: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(|n| n.is_element())
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Result<Node<'a, 'input>> {
    elements(node)
        .find(|c| c.has_tag_name(name))
        .ok_or_else(|| anyhow!("<{}> has no <{name}>", node.tag_name().name()))
}

fn text<'a>(node: Node<'a, '_>) -> &'a str {
    node.text().unwrap_or_default()
}

fn id_of(node: Node) -> Result<i64> {
    let id = node
        .attribute("id")
        .ok_or_else(|| anyhow!("a <{}> has no id", node.tag_name().name()))?;
    Ok(id.parse()?)
}

fn by_id<'a, 'input>(list: Node<'a, 'input>) -> Result<HashMap<i64, Node<'a, 'input>>> {
    elements(list).map(|n| Ok((id_of(n)?, n))).collect()
}

fn id_list(text: &str) -> Result<Vec<i64>> {
    text.split_whitespace()
        .map(|s| s.parse().with_context(|| format!("\"{s}\" is not an ID")))
        .collect()
}

fn join(ids: &[i64]) -> String {
    ids.iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_configuration_is_multiplied() {
        // Two tracks: view of all tracks (flags 3, 1) + one view per track + active view 0.
        let mut data = vec![0, 0, 0, 3, 0, 0, 0, 0, 2, 3, 1];
        data.extend_from_slice(&[0, 0, 0, 0, 1, 3]);
        data.extend_from_slice(&[0, 0, 0, 0, 1, 1]);
        data.extend_from_slice(&[0, 0, 0, 0]);
        let out = multiply_part_configuration(&data, 2).unwrap();
        let mut expected = vec![0, 0, 0, 5, 0, 0, 0, 0, 4, 3, 1, 3, 1];
        for flag in [3, 1, 3, 1] {
            expected.extend_from_slice(&[0, 0, 0, 0, 1, flag]);
        }
        expected.extend_from_slice(&[0, 0, 0, 0]);
        assert_eq!(out, expected);
    }

    #[test]
    fn unknown_part_configuration_is_dropped() {
        assert_eq!(multiply_part_configuration(&[1, 2, 3], 2), None);
    }

    #[test]
    fn edits_apply_in_order() {
        let out = apply_edits(
            "abcdef",
            vec![(4..4, "X".to_string()), (0..2, "Y".to_string())],
        )
        .unwrap();
        assert_eq!(out, "YcdXef");
    }

    #[test]
    fn name_suffix() {
        let xml = "<Track id=\"0\"><Name><![CDATA[Bass]]></Name></Track>";
        assert_eq!(
            add_name_suffix(&replace_id(xml, 0, 7), 2),
            "<Track id=\"7\"><Name><![CDATA[Bass (2)]]></Name></Track>"
        );
    }
}
