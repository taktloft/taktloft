<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Issue #99: rework the inspector (proposal and mockups, 2026-11-26)

> The inspector panel is really crowded and hard to use. The user needs to scroll / expand
> categories endlessly before finding the one setting he is looking for.

This folder holds an analysis of today's inspector, three concepts with static mockups and a
recommendation. Nothing is built yet. The mockups are HTML/CSS in [`mockups/`](mockups/) with
the app's theme tokens (blue accent, light and dark), drawn over real screenshots of the app
with the demo song, in the same way as [`../../ui-redesign/`](../../ui-redesign/README.md).

## Today: measured

Demo song, window 1440 × 900, cursor on a note, every section open (the default; Taktloft
remembers what you fold). Measured with [`mockups/measure-current.mjs`](mockups/measure-current.mjs).

| | |
|---|---|
| Sections | 13 in 3 groups: Song (Information, Tracks, Add track, Master effects), Track (Track, Level and pan, Sound, Effects, Tuning), Selection (Beats, Notes, Bar, Groove) |
| Controls | 102 |
| Length | 3,575 px in a panel that shows 767 px: **4.7 screens** |
| A selection of several beats | the same 13 sections and 102 controls, values shown as mixed |

![Today's inspector cut into screens, with four typical settings marked](current-scroll-map.png)

Why it feels crowded:

1. **The order ignores the cursor.** The Song group always comes first, then the Track, and what
   the cursor is on comes last. The note's settings start on screen 3, the bar's time signature
   is on screen 4. You edit notes far more often than the song's title.
2. **One long list, everything open.** 13 sections are open by default; folding them helps
   only until the next one you need is folded too.
3. **Duplicates.** Level and pan, effects, the master effects and the track list are also in the
   mixer and the track overview, which are usually open below the score. These sections plus
   the song information (a rare edit) are about 1,060 px, a third of the length. Techniques, time and key signature are
   also in the edit palette.
4. **Wide labels, one control per row.** Labels sit left of the control and wrap ("Accent:
   accent, then heavy accent, then none"), so a 300 px panel holds about 25 settings per screen.
5. **No way to find a setting by name.** Tab goes through 85 stops to the bar's time signature.

## Three concepts

### A: Scope tabs (Note · Bar · Track · Song)

Four tabs at the top of the inspector, one per level. It opens on the tab for what the cursor
is on (a note: Note; a bar selected: Bar), the other tabs are one click away or
<kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>4</kbd> (free today). A breadcrumb shows where the cursor is
(Guitar 1 › Bar 1 › Beat 3 › String 6). A row of **pinned settings** (chips, right-click any
setting → Pin) stays on top of every tab. Rare settings (tenuto, trill, chord, lyrics) fold
into one-line rows that show their value. The Track tab shows level, pan and effects as one
summary line that opens the mixer, instead of repeating it.

| Note (light) | Note (dark) |
|---|---|
| ![A, Note tab](a-note-light.png) | ![A, Note tab, dark](a-note-dark.png) |

| Bar tab | Track tab |
|---|---|
| ![A, Bar tab](a-bar-light.png) | ![A, Track tab](a-track-light.png) |

- **Pro:** what you edit most is always on screen without scrolling; each tab is shorter than
  one screen. A familiar pattern (Logic's region/track inspector, Figma's context panel);
  maps onto the existing section groups (song, track, selection), so the code change is mostly
  layout. Pinned settings cover the "I always change tempo and capo" case.
- **Con:** settings of another level are one click away and hidden: you have to know that the
  time signature belongs to the bar. Tabs that follow the cursor can jump while you work
  (mitigation: switch only when the level changes, never while a control has focus).

### B: One-line summaries with search

Every section collapses to one line that shows its current values ("Time and key 4/4 E minor",
"Tuning, capo E A D G B E capo 0"). All four levels fit on one screen, in cursor order (note,
bar, track, song). Clicking a row (or its value) opens it **in place**; opening one closes the
last (accordion), so the list never grows long. A **search field** on top (<kbd>/</kbd> in the
inspector) filters to the live controls that match, with synonyms ("swing" finds Groove,
"bend" also finds the whammy bar), the matching command with its shortcut, and the handbook
page. Recently used settings sit under the field.

| Summaries (light) | Summaries (dark) |
|---|---|
| ![B, summaries](b-summary-light.png) | ![B, summaries, dark](b-summary-dark.png) |

| One group opened | Searching "bend" |
|---|---|
| ![B, Time and key open](b-open-light.png) | ![B, search](b-search-light.png) |

- **Pro:** everything is reachable in one click and you see the current values without opening
  anything, which also answers "what is set here?". Search scales to any number of settings
  (plugins, future features) and helps people who don't know where a setting lives.
- **Con:** every edit costs a click, also for the settings you change all the time (duration,
  techniques); the accordion means two groups can't be open together. Search needs a
  synonym list kept in the message catalog, in English and German.

### C: Compact two-column grid, selection first, no duplicates

Keeps one scrolling list but reorders and compacts it: what the cursor is on comes first
(note and beat, then bar, then track); the Song group leaves the inspector (song info to a
Song dialog, tracks to the track overview, master effects to the mixer); level, pan and
effects of the track move to the mixer only. Labels sit **above** their control in two
columns, techniques become toggle chips as in the edit palette.

| Grid (light) | Grid (dark) |
|---|---|
| ![C, grid](c-grid-light.png) | ![C, grid, dark](c-grid-dark.png) |

![C, scrolled to the track's tuning](c-tuning-light.png)

- **Pro:** the smallest change for users: still one panel, still the same sections, but note,
  beat and bar settings fit the first screen. No hidden settings, no extra clicks.
- **Con:** still scrolls for the track (≈ 360 px) and grows with every new feature; two
  columns are tight at the minimum panel width; moving song info and tracks out needs new homes
  (a Song dialog) and handbook changes.

## Clicks and scrolling

Cursor on a note, window 1440 × 900 (panel 767 px). Positions measured in the app and in the
mockups ([`mockups/render.mjs`](mockups/render.mjs) prints them).

| Setting | Today | A: scope tabs | B: summaries + search | C: compact grid |
|---|---|---|---|---|
| Beat's tuplet | scroll 1,200 px | visible | 1 click | visible |
| Note's bend | scroll 1,980 px | visible | 1 click | visible |
| Bar's time signature | scroll 2,200 px | 1 click (<kbd>Alt</kbd>+<kbd>2</kbd>) | 1 click | visible |
| Track's tuning | scroll 1,050 px | 1 click (<kbd>Alt</kbd>+<kbd>3</kbd>) | 1 click | scroll 360 px |
| Keyboard to the time signature | 85 × Tab | Alt+2, 4 × Tab | / "time" Enter | ≈ 36 × Tab |
| Inspector length | 3,575 px | ≤ 767 px per tab | ≈ 720 px, all closed | ≈ 1,300 px (estimate) |

![Today and the three concepts side by side](compare-light.png)

## Recommendation

**A, built with C's density and B's search field**, in two steps:

1. **Scope tabs with the compact layout** (A + C): tabs Note · Bar · Track · Song that follow
   the cursor's level, pinned settings, labels-above-value two-column grid inside each tab, and
   the duplicates removed (level, pan, effects and the master go to the mixer, the track list
   to the track overview). This removes all scrolling for the note and bar, the most common
   case, and reuses today's section registry (`ui/src/shell/registry.ts`: groups become tabs).
2. **Search** (B) once the tabs exist: <kbd>/</kbd> in the inspector filters across all tabs
   and jumps to the tab that holds the match. It can share an index with a command search
   (<kbd>Ctrl</kbd>+<kbd>K</kbd>, proposed in the UI redesign, not built yet).

B's summary rows are worth keeping for the rare groups inside a tab (chord, lyrics, groove,
the track's own meter): they show their value folded, as in the mockups of A.

## Open questions for the owner

1. Should the tab follow the cursor automatically, or only when the inspector is opened? (A
   follows on level change; you may prefer it to stay on what you chose.)
2. May the Song group leave the inspector: song info to a Song dialog (File → Song
   information), tracks to the track overview, master effects to the mixer?
3. Pinned settings: a fixed default (tempo, capo, palm mute), per user, or per song?
4. Is <kbd>Alt</kbd>+<kbd>1</kbd>…<kbd>4</kbd> fine for the tabs, and <kbd>/</kbd> for search
   (no conflicts in `ui/src/keymap.json` today)?
5. The edit palette also has techniques and time/key signature: keep both (palette = quick
   toggle, inspector = all options), or slim one down?

## Files

- [`mockups/measure-current.mjs`](mockups/measure-current.mjs): measures today's inspector and
  takes the `current-*` screenshots (needs `tools/devserver` with the demo song).
- [`mockups/render.mjs`](mockups/render.mjs): renders every mockup to PNG (deviceScaleFactor 2).
- `mockups/a-scopes.html`, `b-find.html`, `c-grid.html` (one page per concept, states via
  `?state=`, theme via `?theme=`), `current-map.html`, `compare.html`, `base.css`, `frame.js`.
- Screenshots: `current-window-light.png`, `current-window-dark.png`,
  `current-inspector-full.png` (today's inspector at full length), `current-scroll-map.png`,
  `a-*.png`, `b-*.png`, `c-*.png`, `compare-light.png`.
