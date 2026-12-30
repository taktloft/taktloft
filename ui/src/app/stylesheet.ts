// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Page and style (#143, #146, #150): every setting of the stylesheet once, with its subject,
// its name and its control. The panel (pagestyle/) draws the list and the search (Ctrl+K)
// finds its entries. Also the user's own default, kept in localStorage like the other
// preferences: new songs start with it.
//
// A setting is one entry of STYLE_GROUPS; its key is one of the engine's (`StylesheetJson`).

import { STYLE_DEFAULTS, type StylesheetChange, type StylesheetJson } from "../bridge/api";
import { m } from "../i18n";

export type StyleKey = keyof StylesheetJson;
export type StyleSubject = "page" | "header" | "spacing" | "text" | "chords" | "notation";

/** The subjects, in the panel's order. */
export const STYLE_SUBJECTS: ReadonlyArray<{ id: StyleSubject; title: () => string }> = [
  { id: "page", title: () => m.styleSubjectPage() },
  { id: "header", title: () => m.styleSubjectHeader() },
  { id: "spacing", title: () => m.styleSubjectSpacing() },
  { id: "text", title: () => m.styleSubjectText() },
  { id: "chords", title: () => m.styleSubjectChords() },
  { id: "notation", title: () => m.styleSubjectNotation() },
];

type Option = [value: string, label: () => string];

export type StyleControl =
  /** `inverted`: the stylesheet says what is hidden, the switch what is shown. */
  | { kind: "switch"; inverted?: boolean }
  | { kind: "select"; options: Option[] }
  /** Buttons beside each other; `long` names them for tooltips and screen readers. */
  | { kind: "buttons"; options: Option[]; long?: Option[] }
  | { kind: "slider"; min: number; max: number; step: number; unit: "mm" | "spaces" | "percent" }
  | { kind: "text"; side: "left" | "center" | "right" }
  /** The paper's size, with width and height for the user's own. */
  | { kind: "paper" }
  | { kind: "orientation" }
  | { kind: "margins" }
  /** Which bars have a number, or none: two keys in one list. */
  | { kind: "barNumbers" }
  | { kind: "chordPlace" };

export interface StyleSetting {
  /** The key it changes (the first of several). */
  key: StyleKey;
  /** The other keys the control changes. */
  more?: StyleKey[];
  label: () => string;
  control: StyleControl;
  /** Only pages show it. */
  pages?: boolean;
  /** Does nothing with this style (another setting hides what it is about). */
  idle?: (style: StylesheetJson) => boolean;
}

export interface StyleGroup {
  subject: StyleSubject;
  title: () => string;
  settings: StyleSetting[];
}

const shown = (key: StyleKey, label: () => string, extra: Partial<StyleSetting> = {}): StyleSetting => ({ key, label, control: { kind: "switch" }, ...extra });
const hidden = (key: StyleKey, label: () => string): StyleSetting => ({ key, label, control: { kind: "switch", inverted: true } });
const size = (key: StyleKey, label: () => string, pages = false): StyleSetting => ({
  key,
  label,
  control: { kind: "slider", min: 50, max: 200, step: 5, unit: "percent" },
  pages,
});
const SIZES: Option[] = [
  ["small", () => m.styleSmallShort()],
  ["medium", () => m.styleMediumShort()],
  ["large", () => m.styleLargeShort()],
];
const SIZES_LONG: Option[] = [
  ["small", () => m.styleSmall()],
  ["medium", () => m.styleMedium()],
  ["large", () => m.styleLarge()],
];

const noDiagramsAbove = (s: StylesheetJson) => s.hideChordDiagrams || s.chordPlace === "list";
const noDiagrams = (s: StylesheetJson) => s.hideChordDiagrams && s.chordPlace === "above";

export const STYLE_GROUPS: readonly StyleGroup[] = [
  {
    subject: "page",
    title: () => m.stylePaper(),
    settings: [
      { key: "paper", more: ["paperWidth", "paperHeight"], label: () => m.stylePaperSize(), control: { kind: "paper" }, pages: true },
      { key: "landscape", label: () => m.styleOrientation(), control: { kind: "orientation" }, pages: true },
    ],
  },
  {
    subject: "page",
    title: () => m.styleMargins(),
    settings: [
      { key: "marginTop", more: ["marginBottom", "marginLeft", "marginRight"], label: () => m.styleMargins(), control: { kind: "margins" }, pages: true },
    ],
  },
  {
    subject: "page",
    title: () => m.styleTitleBlock(),
    settings: [
      shown("showTitle", () => m.styleShowTitle(), { pages: true }),
      shown("showArtist", () => m.styleShowArtist(), { pages: true }),
      shown("showAlbum", () => m.styleShowAlbum(), { pages: true }),
      shown("showCredits", () => m.styleShowCredits(), { pages: true }),
      shown("showTuning", () => m.styleShowTuning(), { pages: true }),
    ],
  },
  {
    subject: "page",
    title: () => m.styleMusicSize(),
    settings: [{ key: "staffSize", label: () => m.styleStaffSize(), control: { kind: "slider", min: 3, max: 12, step: 0.5, unit: "mm" }, pages: true }],
  },
  {
    subject: "header",
    title: () => m.styleHeader(),
    settings: [
      { key: "headerLeft", label: () => m.styleHeaderLeft(), control: { kind: "text", side: "left" }, pages: true },
      { key: "headerCenter", label: () => m.styleHeaderCenter(), control: { kind: "text", side: "center" }, pages: true },
      { key: "headerRight", label: () => m.styleHeaderRight(), control: { kind: "text", side: "right" }, pages: true },
      shown("headerFirstPage", () => m.styleHeaderFirstPage(), { pages: true }),
    ],
  },
  {
    subject: "header",
    title: () => m.styleFooter(),
    settings: [
      { key: "footerLeft", label: () => m.styleFooterLeft(), control: { kind: "text", side: "left" }, pages: true },
      { key: "footerCenter", label: () => m.styleFooterCenter(), control: { kind: "text", side: "center" }, pages: true },
      { key: "footerRight", label: () => m.styleFooterRight(), control: { kind: "text", side: "right" }, pages: true },
    ],
  },
  {
    subject: "spacing",
    title: () => m.styleDistances(),
    settings: [
      { key: "systemGap", label: () => m.styleSystemGap(), control: { kind: "slider", min: 0, max: 20, step: 0.5, unit: "spaces" } },
      { key: "trackDistance", label: () => m.styleTrackDistance(), control: { kind: "slider", min: 2, max: 20, step: 0.5, unit: "spaces" } },
      { key: "staffDistance", label: () => m.styleStaffDistance(), control: { kind: "slider", min: 2, max: 20, step: 0.5, unit: "spaces" } },
    ],
  },
  {
    subject: "spacing",
    title: () => m.styleSystems(),
    settings: [
      shown("stretchLastSystem", () => m.styleStretchLast()),
      shown("spreadSystems", () => m.styleSpreadSystems(), { pages: true }),
      shown("divideSystems", () => m.styleDivideSystems(), { pages: true }),
      {
        key: "trackNames",
        label: () => m.styleTrackNames(),
        control: {
          kind: "select",
          options: [
            ["first", () => m.styleTrackNamesFirst()],
            ["every", () => m.styleTrackNamesEvery()],
            ["never", () => m.styleTrackNamesNever()],
          ],
        },
        pages: true,
      },
    ],
  },
  {
    subject: "text",
    title: () => m.styleFonts(),
    settings: [
      {
        key: "font",
        label: () => m.styleFont(),
        control: {
          kind: "select",
          options: [
            ["sans", () => "Noto Sans"],
            ["serif", () => "Noto Serif"],
          ],
        },
      },
    ],
  },
  {
    subject: "text",
    title: () => m.styleSizes(),
    settings: [
      size("sizeTitle", () => m.styleSizeTitle(), true),
      size("sizeCredits", () => m.styleSizeCredits(), true),
      size("sizeSections", () => m.styleSizeSections()),
      size("sizeTempo", () => m.styleSizeTempo()),
      size("sizeFreeText", () => m.styleSizeFreeText()),
      size("sizeLyrics", () => m.styleSizeLyrics()),
      size("sizeChords", () => m.styleSizeChords()),
      size("sizeBarNumbers", () => m.styleSizeBarNumbers()),
      size("sizeTrackNames", () => m.styleSizeTrackNames(), true),
      size("sizeHeaderFooter", () => m.styleSizeHeaderFooter(), true),
    ],
  },
  {
    subject: "chords",
    title: () => m.styleChordWhere(),
    settings: [{ key: "chordPlace", label: () => m.styleChordPlace(), control: { kind: "chordPlace" } }],
  },
  {
    subject: "chords",
    title: () => m.styleChordSizes(),
    settings: [
      { key: "chordSize", label: () => m.styleChordSize(), control: { kind: "buttons", options: SIZES, long: SIZES_LONG }, idle: noDiagramsAbove },
      {
        key: "chordListSize",
        label: () => m.styleChordListSize(),
        control: { kind: "buttons", options: SIZES, long: SIZES_LONG },
        pages: true,
        idle: (s) => s.chordPlace === "above",
      },
    ],
  },
  {
    subject: "chords",
    title: () => m.styleChordStyle(),
    settings: [
      hidden("hideChordDiagrams", () => m.styleChordDiagrams()),
      shown("chordNames", () => m.styleChordNames()),
      shown("chordFingers", () => m.styleChordFingers(), { idle: noDiagrams }),
      shown("chordOpenMuted", () => m.styleChordOpenMuted(), { idle: noDiagrams }),
      {
        key: "chordFrets",
        label: () => m.styleChordFrets(),
        control: {
          kind: "select",
          options: [
            ["4", () => "4"],
            ["5", () => "5"],
            ["6", () => "6"],
          ],
        },
        idle: noDiagrams,
      },
      {
        key: "chordRepeat",
        label: () => m.styleChordRepeat(),
        control: {
          kind: "select",
          options: [
            ["diagram", () => m.styleRepeatDiagram()],
            ["name", () => m.styleRepeatName()],
            ["nothing", () => m.styleRepeatNothing()],
          ],
        },
      },
    ],
  },
  {
    subject: "notation",
    title: () => m.styleBars(),
    settings: [
      { key: "barNumbering", more: ["barNumbers"], label: () => m.styleBarNumbers(), control: { kind: "barNumbers" } },
      shown("commonTime", () => m.styleCommonTime()),
      shown("sectionFrame", () => m.styleSectionFrame()),
    ],
  },
  {
    subject: "notation",
    title: () => m.styleRhythm(),
    settings: [
      hidden("hideTabRhythm", () => m.styleTabRhythm()),
      shown("tabStems", () => m.styleTabStems()),
      shown("tabRests", () => m.styleTabRests()),
      shown("flatBeams", () => m.styleFlatBeams()),
      shown("feelMarks", () => m.styleFeelMarks()),
    ],
  },
  {
    subject: "notation",
    title: () => m.styleMarks(),
    settings: [
      hidden("hideTempo", () => m.styleTempo()),
      hidden("hideDynamics", () => m.styleDynamics()),
      shown("hairpins", () => m.styleHairpins(), { idle: (s) => s.hideDynamics }),
      shown("freeTexts", () => m.styleFreeTexts()),
      shown("lyrics", () => m.styleLyrics()),
      shown("pickStrokes", () => m.stylePickStrokes()),
    ],
  },
  {
    subject: "notation",
    title: () => m.styleTechniques(),
    settings: [
      shown("legatoLetters", () => m.styleLegatoLetters()),
      shown("techniqueLines", () => m.styleTechniqueLines()),
      {
        key: "pedalMarks",
        label: () => m.stylePedalMarks(),
        control: {
          kind: "select",
          options: [
            ["lines", () => m.stylePedalMarksLines()],
            ["classic", () => m.stylePedalMarksClassic()],
          ],
        },
      },
    ],
  },
  {
    subject: "notation",
    title: () => m.styleClefs(),
    settings: [
      {
        key: "clefChanges",
        label: () => m.styleClefChanges(),
        control: {
          kind: "select",
          options: [
            ["before", () => m.styleClefChangesBefore()],
            ["after", () => m.styleClefChangesAfter()],
          ],
        },
      },
      shown("guitarClefEight", () => m.styleGuitarClefEight()),
    ],
  },
  { subject: "notation", title: () => m.styleTab(), settings: [shown("tabClef", () => m.styleTabClef())] },
];

/** Every key a setting changes. */
export function keysOf(setting: StyleSetting): StyleKey[] {
  return [setting.key, ...(setting.more ?? [])];
}

export function subjectTitle(id: StyleSubject): string {
  return STYLE_SUBJECTS.find((s) => s.id === id)?.title() ?? id;
}

/** What the header and footer can say about the song (`%TITLE%`), in the order of the buttons. */
export const PAGE_FIELDS: ReadonlyArray<[field: string, label: () => string]> = [
  ["%TITLE%", () => m.styleFieldTitle()],
  ["%SUBTITLE%", () => m.styleFieldSubtitle()],
  ["%ARTIST%", () => m.styleFieldArtist()],
  ["%ALBUM%", () => m.styleFieldAlbum()],
  ["%WORDS%", () => m.styleFieldWords()],
  ["%MUSIC%", () => m.styleFieldMusic()],
  ["%TABBER%", () => m.styleFieldTabber()],
  ["%COPYRIGHT%", () => m.styleFieldCopyright()],
  ["%PAGE%", () => m.styleFieldPage()],
  ["%PAGES%", () => m.styleFieldPages()],
];

/** The settings whose name, group or subject has every word of `query`, by group. */
export function findSettings(query: string): StyleGroup[] {
  const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  const found: StyleGroup[] = [];
  for (const group of STYLE_GROUPS) {
    const place = `${subjectTitle(group.subject)} ${group.title()}`;
    const settings = group.settings.filter((setting) => {
      const text = `${setting.label()} ${place}`.toLocaleLowerCase();
      return words.every((word) => text.includes(word));
    });
    if (settings.length > 0) found.push({ ...group, settings });
  }
  return found;
}

// ---- The user's default --------------------------------------------------------------------

const DEFAULT_KEY = "stylesheetDefault";

/** The user's default stylesheet as JSON, or undefined if they never saved one. */
export function defaultStylesheetJson(): string | undefined {
  try {
    return localStorage.getItem(DEFAULT_KEY) ?? undefined;
  } catch {
    return undefined;
  }
}

export function saveDefaultStylesheet(style: StylesheetJson): void {
  try {
    localStorage.setItem(DEFAULT_KEY, JSON.stringify(style));
  } catch {
    // Only a preference.
  }
}

/** Taktloft's defaults with the user's own on top: only the settings this version knows, with
 *  values of the right type (another version may have saved them). */
export function withDefaults(json: string | undefined): StylesheetJson {
  let mine: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(json ?? "{}");
    if (typeof parsed === "object" && parsed !== null) mine = parsed as Record<string, unknown>;
  } catch {
    // Not a stylesheet: Taktloft's defaults.
  }
  const known = Object.entries(STYLE_DEFAULTS).map(([key, value]) => [key, typeof mine[key] === typeof value ? mine[key] : value]);
  return Object.fromEntries(known) as StylesheetJson;
}

/** What has to change for `keys` of `style` to be as in `target` (empty: nothing). */
export function changesTo(style: StylesheetJson, target: StylesheetJson, keys: readonly StyleKey[] = Object.keys(STYLE_DEFAULTS) as StyleKey[]): StylesheetChange {
  return Object.fromEntries(keys.filter((key) => style[key] !== target[key]).map((key) => [key, target[key]])) as StylesheetChange;
}

// ---- Opening the panel ---------------------------------------------------------------------

let opener: ((key?: StyleKey) => void) | null = null;

/** The panel's side: what `openPageStyle` runs. */
export function setPageStyleOpener(fn: (key?: StyleKey) => void): void {
  opener = fn;
}

/** Shows Page and style, at a setting if one is given. */
export function openPageStyle(key?: StyleKey): void {
  opener?.(key);
}
