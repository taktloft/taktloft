// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The handbook's pages in the search (Ctrl+K, #990): a page is found by the words of its title
// and description, a section by its heading, together with its page's title ("lyrics copy"
// finds "Copy lyrics"). The index is part of the app (ui/plugins/handbook-index.mjs), so the
// results show without a connection; the text of the pages isn't searched.

import type { Language } from "../i18n";

export interface HandbookPage {
  /** `how-to/lyrics`, without the language. */
  path: string;
  title: string;
  description: string;
  /** The section headings: text and anchor. */
  headings: [string, string][];
}

export type HandbookIndex = Record<Language, HandbookPage[]>;

export interface HandbookEntry {
  /** For `openHandbook`: the language's folder, the page and the section's anchor. */
  page: string;
  /** The page's title or the section's heading. */
  label: string;
  /** The page a section is on. */
  detail?: string;
  /** What the query is matched against, lower case. */
  terms: string;
}

const lower = (text: string) => text.toLocaleLowerCase();

const address = (language: Language, path: string) => (language === "en" ? path : `${language}/${path}`);

/** How many the handbook shows when `?` narrows the search to it: it has hundreds of sections,
 * and the list scrolls. */
export const HANDBOOK_ONLY = 50;

/** What a handbook result gains for the words it has whole, so that "takt" puts "Select a
 * bar" ("Einen Takt auswählen") above the many headings with "Taktloft". */
export function wholeWordPoints(label: string, words: string[]): number {
  const has = new Set(lower(label).split(/[^\p{L}\p{N}]+/u));
  return words.filter((word) => has.has(word)).length * 4;
}

/** The pages, in the handbook's order. */
export function pageEntries(index: HandbookIndex, language: Language): HandbookEntry[] {
  return index[language].map((page) => ({
    page: address(language, page.path),
    label: page.title,
    terms: lower(`${page.title} ${page.description}`),
  }));
}

/** The sections that can be found by the words: those with at least one of them in the heading
 * (a page's title alone doesn't list all its sections; the search wants the others in the
 * heading or the title). Without words all of them, for the recent list. */
export function sectionEntries(index: HandbookIndex, language: Language, words: string[]): HandbookEntry[] {
  return index[language].flatMap((page) =>
    page.headings
      .filter(([heading]) => words.length === 0 || words.some((word) => lower(heading).includes(word)))
      .map(([heading, anchor]) => ({
        page: `${address(language, page.path)}#${anchor}`,
        label: heading,
        detail: page.title,
        terms: lower(`${heading} ${page.title}`),
      })),
  );
}
