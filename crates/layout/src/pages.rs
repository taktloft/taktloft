// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The paper pages (#143): the systems of the page view on sheets of the song's paper, with
//! its margins, title block, header and footer.
//!
//! This is the one place that knows what a page contains. The app shows it (the engine sends
//! the pages' geometry and texts), and print and PDF draw it: [`Layout::set_paper`], then
//! [`Layout::draw_page`] for each of [`Layout::pages`].
//!
//! Lengths are in staff spaces, as everywhere in the layout; [`Layout::space_mm`] says how
//! large one is on paper. That is a quarter of the stylesheet's staff size, unless a system
//! would then be higher than a page: a system can't be divided, so all the music gets as much
//! smaller as it takes, and nothing is lost at the bottom of a page.

use std::collections::BTreeSet;
use std::ops::Range;

use model::{Amount, Score, Stylesheet, Switch};

use crate::Layout;
use crate::display::{DisplayList, color};
use crate::drawing::Canvas;
use crate::page_text::{self, Line};

/// How often the music may get smaller until the highest system fits: with narrower staves
/// more bars go into a system, which can make it higher again.
const TRIES: usize = 8;
/// A system that got smaller stays so until it would fit this much of the page.
const ROOM_TO_GROW: f32 = 0.85;
/// A page whose systems leave more than this share of it empty is not spread
/// ([`Switch::SpreadSystems`]).
const MOST_SPREAD: f32 = 0.4;
/// A system is at least this wide, whatever the margins say.
const LEAST_WIDTH: f32 = 20.0;

/// A sheet of paper and the systems on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub systems: Range<usize>,
    /// y of the top of each of its systems, from the top of the sheet.
    pub tops: Vec<f32>,
}

/// The parts of a page that are the same on all of them, in staff spaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) size: [f32; 2],
    /// x of the left margin, and the width between the margins.
    pub(crate) left: f32,
    pub(crate) width: f32,
    /// Where the music can begin on the first page and on the others, and where it has to end.
    pub(crate) first_top: f32,
    pub(crate) top: f32,
    pub(crate) bottom: f32,
    /// The baselines of the header and the footer.
    pub(crate) header: f32,
    pub(crate) footer: f32,
}

impl Frame {
    pub(crate) fn new(style: &Stylesheet, space_mm: f32) -> Frame {
        let (width, height) = style.page_mm();
        let size = [width / space_mm, height / space_mm];
        let [top, bottom, left, right] = style.margins.map(|mm| mm / space_mm);
        // Header and footer stand in the middle of their margins; the music keeps clear of
        // them if a margin is too narrow for that.
        let line = page_text::header_size(style);
        let header = (top / 2.0 + 0.35 * line).max(1.2 * line);
        let footer = size[1] - (bottom / 2.0 - 0.35 * line).max(0.6 * line);
        let has = |texts: &[String; 3]| texts.iter().any(|text| !text.trim().is_empty());
        let below_header = if has(&style.header) {
            top.max(header + line)
        } else {
            top
        };
        let above_footer = if has(&style.footer) {
            (size[1] - bottom).min(footer - 1.6 * line)
        } else {
            size[1] - bottom
        };
        Frame {
            size,
            left,
            width: (size[0] - left - right).max(LEAST_WIDTH),
            first_top: if style.switch(Switch::HeaderFirstPage) {
                below_header
            } else {
                top
            },
            top: below_header,
            bottom: above_footer,
            header,
            footer,
        }
    }
}

/// The page view on paper.
#[derive(Clone, Debug)]
pub(crate) struct Sheets {
    pub(crate) space_mm: f32,
    pub(crate) frame: Frame,
    pub(crate) sheets: Vec<Sheet>,
    /// The title block and the list of chords, from the top left corner of the first page's
    /// music area, and how high they are.
    pub(crate) opening: (DisplayList, f32),
}

/// The strokes between two systems (#810): how far they go to the left of the staves, how wide
/// and high both are together, how thick each is (measured upright) and how far the second one
/// is below the first.
const DIVIDER_LEFT: f32 = 1.2;
const DIVIDER_WIDTH: f32 = 5.0;
const DIVIDER_HEIGHT: f32 = 4.0;
const DIVIDER_THICKNESS: f32 = 0.8;
const DIVIDER_APART: f32 = 1.2;

/// Puts systems of these heights on pages: as many on each as fit between its margins, with
/// `gap` between them. `opening` is what the first page has above its first system.
fn paginate(style: &Stylesheet, frame: &Frame, opening: f32, heights: &[f32]) -> Vec<Sheet> {
    let gap = style.amount(Amount::SystemGap);
    let gap = if style.switch(Switch::DivideSystems) {
        gap.max(DIVIDER_HEIGHT)
    } else {
        gap
    };
    let mut sheets = Vec::new();
    let mut sheet = Sheet {
        systems: 0..0,
        tops: Vec::new(),
    };
    let mut y = frame.first_top + opening;
    for (k, &height) in heights.iter().enumerate() {
        let full = y + height > frame.bottom + 1e-3;
        // Only a first page with a high opening can be left without music.
        if full && (!sheet.tops.is_empty() || (k == 0 && opening > 0.0)) {
            y = frame.top;
            sheets.push(std::mem::replace(
                &mut sheet,
                Sheet {
                    systems: k..k,
                    tops: Vec::new(),
                },
            ));
        }
        sheet.systems.end = k + 1;
        sheet.tops.push(y);
        y += height + gap;
    }
    if style.switch(Switch::SpreadSystems) {
        for full in &mut sheets {
            spread(full, frame, heights);
        }
    }
    sheets.push(sheet);
    sheets
}

/// Moves the systems of a sheet apart until the last one ends at the bottom margin.
fn spread(sheet: &mut Sheet, frame: &Frame, heights: &[f32]) {
    let gaps = sheet.tops.len().saturating_sub(1);
    let Some(last) = sheet.tops.last().filter(|_| gaps > 0) else {
        return;
    };
    let empty = frame.bottom - last - heights[sheet.systems.end - 1];
    if empty > MOST_SPREAD * (frame.bottom - frame.top) {
        return;
    }
    for (k, top) in sheet.tops.iter_mut().enumerate() {
        *top += empty.max(0.0) * k as f32 / gaps as f32;
    }
}

impl Layout {
    /// The page view on paper: cuts the song into systems as wide as the paper's margins
    /// allow, and puts them on pages, as the song's stylesheet has it.
    pub fn set_paper(&mut self, score: &Score) {
        let staff_mm = self.style().staff_size;
        let mut space_mm = staff_mm / 4.0;
        for left in (0..TRIES).rev() {
            let frame = Frame::new(self.style(), space_mm);
            self.indents = self.name_indents(score);
            self.cut(score, frame.width);
            let opening = page_text::opening(self, score, frame.width);
            let needed = self.fullest_page(&frame, opening.1);
            if needed > 1.0 && left > 0 {
                // A little more than it takes: the new systems are a bit different.
                space_mm /= needed * 1.01;
                continue;
            }
            self.put_on_sheets(Sheets {
                space_mm,
                frame,
                sheets: Vec::new(),
                opening,
            });
            return;
        }
    }

    /// How much of a page's height the highest system takes, or the first one with what is
    /// above it: more than 1 doesn't fit. A title block that leaves the first system less than
    /// half a page doesn't count: that system goes to the second page.
    fn fullest_page(&self, frame: &Frame, opening: f32) -> f32 {
        let page = (frame.bottom - frame.top).max(1.0);
        let mut heights = self.system_heights().into_iter();
        let first = heights.next().unwrap_or(0.0);
        let first_page = (frame.bottom - frame.first_top).max(1.0);
        let with_opening = if opening < first_page / 2.0 {
            (opening + first) / first_page
        } else {
            0.0
        };
        heights
            .map(|height| height / page)
            .fold(with_opening.max(first / page), f32::max)
    }

    fn system_heights(&self) -> Vec<f32> {
        (0..self.systems().len())
            .map(|k| self.placement(k).map_or(0.0, |p| p.height()))
            .collect()
    }

    fn put_on_sheets(&mut self, mut sheets: Sheets) {
        let heights = self.system_heights();
        sheets.sheets = paginate(self.style(), &sheets.frame, sheets.opening.1, &heights);
        if let Some(page) = &mut self.page {
            page.paper = Some(sheets);
        }
    }

    /// The pages after an edit changed the systems ([`Layout::rebreak`]). Returns whether the
    /// size of the music had to change, which cuts the whole song anew.
    pub(crate) fn update_sheets(&mut self, score: &Score) -> bool {
        self.make_sheets(score, page_text::lists_chords(self.style()))
    }

    /// The pages after a change of the song's information, which is in the title block.
    /// Returns what [`Layout::update_sheets`] does; nothing to do in the other views.
    pub fn update_opening(&mut self, score: &Score) -> bool {
        self.make_sheets(score, true)
    }

    fn make_sheets(&mut self, score: &Score, opening: bool) -> bool {
        let Some(mut sheets) = self.page.as_mut().and_then(|page| page.paper.take()) else {
            return false;
        };
        if opening {
            sheets.opening = page_text::opening(self, score, sheets.frame.width);
        }
        let needed = self.fullest_page(&sheets.frame, sheets.opening.1);
        let smaller = sheets.space_mm < self.style().staff_size / 4.0 - 1e-6;
        if needed > 1.0 || (smaller && needed < ROOM_TO_GROW) {
            self.set_paper(score);
            return true;
        }
        self.put_on_sheets(sheets);
        false
    }

    pub(crate) fn paper(&self) -> Option<&Sheets> {
        self.page.as_ref()?.paper.as_ref()
    }

    /// The pages; none unless [`Layout::set_paper`] made them.
    pub fn pages(&self) -> &[Sheet] {
        self.paper().map_or(&[], |paper| &paper.sheets)
    }

    /// The width and height of a page in staff spaces.
    pub fn page_size(&self) -> [f32; 2] {
        self.paper().map_or([0.0; 2], |paper| paper.frame.size)
    }

    /// How many millimetres a staff space is on the pages.
    pub fn space_mm(&self) -> f32 {
        self.paper().map_or(0.0, |paper| paper.space_mm)
    }

    /// Where system `index` is: its page, and its top left corner on that page.
    pub fn system_on_page(&self, index: usize) -> Option<(usize, [f32; 2])> {
        let paper = self.paper()?;
        let page = paper.sheets.partition_point(|s| s.systems.end <= index);
        let sheet = paper.sheets.get(page)?;
        let top = sheet.tops.get(index.checked_sub(sheet.systems.start)?)?;
        Some((page, [paper.frame.left, *top]))
    }

    /// Everything on page `page` that isn't music, from the page's top left corner: header
    /// and footer, the names of the tracks, the strokes between the systems, and on the first
    /// page the title block and the list of chords.
    pub fn page_text(&self, score: &Score, page: usize) -> DisplayList {
        let mut list = DisplayList::default();
        let Some(paper) = self.paper() else {
            return list;
        };
        let Some(sheet) = paper.sheets.get(page) else {
            return list;
        };
        let (style, frame) = (self.style(), &paper.frame);
        if page == 0 {
            list.append_at(&paper.opening.0, [frame.left, frame.first_top]);
        }
        let count = paper.sheets.len();
        let mut line = |texts, baseline| {
            Line {
                texts,
                baseline,
                page,
                count,
            }
            .draw(&mut list, style, &score.meta, frame);
        };
        if page > 0 || style.switch(Switch::HeaderFirstPage) {
            line(&style.header, frame.header);
        }
        line(&style.footer, frame.footer);
        for (index, top) in sheet.systems.clone().zip(&sheet.tops) {
            self.draw_names(score, index, [frame.left, *top], &mut list);
        }
        if style.switch(Switch::DivideSystems) {
            self.draw_dividers(sheet, frame.left, &mut list);
        }
        list
    }

    /// Draws two slanted strokes at the start of the staves, in the middle between every two
    /// systems of a sheet.
    fn draw_dividers(&self, sheet: &Sheet, left: f32, list: &mut DisplayList) {
        for (k, tops) in sheet.tops.windows(2).enumerate() {
            let above = sheet.systems.start + k;
            let (Some(placement), Some(below), &[top, next]) =
                (self.placement(above), self.systems().get(above + 1), tops)
            else {
                continue;
            };
            let middle = (top + placement.height() + next) / 2.0;
            let x = left + below.indent - DIVIDER_LEFT;
            let rise = (DIVIDER_HEIGHT - DIVIDER_APART - DIVIDER_THICKNESS) / 2.0;
            for y in [middle - DIVIDER_APART / 2.0, middle + DIVIDER_APART / 2.0] {
                let end = x + DIVIDER_WIDTH;
                list.beam(x, y + rise, end, y - rise, DIVIDER_THICKNESS, color::INK);
            }
        }
    }

    /// The characters in the texts of the pages that are drawn as `?`, because no font has
    /// them. Those that can't be seen anyway (control characters, what picks the look of an
    /// emoji) don't count.
    pub fn missing_characters(&self, score: &Score) -> BTreeSet<char> {
        let music = (0..self.column_count()).filter_map(|k| self.column(k));
        let mut found: BTreeSet<char> = music.flat_map(|c| &c.display.missing).copied().collect();
        for page in 0..self.pages().len() {
            found.extend(self.page_text(score, page).missing);
        }
        found.retain(|c| !c.is_control() && !matches!(c, '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}'));
        found
    }

    /// Draws page `page` with its top left corner at `at`: its texts and its systems.
    pub fn draw_page(&mut self, score: &Score, page: usize, at: [f32; 2], canvas: &mut dyn Canvas) {
        let text = self.page_text(score, page);
        crate::drawing::draw_list(&text, at, canvas);
        let Some(sheet) = self.pages().get(page).cloned() else {
            return;
        };
        for index in sheet.systems {
            if let Some((_, [x, y])) = self.system_on_page(index) {
                self.draw_system(score, index, [at[0] + x, at[1] + y], canvas);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/pages.rs"]
mod tests;
