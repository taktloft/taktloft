// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an import could not take over as it is in the file. Every importer fills an
//! [`ImportReport`]; the app says what is in it once the song is open, and nothing when it is
//! empty (#152).

use std::collections::BTreeMap;

/// A kind of content that was left out or guessed, in the order the app lists them. The app has
/// a text for each (`ui/src/main/imported.ts`): add one there with a new kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ImportIssue {
    // Left out.
    Notes,
    Lyrics,
    Fingering,
    OctaveMarks,
    Slurs,
    /// Vibrato of a whole beat, with the whammy bar or wide.
    BeatVibrato,
    Rasgueado,
    Wah,
    Ornaments,
    Fermatas,
    SimileMarks,
    PickupBar,
    NavigationMarks,
    SlashNotation,
    SoundChanges,
    EffectChanges,
    PartialCapo,
    /// The piano's sustain pedal.
    Pedal,
    /// Written pitches of a transposing instrument.
    Transposition,
    AudioTracks,
    /// Bends of grace notes.
    GraceBends,
    /// How far a tremolo bar goes: the file only says that it is used.
    TremoloBar,
    /// Key signatures that differ from track to track: a song has one.
    TrackKeys,
    /// Effects of a track's MIDI channel: chorus, reverb, phaser, tremolo.
    TrackEffects,
    // Guessed.
    /// Drum sounds the kit has no piece for.
    DrumSounds,
    Rhythm,
    Pitches,
    Tempo,
}

impl ImportIssue {
    /// Whether the song has something in its place, which may be wrong; otherwise it is missing.
    pub fn is_guess(self) -> bool {
        self >= ImportIssue::DrumSounds
    }
}

/// How often each kind occurred.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    issues: BTreeMap<ImportIssue, usize>,
}

impl ImportReport {
    pub fn add(&mut self, issue: ImportIssue) {
        self.add_many(issue, 1);
    }

    pub fn add_many(&mut self, issue: ImportIssue, count: usize) {
        if count > 0 {
            *self.issues.entry(issue).or_default() += count;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn count(&self, issue: ImportIssue) -> usize {
        self.issues.get(&issue).copied().unwrap_or(0)
    }

    pub fn iter(&self) -> impl Iterator<Item = (ImportIssue, usize)> + '_ {
        self.issues.iter().map(|(&issue, &count)| (issue, count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_counts_each_kind_in_order() {
        let mut report = ImportReport::default();
        assert!(report.is_empty());
        report.add_many(ImportIssue::Lyrics, 0);
        assert!(report.is_empty());
        report.add(ImportIssue::Rhythm);
        report.add_many(ImportIssue::Fingering, 2);
        report.add(ImportIssue::Fingering);
        assert!(!report.is_empty());
        assert_eq!(report.count(ImportIssue::Fingering), 3);
        assert_eq!(report.count(ImportIssue::Lyrics), 0);
        assert_eq!(
            report.iter().collect::<Vec<_>>(),
            [(ImportIssue::Fingering, 3), (ImportIssue::Rhythm, 1)]
        );
    }

    #[test]
    fn guesses_come_after_what_is_missing() {
        assert!(!ImportIssue::Notes.is_guess());
        assert!(!ImportIssue::TrackKeys.is_guess());
        assert!(ImportIssue::DrumSounds.is_guess());
        assert!(ImportIssue::Tempo.is_guess());
    }
}
