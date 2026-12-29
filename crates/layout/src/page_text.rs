// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of the paper pages (#143): the title block and the list of chords (#150) at the
//! start of the first page, the header and footer lines, and the names of the tracks beside
//! their staves. Not translated, like the other terms in the score.

use model::{Choice, Chord, Meta, Score, Staff, Stylesheet, Switch, TextStyle, fill_in};

use crate::Layout;
use crate::column::chords::ChordLook;
use crate::column::fit_text;
use crate::display::{DisplayList, color};
use crate::glyphs::{text_width, with_typeface};
use crate::pages::Frame;

const TITLE: f32 = 3.6;
const SUBTITLE: f32 = 2.0;
const ARTIST: f32 = 1.7;
const CREDITS: f32 = 1.35;
const HEADER: f32 = 1.2;
const TRACK_NAME: f32 = 1.5;
/// From one line of text to the next, as a share of its size.
const LEADING: f32 = 1.35;
/// Room between the title block, the list of chords and the first system.
const AFTER_BLOCK: f32 = 1.5;
/// Between two chords of the list, and between two of its rows.
const CHORD_GAP: f32 = 1.6;
const CHORD_ROW_GAP: f32 = 1.0;
/// The list of chords is at most this high; with more chords they get smaller.
const MOST_CHORDS: f32 = 0.6;
/// A track's name goes on two lines if it is wider than this, and is cut at the second width.
const NAME_WRAP: f32 = 9.0;
const NAME_MOST: f32 = 14.0;
/// Between a track's name and its staves, where the brace of a grand staff is.
const NAME_GAP: f32 = 1.8;

pub(crate) fn header_size(style: &Stylesheet) -> f32 {
    HEADER * style.text_size(TextStyle::HeaderFooter)
}

/// Whether the first page has a list of chords.
pub(crate) fn lists_chords(style: &Stylesheet) -> bool {
    ChordLook::list(style).is_some()
}

fn in_typeface<T>(style: &Stylesheet, f: impl FnOnce() -> T) -> T {
    with_typeface(style.choice(Choice::Font) == "serif", f)
}

/// A header or footer: a text on the left, in the middle and on the right of a page.
pub(crate) struct Line<'a> {
    pub(crate) texts: &'a [String; 3],
    pub(crate) baseline: f32,
    /// The page's index, and how many there are.
    pub(crate) page: usize,
    pub(crate) count: usize,
}

impl Line<'_> {
    pub(crate) fn draw(&self, list: &mut DisplayList, style: &Stylesheet, meta: &Meta, f: &Frame) {
        let size = header_size(style);
        let texts = self
            .texts
            .each_ref()
            .map(|text| fill_in(text, meta, self.page + 1, self.count));
        let used = texts.iter().filter(|text| !text.trim().is_empty()).count();
        // Alone, a text has the whole line; beside others a third of it.
        let most = if used > 1 {
            f.width / 3.0 - 1.0
        } else {
            f.width
        };
        in_typeface(style, || {
            for (text, share) in texts.iter().zip([0.0, 0.5, 1.0]) {
                let text = fit_text(text.trim(), size, most);
                let left = f.left + (f.width - text_width(&text) * size) * share;
                list.text(&text, left, self.baseline, size, color::INK);
            }
        });
    }
}

/// The names of a note's twelve pitches, as tunings are written.
const PITCHES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// A staff's tuning and capo in words, if it is worth a line: the standard tuning of a guitar
/// or a bass without a capo isn't.
fn tuning_text(staff: &Staff) -> Option<String> {
    let names = || {
        let names = staff.tuning.iter().map(|&p| PITCHES[usize::from(p % 12)]);
        names.collect::<Vec<_>>().join(" ")
    };
    let standard: [&[u8]; 3] = [
        &[40, 45, 50, 55, 59, 64],
        &[28, 33, 38, 43],
        &[23, 28, 33, 38, 43],
    ];
    let tuning = (!staff.tuning.is_empty() && !standard.contains(&&staff.tuning[..]))
        .then(|| format!("Tuning: {}", names()));
    let capo = (staff.capo_fret > 0).then(|| format!("Capo: fret {}", staff.capo_fret));
    let parts: Vec<String> = [tuning, capo].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// The tuning lines of the shown tracks: one alone if they all agree, else each with the
/// names of its tracks.
fn tuning_lines(layout: &Layout, score: &Score) -> Vec<String> {
    let mut found: Vec<(Option<String>, Vec<&str>)> = Vec::new();
    for staff in layout.model_staves() {
        let track = &score.tracks[staff.track];
        let staff = &track.staves[staff.staff];
        if staff.tuning.is_empty() {
            continue;
        }
        let text = tuning_text(staff);
        match found.iter_mut().find(|(known, _)| *known == text) {
            Some((_, names)) => {
                if names.last() != Some(&&track.name[..]) {
                    names.push(&track.name);
                }
            }
            None => found.push((text, vec![&track.name])),
        }
    }
    let alone = found.len() == 1;
    found
        .into_iter()
        .filter_map(|(text, names)| {
            let text = text?;
            Some(if alone {
                text
            } else {
                format!("{}: {text}", names.join(", "))
            })
        })
        .collect()
}

/// The name of the track whose part this is: the only one shown of several. Its systems have
/// no names beside them.
fn part_name(layout: &Layout, score: &Score) -> Option<String> {
    let tracks = layout.track_staves();
    let alone = tracks.len() == 1 && score.tracks.len() > 1;
    let named = alone && layout.style().choice(Choice::TrackNames) != "never";
    let name = score.tracks[tracks.first().filter(|_| named)?.0]
        .name
        .trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Who wrote the song.
fn credit_lines(meta: &Meta) -> Vec<String> {
    let (words, music) = (meta.words.trim(), meta.music.trim());
    if words.is_empty() && music.is_empty() {
        Vec::new()
    } else if words == music {
        vec![format!("Words and music by {words}")]
    } else {
        [("Words", words), ("Music", music)]
            .into_iter()
            .filter(|(_, name)| !name.is_empty())
            .map(|(what, name)| format!("{what} by {name}"))
            .collect()
    }
}

/// What the first page has above its first system, `width` wide, and how high it is: the
/// title block and the list of chords.
pub(crate) fn opening(layout: &Layout, score: &Score, width: f32) -> (DisplayList, f32) {
    let mut list = DisplayList::default();
    let height = in_typeface(layout.style(), || {
        let y = title_block(&mut list, layout, score, width);
        chord_list(&mut list, layout, score, width, y)
    });
    (list, height)
}

fn title_block(list: &mut DisplayList, layout: &Layout, score: &Score, width: f32) -> f32 {
    let (style, meta) = (layout.style(), &score.meta);
    let mut y = 0.0;
    let title = style.text_size(TextStyle::Title);
    let credits = style.text_size(TextStyle::Credits);
    for (switch, text, size) in [
        (Switch::ShowTitle, &meta.title, TITLE * title),
        (Switch::ShowTitle, &meta.subtitle, SUBTITLE * title),
        (Switch::ShowArtist, &meta.artist, ARTIST * credits),
        (Switch::ShowAlbum, &meta.album, ARTIST * credits),
    ] {
        let text = text.trim();
        if !style.switch(switch) || text.is_empty() {
            continue;
        }
        // A long title gets smaller before it is cut.
        let fits = width / text_width(text).max(0.01);
        let size = size.min(fits.max(size / 2.0));
        let text = fit_text(text, size, width);
        let left = (width - text_width(&text) * size) / 2.0;
        list.text(&text, left, y + size, size, color::INK);
        y += size * LEADING;
    }
    let size = CREDITS * credits;
    let shown = |switch, lines: Vec<String>| {
        if style.switch(switch) {
            lines
        } else {
            Vec::new()
        }
    };
    let mut left = shown(Switch::ShowTuning, tuning_lines(layout, score));
    left.splice(..0, part_name(layout, score));
    let right = shown(Switch::ShowCredits, credit_lines(meta));
    let most = if left.is_empty() || right.is_empty() {
        width
    } else {
        width / 2.0 - 1.0
    };
    let rows = left.len().max(right.len());
    for (lines, share) in [(&left, 0.0), (&right, 1.0)] {
        for (k, line) in lines.iter().enumerate() {
            let text = fit_text(line, size, most);
            let x = (width - text_width(&text) * size) * share;
            let baseline = y + size * (1.0 + k as f32 * LEADING);
            list.text(&text, x, baseline, size, color::INK);
        }
    }
    y += rows as f32 * size * LEADING;
    if y > 0.0 { y + AFTER_BLOCK } else { 0.0 }
}

/// The chords with a diagram that the shown staves use, each once, in the order they come.
fn used_chords<'a>(layout: &Layout, score: &'a Score, look: &ChordLook) -> Vec<&'a Chord> {
    let mut found: Vec<&Chord> = Vec::new();
    for staff in layout.model_staves() {
        let staff = &score.tracks[staff.track].staves[staff.staff];
        if staff.chords.is_empty() {
            continue;
        }
        let own = staff.regions.iter().flat_map(|region| &region.bars);
        let bars = staff.bars.iter().chain(own.map(|local| &local.bar));
        let bars = bars.flat_map(|bar| &bar.voices);
        let mut last = None;
        for id in bars.flat_map(|v| &v.beats).filter_map(|beat| beat.chord) {
            if last.replace(id) == Some(id) {
                continue;
            }
            let Some(chord) = staff.chords.iter().find(|chord| chord.id == id) else {
                continue;
            };
            let same = |c: &&Chord| c.name == chord.name && c.diagram == chord.diagram;
            if look.shows_diagram(chord) && !found.iter().any(same) {
                found.push(chord);
            }
        }
    }
    found
}

/// Draws the list of chords from `y` on, if the stylesheet wants one; returns where it ends.
fn chord_list(list: &mut DisplayList, layout: &Layout, score: &Score, width: f32, y: f32) -> f32 {
    let Some(mut look) = ChordLook::list(layout.style()) else {
        return y;
    };
    let chords = used_chords(layout, score, &look);
    if chords.is_empty() {
        return y;
    }
    loop {
        let mut drawn = DisplayList::default();
        let (mut x, mut top, mut bottom) = (0.0, y, y);
        for chord in &chords {
            let wide = look.width(chord);
            if x > 0.0 && x + wide > width {
                x = 0.0;
                top = bottom + CHORD_ROW_GAP;
            }
            let end = look.draw(&mut drawn, chord, x + wide / 2.0, top + look.name_height());
            bottom = bottom.max(end);
            x += wide + CHORD_GAP;
        }
        if bottom - y <= MOST_CHORDS * width || look.size < 0.3 {
            list.append_at(&drawn, [0.0; 2]);
            return bottom + AFTER_BLOCK;
        }
        look = look.smaller();
    }
}

/// A track's name on one or two lines.
fn name_lines(name: &str, size: f32) -> Vec<String> {
    let name = name.trim();
    let middle = name.len() / 2;
    let gap = name
        .match_indices(' ')
        .map(|(at, _)| at)
        .min_by_key(|at| at.abs_diff(middle));
    let lines = match gap {
        Some(at) if text_width(name) * size > NAME_WRAP => vec![&name[..at], name[at..].trim()],
        _ => vec![name],
    };
    let fit = |line: &str| fit_text(line, size, NAME_MOST);
    lines.into_iter().map(fit).collect()
}

impl Layout {
    /// The shown tracks: each one's index, and its first and last drawn staff.
    fn track_staves(&self) -> Vec<(usize, usize, usize)> {
        let mut tracks: Vec<(usize, usize, usize)> = Vec::new();
        for staff in self.model_staves() {
            for drawn in staff.standard.into_iter().chain(staff.tab) {
                match tracks.last_mut().filter(|t| t.0 == staff.track) {
                    Some(track) => track.2 = drawn,
                    None => tracks.push((staff.track, drawn, drawn)),
                }
            }
        }
        tracks
    }

    /// The names beside a system: those of the first one are the full names, the others have
    /// the short ones. Empty if it has none.
    fn names_of(&self, score: &Score, first: bool) -> Vec<(Vec<String>, usize, usize)> {
        let style = self.style();
        let tracks = self.track_staves();
        let shown = match style.choice(Choice::TrackNames) {
            "every" => true,
            "first" => first,
            _ => false,
        };
        if !shown || tracks.len() < 2 {
            return Vec::new();
        }
        let size = TRACK_NAME * style.text_size(TextStyle::TrackNames);
        tracks
            .into_iter()
            .map(|(track, from, to)| {
                let track = &score.tracks[track];
                let short = !first && !track.short_name.trim().is_empty();
                let name = if short {
                    &track.short_name
                } else {
                    &track.name
                };
                (name_lines(name, size), from, to)
            })
            .collect()
    }

    /// How far the names of the tracks move the staves in: of the first system, and of the
    /// others.
    pub(crate) fn name_indents(&self, score: &Score) -> [f32; 2] {
        let size = TRACK_NAME * self.style().text_size(TextStyle::TrackNames);
        in_typeface(self.style(), || {
            [true, false].map(|first| {
                let names = self.names_of(score, first);
                let lines = names.iter().flat_map(|(lines, ..)| lines);
                let widest = lines.map(|l| text_width(l) * size).fold(0.0, f32::max);
                if widest > 0.0 { widest + NAME_GAP } else { 0.0 }
            })
        })
    }

    /// Draws the names of the tracks beside system `index`, whose top left corner is at `at`.
    pub(crate) fn draw_names(
        &self,
        score: &Score,
        index: usize,
        at: [f32; 2],
        list: &mut DisplayList,
    ) {
        let (Some(system), Some(placement)) = (self.systems().get(index), self.placement(index))
        else {
            return;
        };
        let size = TRACK_NAME * self.style().text_size(TextStyle::TrackNames);
        let tops = placement.staff_tops();
        in_typeface(self.style(), || {
            for (lines, from, to) in self.names_of(score, index == 0) {
                let staff = &self.staves()[to];
                let middle = (tops[from] + tops[to] + staff.bottom() - staff.top) / 2.0;
                let above = (lines.len() as f32 - 1.0) / 2.0 * LEADING;
                for (k, line) in lines.iter().enumerate() {
                    let x = system.indent - NAME_GAP - text_width(line) * size;
                    let y = middle + (0.35 + k as f32 * LEADING - above) * size;
                    list.text(line, at[0] + x, at[1] + y, size, color::INK);
                }
            }
        });
    }
}

#[cfg(test)]
#[path = "tests/page_text.rs"]
mod tests;
