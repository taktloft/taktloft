<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Issues #99 and #106: one place for the note, and a search for everything (2026-11-26)

The owner's decisions on the first round ([`../README.md`](../README.md)):

1. Inspector: concept A (scope tabs Note · Bar · Track · Song) is liked.
2. The edit palette and the inspector's **Note** level are to be **merged**: "they are very
   similar except for a few additional buttons in the edit view".
3. A **global search** on top of the window ("like VS Code"), <kbd>Ctrl</kbd>+<kbd>K</kbd>, over
   everything: commands with their keys, every inspector setting, preferences, panels, handbook
   pages, and go to sections, bars and tracks.

Issue #106 adds: the panel highlights what the selected notes have (note value, dynamic,
techniques) in the primary colour, and **More…** opens the rest of the techniques in place
(with **Less…**) instead of jumping to the inspector.

This folder has three ways to merge the two (M1, M2, M3), the search, a mapping of every
control and a recommendation. Nothing is built. Mockups are HTML over real screenshots of the
app with the demo song ([`mockups/`](mockups/); `backgrounds.mjs` takes the screenshots,
`render.mjs` the PNGs), with the app's theme tokens.

## What the two hold today

The palette (`ui/src/palette/`, left, 220 px, <kbd>F2</kbd>) and the inspector's Selection
group (`ui/src/inspector/edit-sections.tsx`, right, 300 px, <kbd>F6</kbd>) overlap almost
completely for the note:

- **Both:** note value, dots, tuplet (3), rest, dynamic, palm mute, let ring, dead, ghost,
  vibrato, hammer/pull, slide, bend, accent, harmonic.
- **Palette only:** double dot, 5- and 7-tuplets, tie, voices 1–4, tremolo picking, strum
  down/up, beat shorter/longer/insert/delete, bar insert/delete/duplicate, section on/off, time
  and key signature drop-downs, clipboard, undo/redo. These are mostly **actions**, not
  properties.
- **Inspector only:** the **kinds** (slide shift/legato, harmonic natural/artificial/pinch,
  accent/heavy, bend preset and amount, the bend editor, whammy bar), tapped, tied, staccato,
  tenuto, chord, lyrics, and mixed values for a selection.
- Neither shows **state** in the palette: its buttons are commands, so you can't see that the
  note already has palm mute (#106).

So the merged panel is: palette-style tiles **with state**, plus the inspector's kinds as rows
that appear when they matter, plus one row of actions.

## M1: One panel. The palette is the inspector's Note tab (recommended)

The inspector keeps concept A's tabs; its **Note** tab is the palette, rebuilt as properties.
The palette's column on the left disappears and the score gets its 221 px.

| Note tab (light) | Note tab (dark) |
|---|---|
| ![M1, Note tab](m1-note-light.png) | ![M1, Note tab, dark](m1-note-dark.png) |

| More ▾ opened in place (#106) | Six beats selected (mixed values) |
|---|---|
| ![M1, More opened](m1-more-light.png) | ![M1, mixed](m1-mixed-light.png) |

![M1, Bar tab with the palette's bar tools](m1-bar-light.png)

Top to bottom in the Note tab (300 px wide, fits 767 px with room to spare):

1. Tabs Note · Bar · Track · Song, breadcrumb (Guitar 1 › Bar 1 › Beat 3 › String 6).
2. **Action row:** + Beat, − Beat, copy, cut, paste ▾ (insert, merge, special). Undo and redo
   stay in the toolbar.
3. **Note value** (7 values; dots, 3/5/7, rest, tie), with <kbd>−</kbd> <kbd>+</kbd> for
   shorter/longer in the heading.
4. **Voice** 1–4 and **Strum** ↓ ↑ on one line; **Dynamic** ppp … fff.
5. **Technique**: 11 tiles + **More ▾**. More slides the group open in place (11 more: tapped,
   tied, staccato, tenuto, heavy accent, artificial and pinch harmonic, pre-bend, release,
   whammy, dip) and ends with **Less ▴**; Taktloft remembers open or closed.
6. **Details**: a row per active technique that has a kind (Slide: Shift | Legato; Harmonic:
   natural/artificial/pinch; Accent: accent/heavy), then Bend (preset + **Edit…** <kbd>⇧B</kbd>,
   the bend editor). Rare groups fold to one line with their value: "Harmonic, whammy, grace",
   Chord (E5), Lyrics (line 1: "Up").

**Bar tab:** the palette's bar tools move here: Insert, Delete, Duplicate as actions; time
signature (fields + presets), key, "applies to", tempo, section (letter, name, × removes),
triplet feel, repeats and jumps; groove and the track's own meter fold.

**Keys:** <kbd>F2</kbd> and <kbd>F6</kbd> both show the panel (F2 on the Note tab);
<kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>4</kbd> switch tabs (free in `keymap.json`). Inside a tab each
group stays one toolbar as today (arrows move between tiles, Tab to the next group, Esc back to
the score); tiles keep `aria-pressed`, so screen readers hear "Palm mute, pressed". Every tile
keeps its single-key command in the score (P, I, X, S, B …), so keyboard users rarely need the
panel at all.

- **Pro:** one place for everything about the note; no duplicates to keep in sync; the score
  is 221 px wider in the default layout; the palette's buttons finally show state (#106); the
  kinds appear right under the tile that turned them on.
- **Pro:** reuses what exists: the inspector's section registry gets a `note` group whose
  sections are the palette's groups; `PaletteButton` gets `pressed` and `mixed` from the
  inspection JSON (`NotesJson`, `BeatsJson`), which already reports mixed values.
- **Con:** while the Bar, Track or Song tab is open, the note tools are one click (or
  <kbd>Alt</kbd>+<kbd>1</kbd>) away. Mitigation: the tab follows the cursor's level (concept A),
  and the Focus layout's edit bar stays.
- **Con:** people who close the inspector to get room lose the note tiles; they have the keys,
  the Focus bar, and can dock the panel left.

## M2: Two panels, one source

The palette stays on the left and becomes the only place for the note (state highlighted, a
few detail rows, More in place); the inspector on the right keeps Bar · Track · Song.

![M2: note on the left, bar/track/song on the right](m2-two-panels-light.png)

- **Pro:** the smallest change to the layout people know; note and bar settings visible at the
  same time.
- **Con:** two panels to open, dock and remember; the score stays 221 px narrower; the
  details (slide kind, bend, chord, lyrics) are cramped in 221 px (labels shortened); the
  inspector's tabs no longer cover all levels, so "where is X" has two answers.

## M3: Context bar above the score + details in the inspector

The common note tools become one horizontal bar at the top of the score (the same bar the Focus
layout floats today), with state; voice and dynamic as drop-downs; **More ▴** drops the rest
down. The inspector's Note tab keeps only the details (what is active with its kind, then the
value rows).

![M3: context bar and a details-only Note tab](m3-context-bar-light.png)

- **Pro:** the tools sit next to the notes; one design for Studio and Focus.
- **Con:** takes 42 px of score height; at 1440 px it already needs drop-downs and More, and
  gets worse with the inspector wider or a smaller window; the note is split again (quick
  tools at the top, kinds on the right), which is what the owner wants to end.

## Mapping: every control and its new place

"Tab" means the merged panel's Note tab in M1, the left panel in M2. Keys stay as in
`keymap.json`.

| Control today | Where | M1 / M2 | M3 |
|---|---|---|---|
| Note values (7), shorter/longer | palette; inspector "Value" | Note value tiles; − + in its heading | context bar (6) |
| Dot, double dot | palette; inspector "Dots" | tiles (state) | bar (dot); double dot in More |
| Tuplets 3, 5, 7 | palette (3 also inspector) | tiles | bar (3); 5, 7 in Note tab "Tuplet" |
| Rest, tie | palette; inspector "Rest" | tiles (state) | bar |
| Voices 1–4 | palette | Voice tiles | bar drop-down "V1" |
| Dynamics ppp…fff | palette; inspector "Dynamic" | Dynamic tiles | bar drop-down |
| Palm mute, let ring, dead, ghost, H/P, slide, bend, vibrato | palette; inspector checks | Technique tiles | bar tiles |
| Accent, harmonic, tremolo picking | palette | Technique tiles; kind as Details row | More drop-down; kind in Note tab |
| Tapped, tied, staccato, tenuto | inspector checks | More (in place) | More drop-down |
| Accent kind (accent / heavy) | inspector select | Details row when on; "Heavy acc." in More | Note tab row |
| Slide kind (shift / legato) | inspector select | Details row when Slide is on | Note tab row |
| Harmonic kind (natural / artificial / pinch) | inspector select | Details row when on; "Art. harm.", "Pinch harm." in More | Note tab row |
| Bend preset, amount, Edit bend… | inspector | Details: Bend + Edit… (⇧B) | Note tab |
| Whammy bar preset, Edit whammy… | inspector (beat) | folded "Harmonic, whammy, grace"; Whammy, Dip in More | Note tab |
| Strum down / up | palette | Strum tiles next to Voice | More drop-down |
| More… (opened the inspector) | palette | opens in place, Less… (#106) | drop-down |
| Insert / delete beat | palette | action row + Beat / − Beat | bar + − |
| Copy, cut, paste, paste insert/merge/special | palette | action row (paste ▾) | Edit menu, keys |
| Undo, redo | palette | toolbar only (already there) | toolbar |
| Insert / delete / duplicate bar | palette | Bar tab action row | Bar tab |
| Section on/off | palette | Bar tab: Section row (× removes) | Bar tab |
| Time and key signature | palette drop-downs; inspector Bar | Bar tab only | Bar tab |
| Chord | inspector (beat) | folded row "Chord E5" | Note tab |
| Lyrics | inspector (beat) | folded row "Lyrics" | Note tab |
| Tempo, repeats, jumps, triplet feel, groove, meter | inspector Bar, Groove | Bar tab | Bar tab |

## Selections: same, mixed, single notes

- **Same for all** selected: solid primary (as today's pressed buttons: `--pressed` fill,
  `--pressed-border`, `--primary-text`).
- **Mixed:** dashed primary border, half filled, with a count (*mf* 4, *f* 2, palm mute
  "3/6"); the heading says "mixed"; selects show "mixed" as today. A click on a mixed tile gives
  it to all, a second click takes it from all. The breadcrumb says what is selected: "Beats 3–8
  · 6 beats · 18 notes".
- **Alt+drag (single notes, #104):** note settings (techniques, kinds, bend) reach only those
  notes; beat settings (value, dynamic, voice, strum, tuplet) reach their beats, and those
  headings say so ("Note value · 4 beats").

## Focus layout

M1 and M2 leave Focus as it is: its floating edit bar (`focusItems()`) is a subset of the Note
tab and should get the same state highlighting, so a note looks the same in both layouts.
More… on the Focus bar opens the Note tab as a floating popover instead of switching to
Studio. In M3 the context bar and the Focus bar are one component.

## Global search (Ctrl+K)

The song title in the title bar becomes the search field ("Demo — Search commands, settings,
bars, tracks… Ctrl K", visible in every mockup above). <kbd>Ctrl</kbd>+<kbd>K</kbd> or a click
opens it over the window.

| Mixed results ("bar 17") | Settings only ("@acc", dark) | Empty, German |
|---|---|---|
| ![Search, mixed](search-mixed-light.png) | ![Search, @ prefix](search-prefix-dark.png) | ![Search, empty, German](search-empty-de-light.png) |

- **Groups:** Go to (bars, sections), Commands (with their key chips), Settings (with their
  place: "Inspector › Bar › Signatures" and the current value), Preferences (the settings
  dialog), Panels (with F-key), Handbook (opens the page). Matches are marked.
- **Prefixes:** `>` commands, `@` settings and preferences, `:` bars and sections (`:17`,
  `:B`, `:verse`), `#` tracks, `?` handbook; also as filter chips under the field.
  <kbd>Backspace</kbd> on an empty query removes the prefix.
- **Empty:** recently used results, the panels, and a reminder of the prefixes.
- **Keys:** <kbd>↑</kbd>/<kbd>↓</kbd> choose, <kbd>Tab</kbd> next group, <kbd>Enter</kbd> does
  it, <kbd>Esc</kbd> closes and returns focus where it was.
- **Enter does:** a command → runs it (on the score's selection); a setting → opens the
  inspector, its tab (and More, if the setting is there), focuses the control and flashes it;
  a preference → opens the settings dialog at it; a bar or section → scrolls there and puts the
  cursor on its first beat; a track → selects it in the score (same as a click in the track
  list); a panel → shows and focuses it; a handbook page → opens it.
- **Source:** commands from `keymap.json` and the message catalog (`cmd*`), settings from
  the section registry (each section lists its fields with a message key and a path), bars,
  sections and tracks from the song, pages from the handbook's index. Synonyms in the catalog
  (English and German) let "swing" find Groove.

## Recommendation

**M1**, built in this order:

1. Palette tiles show state and mixed values (#106 part 1), and More opens in place (#106
   part 2). Useful on its own, also for the Focus bar.
2. Inspector tabs (concept A) with the Note tab built from the palette's groups plus the
   detail rows; the palette panel and the inspector's Selection group are removed; bar tools
   move to the Bar tab. Handbook pages for the palette and inspector are rewritten together.
3. Global search, sharing one index of commands and settings.

M2 is the fallback if the owner wants note and bar visible at once; M3 is not recommended
(it splits the note again and costs score height).

## Open questions for the owner

1. Name of the merged panel: keep "Inspector" (F6, F2 opens its Note tab), or call it "Edit"?
2. Highlight style: the soft pressed style shown here, or a solid primary fill with white
   text (stronger, but heavy with five active tiles)?
3. Should the tab follow the cursor's level, or stay where you put it?
4. Undo and redo leave the panel (they are in the toolbar): fine?
5. The Focus bar's More…: popover with the Note tab (proposed), or switch to Studio as today?
6. Search: should results also include notes by fret or lyrics text ("find 'stairs'")?

## Files

- `mockups/m1-one-panel.html` (states `note`, `more`, `mixed`, `bar`, and the search states
  `search`, `prefix`, `empty`), `m2-two-panels.html`, `m3-context-bar.html`, `merge.css`,
  `frame.js` (theme, state, background), `render.mjs`, `backgrounds.mjs`; the shared tokens
  are `../mockups/base.css`.
- `bg/`: window screenshots of the demo song the mockups are drawn over.
