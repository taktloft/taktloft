// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages of a song, or of a choice of its tracks, away from the view: for print (#151),
//! PDF (#152) and their preview. All three draw the same pages, those of the view on paper
//! (`layout::Layout::set_paper`), in black.
//!
//! A [`Printout`] has its own copy of the song and its own layout, so it can be made and drawn
//! on any thread while the song is being edited.

use layout::svg::{PAPER, Svg};
use layout::{Checks, Layout, Options};
use model::Score;

/// A song, or a part of it, laid out on pages.
pub struct Printout {
    score: Score,
    layout: Layout,
}

impl Printout {
    /// Lays out the tracks with these indices (`None`: all of them).
    pub fn new(score: Score, tracks: Option<Vec<usize>>) -> Printout {
        let options = Options {
            tracks,
            // Paper shows the music, not what may be wrong with it.
            checks: Checks::NONE,
            ..Options::default()
        };
        let mut layout = Layout::new(&score, options);
        layout.set_paper(&score);
        Printout { score, layout }
    }

    pub fn page_count(&self) -> usize {
        self.layout.pages().len()
    }

    /// The width and height of a page in millimetres.
    pub fn page_mm(&self) -> [f32; 2] {
        let (width, height) = self.score.stylesheet.page_mm();
        [width, height]
    }

    /// The characters in the texts that no font has: the pages show `?` for them.
    pub fn missing_characters(&self) -> Vec<char> {
        let found = self.layout.missing_characters(&self.score);
        found.into_iter().collect()
    }

    /// Page `page` as an SVG drawing; `None` if there is no such page.
    pub fn svg(&mut self, page: usize) -> Option<String> {
        if page >= self.page_count() {
            return None;
        }
        let [width, height] = self.layout.page_size();
        let mut svg = Svg::new(PAPER);
        self.layout.draw_page(&self.score, page, [0.0; 2], &mut svg);
        Some(svg.finish(width, height))
    }

    /// The pages as a PDF file. `progress` is called after each page with how many are done;
    /// when it returns `false`, the file is given up and the answer is `None`.
    pub fn pdf(
        &mut self,
        mut progress: impl FnMut(usize) -> bool,
    ) -> Result<Option<Vec<u8>>, pdf::Error> {
        let info = pdf::Info {
            title: self.score.meta.title.clone(),
            author: self.score.meta.artist.clone(),
        };
        let mut file = pdf::PdfFile::new(&PAPER, info);
        for page in 0..self.page_count() {
            let (size, space_mm) = (self.layout.page_size(), self.layout.space_mm());
            file.page(size, space_mm, |canvas| {
                self.layout.draw_page(&self.score, page, [0.0; 2], canvas);
            });
            if !progress(page + 1) {
                return Ok(None);
            }
        }
        file.finish().map(Some)
    }
}

#[cfg(test)]
#[path = "printout_tests.rs"]
mod tests;
