// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What of a Guitar Pro file's leftovers ([`FileInfo`]) matters to the person who opens it.

use model::{ImportIssue, ImportReport};

use crate::FileInfo;

/// The kinds of the keys in [`FileInfo::not_imported`] and [`FileInfo::warnings`], by how the
/// keys begin. What isn't here is Guitar Pro's own (layout, playback settings) or not known, and
/// only `gpstat` shows it.
const KINDS: &[(&str, ImportIssue)] = &[
    ("Beat/Bank", ImportIssue::SoundChanges),
    ("Beat/FreeText", ImportIssue::Texts),
    ("Beat/Legato", ImportIssue::Slurs),
    ("Beat/MixTableChange instrument", ImportIssue::SoundChanges),
    ("Beat/MixTableChange effects", ImportIssue::EffectChanges),
    ("Beat/Ottavia", ImportIssue::OctaveMarks),
    ("Bar/Ottavia", ImportIssue::OctaveMarks),
    ("Beat/Property Barre", ImportIssue::Fingering),
    ("Beat/Property Rasgueado", ImportIssue::Rasgueado),
    ("Beat/Property VibratoWTremBar", ImportIssue::BeatVibrato),
    ("Beat/Rasgueado", ImportIssue::Rasgueado),
    ("Beat/Text", ImportIssue::Texts),
    ("Beat/Vibrato", ImportIssue::BeatVibrato),
    ("Beat/Wah", ImportIssue::Wah),
    ("Bar/SimileMark", ImportIssue::SimileMarks),
    ("GPIF/AudioTracks", ImportIssue::AudioTracks),
    ("MasterBar/Directions", ImportIssue::NavigationMarks),
    ("MasterBar/Fermatas", ImportIssue::Fermatas),
    ("MasterTrack/Anacrusis", ImportIssue::PickupBar),
    ("Note/Fingering", ImportIssue::Fingering),
    ("Note/LeftFingering", ImportIssue::Fingering),
    ("Note/Ornament", ImportIssue::Ornaments),
    ("Note/RightFingering", ImportIssue::Fingering),
    (
        "PartConfiguration/slash notation",
        ImportIssue::SlashNotation,
    ),
    ("Staff/Property PartialCapo", ImportIssue::PartialCapo),
    ("Track/Sounds", ImportIssue::SoundChanges),
    ("Track/Transpose", ImportIssue::Transposition),
    // Warnings.
    ("drum note refers to a drum piece", ImportIssue::DrumSounds),
    ("drum note with an unknown sound", ImportIssue::DrumSounds),
    ("drum note without a drum piece", ImportIssue::Notes),
    ("fretted note without a valid string", ImportIssue::Pitches),
    ("lyrics of a track", ImportIssue::Lyrics),
    ("navigation mark", ImportIssue::NavigationMarks),
    ("note on a string", ImportIssue::Notes),
    ("note without a pitch", ImportIssue::Notes),
    ("tempo with", ImportIssue::Tempo),
    ("unknown note value", ImportIssue::Rhythm),
];

impl FileInfo {
    /// What to tell the person who opened the file.
    pub fn report(&self) -> ImportReport {
        let mut report = ImportReport::default();
        for (what, &count) in self.not_imported.iter().chain(&self.warnings) {
            if let Some((_, issue)) = KINDS.iter().find(|(start, _)| what.starts_with(start)) {
                report.add_many(*issue, count);
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_keys_are_reported() {
        let mut info = FileInfo::default();
        assert!(info.report().is_empty());
        for (key, count) in [
            ("Note/XProperty 688062467", 9),
            ("Note/LeftFingering", 2),
            ("Note/RightFingering", 1),
        ] {
            info.not_imported.insert(key.to_string(), count);
        }
        info.warnings
            .insert("note without a pitch (dropped)".to_string(), 4);
        assert_eq!(
            info.report().iter().collect::<Vec<_>>(),
            [(ImportIssue::Notes, 4), (ImportIssue::Fingering, 3)]
        );
    }

    /// No key hides behind a shorter one with another kind.
    #[test]
    fn the_first_match_is_the_right_one() {
        for (i, (key, issue)) in KINDS.iter().enumerate() {
            let first = KINDS.iter().find(|(start, _)| key.starts_with(start));
            assert_eq!(first.map(|k| k.1), Some(*issue), "{i} {key}");
        }
    }
}
