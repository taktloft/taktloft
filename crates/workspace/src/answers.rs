// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the song reads answer, as typed structs (#458): the open song, the tabs, the songs of
//! the last session, the recent files, and what print and export say. They are serialized to JSON for the hosts, and the
//! UI's TypeScript types are generated from them into `ui/src/bridge/songs.gen.ts`
//! (`crate::typescript`), so the UI can't drift from them.

use std::collections::BTreeSet;

use serde::Serialize;
use ts_rs::TS;

/// The open song.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct SongInfo {
    pub id: String,
    /// The file's name, else the song's title; empty for a new song without a title.
    pub name: String,
    /// The Taktloft file it is saved in, if any.
    pub file: Option<String>,
    /// The file of another program it was imported from, if it is an import.
    pub imported: Option<String>,
    /// It has changes no file has.
    pub dirty: bool,
    /// What the import couldn't take over, for the message after opening it.
    pub import_report: ImportReport,
}

/// What an import left out, and what it guessed: each kind once.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
pub struct ImportReport {
    pub left_out: Vec<ImportIssue>,
    pub guessed: Vec<ImportIssue>,
}

impl From<&model::ImportReport> for ImportReport {
    fn from(report: &model::ImportReport) -> ImportReport {
        let issues = report.iter().map(|(issue, _)| issue);
        let (guessed, left_out): (Vec<_>, Vec<_>) = issues.partition(|issue| issue.is_guess());
        ImportReport {
            left_out: left_out.into_iter().map(Into::into).collect(),
            guessed: guessed.into_iter().map(Into::into).collect(),
        }
    }
}

/// A kind of content an import left out or guessed (`model::ImportIssue`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ImportIssue {
    Notes,
    Lyrics,
    Fingering,
    OctaveMarks,
    Slurs,
    Rasgueado,
    Wah,
    Ornaments,
    Fermatas,
    SimileMarks,
    NavigationMarks,
    SoundChanges,
    EffectChanges,
    PartialCapo,
    Transposition,
    AudioTracks,
    GraceBends,
    TremoloBar,
    TrackKeys,
    TrackEffects,
    DrumSounds,
    Rhythm,
    Pitches,
    Tempo,
    Pedal,
}

impl From<model::ImportIssue> for ImportIssue {
    fn from(issue: model::ImportIssue) -> ImportIssue {
        use model::ImportIssue as Issue;
        match issue {
            Issue::Notes => ImportIssue::Notes,
            Issue::Lyrics => ImportIssue::Lyrics,
            Issue::Fingering => ImportIssue::Fingering,
            Issue::OctaveMarks => ImportIssue::OctaveMarks,
            Issue::Slurs => ImportIssue::Slurs,
            Issue::Rasgueado => ImportIssue::Rasgueado,
            Issue::Wah => ImportIssue::Wah,
            Issue::Ornaments => ImportIssue::Ornaments,
            Issue::Fermatas => ImportIssue::Fermatas,
            Issue::SimileMarks => ImportIssue::SimileMarks,
            Issue::NavigationMarks => ImportIssue::NavigationMarks,
            Issue::SoundChanges => ImportIssue::SoundChanges,
            Issue::EffectChanges => ImportIssue::EffectChanges,
            Issue::PartialCapo => ImportIssue::PartialCapo,
            Issue::Transposition => ImportIssue::Transposition,
            Issue::AudioTracks => ImportIssue::AudioTracks,
            Issue::GraceBends => ImportIssue::GraceBends,
            Issue::TremoloBar => ImportIssue::TremoloBar,
            Issue::TrackKeys => ImportIssue::TrackKeys,
            Issue::TrackEffects => ImportIssue::TrackEffects,
            Issue::DrumSounds => ImportIssue::DrumSounds,
            Issue::Rhythm => ImportIssue::Rhythm,
            Issue::Pitches => ImportIssue::Pitches,
            Issue::Tempo => ImportIssue::Tempo,
            Issue::Pedal => ImportIssue::Pedal,
        }
    }
}

/// The songs of the window, one per tab, in tab order.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct SongTabs {
    /// The song in front: every other request is about it. Null when there are no songs (the
    /// start page).
    pub active: Option<String>,
    pub songs: Vec<SongInfo>,
    /// After restoring the last session: the songs that couldn't come back.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub missing: Option<Vec<String>>,
}

/// Where a song of the last session came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum LastSessionKind {
    File,
    Imported,
    Demo,
    New,
}

/// A song of the last session the start page offers.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct LastSessionSong {
    /// The file name, else the title (empty for a new song without one).
    pub name: String,
    pub kind: LastSessionKind,
    /// Whether it has unsaved changes (they come back from the autosave journal).
    pub unsaved: bool,
}

/// The songs of the last session, in tab order.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LastSessionSongs {
    pub songs: Vec<LastSessionSong>,
    /// The last run ended to install an update (#661): the UI brings the songs back without
    /// asking.
    pub after_update: bool,
}

/// A song opened or saved recently.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(rename = "RecentFile")]
pub struct RecentFileEntry {
    pub path: String,
    pub name: String,
    pub folder: String,
    /// When it was opened or saved last, seconds since 1970 (0: not known).
    pub opened: u64,
    /// False when the file is gone.
    pub exists: bool,
}

/// The pages of a song or some of its tracks, for print and its preview.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct PrintLayout {
    pub pages: usize,
    /// The paper's size in millimetres.
    pub width: f32,
    pub height: f32,
    /// The characters in the texts that no font has: `?` is drawn for them.
    pub missing: Vec<char>,
}

/// What of the notes a file format can't hold as it is (`model::ExportIssue`): `changed` is in
/// the file in another form, `left_out` isn't.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct ExportReport {
    pub changed: Vec<ExportIssue>,
    pub left_out: Vec<ExportIssue>,
}

impl From<&BTreeSet<model::ExportIssue>> for ExportReport {
    fn from(found: &BTreeSet<model::ExportIssue>) -> ExportReport {
        let (changed, left_out): (Vec<_>, Vec<_>) = found.iter().partition(|i| i.is_change());
        ExportReport {
            changed: changed.into_iter().map(|&i| i.into()).collect(),
            left_out: left_out.into_iter().map(|&i| i.into()).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ExportIssue {
    MeterRegions,
    Harmonics,
    OverfullBars,
    TempoRamps,
    Grooves,
    StrumLengths,
    Trills,
    RingBreaks,
    Pedal,
    Fingering,
    Fermatas,
    OctaveSigns,
    Automation,
    NoteDynamics,
    BendCurves,
    ChordDiagrams,
    Curves,
    Volumes,
    MasterVolume,
    Sounds,
    UnplayableNotes,
}

impl From<model::ExportIssue> for ExportIssue {
    fn from(issue: model::ExportIssue) -> ExportIssue {
        use model::ExportIssue as Issue;
        match issue {
            Issue::MeterRegions => ExportIssue::MeterRegions,
            Issue::Harmonics => ExportIssue::Harmonics,
            Issue::OverfullBars => ExportIssue::OverfullBars,
            Issue::TempoRamps => ExportIssue::TempoRamps,
            Issue::Grooves => ExportIssue::Grooves,
            Issue::StrumLengths => ExportIssue::StrumLengths,
            Issue::Trills => ExportIssue::Trills,
            Issue::RingBreaks => ExportIssue::RingBreaks,
            Issue::Pedal => ExportIssue::Pedal,
            Issue::Fingering => ExportIssue::Fingering,
            Issue::Fermatas => ExportIssue::Fermatas,
            Issue::OctaveSigns => ExportIssue::OctaveSigns,
            Issue::Automation => ExportIssue::Automation,
            Issue::NoteDynamics => ExportIssue::NoteDynamics,
            Issue::BendCurves => ExportIssue::BendCurves,
            Issue::ChordDiagrams => ExportIssue::ChordDiagrams,
            Issue::Curves => ExportIssue::Curves,
            Issue::Volumes => ExportIssue::Volumes,
            Issue::MasterVolume => ExportIssue::MasterVolume,
            Issue::Sounds => ExportIssue::Sounds,
            Issue::UnplayableNotes => ExportIssue::UnplayableNotes,
        }
    }
}

/// What came of asking for an export of the notes.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum ExportStart {
    Started,
    /// The user chose no file or folder.
    Cancelled,
    /// These files are in the folder already: ask, then send the request with `replace`.
    Exist {
        files: Vec<String>,
    },
}
