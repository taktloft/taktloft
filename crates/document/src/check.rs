// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks of what the store can hold: scores, lyrics and chords.

use crate::{Error, schema};
use model::Score;

/// Checks what [`Document::from_score`] relies on. Importers produce scores that pass; a
/// failure here is a bug in an importer, reported instead of stored.
pub fn check_score(score: &Score) -> Result<(), Error> {
    let invalid = |message: String| Err(Error::InvalidScore(message));
    let bar_count = score.master_bars.len();
    for (index, section) in score.sections.iter().enumerate() {
        if section.first_bar >= bar_count {
            return invalid(format!("section {index} starts after the last bar"));
        }
        if index > 0 && score.sections[index - 1].first_bar >= section.first_bar {
            return invalid(format!(
                "section {index} doesn't start after the section before it"
            ));
        }
        if section.groove.is_some_and(|g| !g.is_valid()) {
            return invalid(format!("the groove of section {index} is out of range"));
        }
    }
    for (index, change) in score.tempo_changes.iter().enumerate() {
        if change.bar >= bar_count {
            return invalid(format!("tempo change {index} is after the last bar"));
        }
    }
    for lane in &score.automation {
        if let Some(track) = lane.target.track()
            && !score.tracks.iter().any(|t| t.id == track)
        {
            return invalid(format!("the automation lane {} is of no track", lane.id));
        }
        if score
            .automation
            .iter()
            .any(|other| other.id != lane.id && other.target == lane.target)
        {
            return invalid(format!(
                "two automation lanes have the target of {}",
                lane.id
            ));
        }
        for point in &lane.points {
            if point.bar >= bar_count {
                return invalid(format!("a point of lane {} is after the last bar", lane.id));
            }
            if !lane.target.accepts(point.value) {
                return invalid(format!("a point of lane {} is out of range", lane.id));
            }
        }
    }
    for (track_index, track) in score.tracks.iter().enumerate() {
        for staff in &track.staves {
            if staff.bars.len() != bar_count {
                return invalid(format!(
                    "a staff of track {track_index} has {} bars, the score has {bar_count}",
                    staff.bars.len()
                ));
            }
            for chord in &staff.chords {
                check_chord(chord)?;
            }
            let local_bars = staff
                .regions
                .iter()
                .flat_map(|region| region.bars.iter())
                .map(|local| &local.bar);
            for bar in staff.bars.iter().chain(local_bars) {
                for (index, voice) in bar.voices.iter().enumerate() {
                    if voice.slot >= schema::VOICES_PER_BAR {
                        return invalid(format!(
                            "track {track_index} has a voice {}; a bar has voices 0 to 3",
                            voice.slot
                        ));
                    }
                    if bar.voices[..index].iter().any(|v| v.slot == voice.slot) {
                        return invalid(format!(
                            "track {track_index} has a bar with voice {} twice",
                            voice.slot
                        ));
                    }
                    if voice
                        .beats
                        .iter()
                        .any(|beat| check_lyrics(&beat.lyrics).is_err())
                    {
                        return invalid(format!(
                            "track {track_index} has a beat with too many lyric lines"
                        ));
                    }
                    if voice.beats.iter().any(|beat| beat.notes.len() > 255) {
                        return invalid(format!(
                            "track {track_index} has a beat with more than 255 notes"
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Refuses lyrics the codec can't store: more lines than a beat has.
pub(crate) fn check_lyrics(lyrics: &[String]) -> Result<(), Error> {
    if lyrics.len() > model::MAX_LYRIC_LINES {
        return Err(Error::InvalidScore(format!(
            "a beat can't have more than {} lyric lines",
            model::MAX_LYRIC_LINES
        )));
    }
    Ok(())
}

/// The most strings, fingers and barres a chord diagram can have.
const MAX_CHORD_STRINGS: usize = 32;

/// Refuses a chord the codec can't store.
pub(crate) fn check_chord(chord: &model::Chord) -> Result<(), Error> {
    let d = &chord.diagram;
    if d.frets.len() > MAX_CHORD_STRINGS
        || d.fingers.len() > MAX_CHORD_STRINGS
        || d.barres.len() > MAX_CHORD_STRINGS
        || d.frets.iter().flatten().any(|&fret| fret == u8::MAX)
    {
        return Err(Error::InvalidScore(
            "a chord diagram has too many strings or frets".to_string(),
        ));
    }
    Ok(())
}
