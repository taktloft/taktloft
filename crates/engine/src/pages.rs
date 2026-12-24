// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The view on paper (#143): which pages' texts (title block, chords, header, footer, track
//! names) the UI holds, and which of them an edit changes. The pages themselves are the
//! layout's (`layout::pages`).

use layout::Sheet;

use crate::{Engine, ViewMode};

impl Engine {
    /// The pages the columns are on whose texts the UI doesn't have yet; they count as sent
    /// from now on.
    pub(crate) fn pages_to_send(&mut self, columns: &[usize]) -> Vec<usize> {
        if self.mode != ViewMode::Paper {
            return Vec::new();
        }
        self.sent_pages.resize(self.layout.pages().len(), false);
        let mut pages = self.pages_of(columns);
        pages.retain(|&page| !std::mem::replace(&mut self.sent_pages[page], true));
        pages
    }

    fn pages_of(&self, columns: &[usize]) -> Vec<usize> {
        let mut pages: Vec<usize> = columns
            .iter()
            .filter_map(|&index| self.layout.system_of(index))
            .filter_map(|(system, _)| Some(self.layout.system_on_page(system)?.0))
            .collect();
        pages.sort_unstable();
        pages.dedup();
        pages
    }

    /// The pages whose texts the UI has to get again after an edit: `before` are the sheets
    /// as they were, `columns` what the edit changed, `all` whether the song's information
    /// did.
    pub(crate) fn changed_pages(
        &mut self,
        before: &[Sheet],
        columns: &[usize],
        all: bool,
    ) -> Vec<usize> {
        let mut pages = self.pages_to_send(columns);
        let sheets = self.layout.pages();
        let style = &self.document.score().stylesheet;
        let mut texts = style.header.iter().chain(&style.footer);
        let counted = sheets.len() != before.len() && texts.any(|text| text.contains("%PAGES%"));
        // The names of the tracks stand beside the staves of their systems, and the list of
        // chords on the first page can change with any bar.
        let touched = self.pages_of(columns);
        for (page, sheet) in sheets.iter().enumerate() {
            let changed = all
                || counted
                || before.get(page) != Some(sheet)
                || touched.contains(&page)
                || (page == 0 && !columns.is_empty());
            if changed && self.sent_pages[page] && !pages.contains(&page) {
                pages.push(page);
            }
        }
        pages
    }
}
