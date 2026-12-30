// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a song has that the format of an export can't hold as it is. Every exporter names these
//! kinds; the app says them before the file is written.

/// A kind of content that is left out or changed, in the order the app lists them. The app has a
/// text for each (`ui/src/export/issues.ts`): add one there with a new kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExportIssue {
    // Changed.
    /// Bars of single tracks, cut at the song's bar lines.
    MeterRegions,
    /// Harmonics other than natural ones.
    Harmonics,
    /// Notes of one beat that are not equally loud.
    NoteDynamics,
    /// Bends and whammy bar moves with two different heights in the middle.
    BendCurves,
    /// Chord diagrams whose fingering or first fret had to be another.
    ChordDiagrams,
    /// Curved volume and pan changes.
    Curves,
    /// Volumes above the highest the format has.
    Volumes,
    // Left out.
    /// Notes behind the end of their bar.
    OverfullBars,
    /// Tempo changes that are gradual.
    TempoRamps,
    Grooves,
    /// How long a strum takes, and how much of it is before the beat.
    StrumLengths,
    /// The note a trill goes to, if it is more than a whole tone away.
    Trills,
    RingBreaks,
    /// Marks of the sustain pedal.
    Pedal,
    /// The fingers of a keyboard's notes.
    Fingering,
    /// Fermatas where no beat starts.
    Fermatas,
    /// 8va and its like.
    OctaveSigns,
    Automation,
    /// The master volume and its changes.
    MasterVolume,
    /// Plugins, and sounds and pickups that were chosen for a track.
    Sounds,
    /// Notes that find no string or drum.
    UnplayableNotes,
}

impl ExportIssue {
    /// Whether the file has something in its place; otherwise it is missing.
    pub fn is_change(self) -> bool {
        self < ExportIssue::OverfullBars
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_kinds_come_before_those_left_out() {
        assert!(ExportIssue::Harmonics.is_change());
        assert!(ExportIssue::Volumes.is_change());
        assert!(!ExportIssue::OverfullBars.is_change());
        assert!(!ExportIssue::Automation.is_change());
    }
}
