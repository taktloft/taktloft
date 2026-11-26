<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Issue 95: telling the tracks apart (three mockups, 2026-11-25)

The request: separate the tracks of different instruments clearly, make it obvious at all times
which notation and tab staves belong to which track (by name), and keep that information
visible while scrolling vertically. Mockups only; nothing is implemented.

## How it looks now

![Now, horizontal view, scrolled](current-scrolled.png)

The engine draws every shown track as notation staff plus tab staff, one below the other, with
only whitespace between the tracks (`crates/layout`, one system per song in the horizontal
view; in the page view each system holds all tracks). **No track name is drawn anywhere in the
score**, and there is no bracket or other grouping, so after scrolling a little (or scrolling
right, where even the clef is gone) you cannot tell Guitar 2 from Bass. The names exist only
in the Inspector, the mixer and the track menu. Other states: `current.png`,
`current-page.png`, `current-page-scrolled.png`, `current-dark.png` and the other `-dark`
variants.

For comparison (`knowledge/guitar-pro-8-interface.md`, research of 2026-11-19): Guitar Pro shows
the full track name left of the first system, abbreviated left of later systems. Like Taktloft
now, that scrolls away.

## Common ground

- **Colour per track**: four hues for the demo (blue, teal, amber, violet), picked from the
  track's index and chosen for AA contrast against both themes (light/dark variants). They are
  separate from the accent colour, which stays for selection and the cursor. Colour is never the
  only cue: the name is always written.
- **Instrument icon** from the existing Lucide set (guitar, drum).
- **Sticky behaviour** (all three): when the top of a track is scrolled out, its label stays at
  the top edge of the visible part of that track and is pushed up by the next track's label (like
  a sticky table header). Screenshots `option-N-scrolled*.png` show Guitar 2 pinned while its
  notation staff is already gone.
- The mockups are real screenshots of the demo song (`raw/`, made with `ui/scripts`-style
  Playwright at 2x) with the proposal drawn over them in HTML/CSS (`mockups/*.html`, re-render
  with `node mockups/render.mjs`). Geometry comes from the engine's layout (`raw/geometry.json`).

## Option 1: track header column

![Option 1](option-1.png)
![Option 1, scrolled](option-1-scrolled.png)
![Option 1, page view, scrolled](option-1-page-scrolled.png)

A 132 px column at the left edge of the score, one cell per track: instrument icon, full name,
kind and strings, a 4 px colour stripe and a tint of the track colour. The column does not
scroll horizontally, so the names stay when you scroll right; vertically the cell follows its
track and the name sticks to the top of the visible part. Hairlines in the track colour cross
the score at the track boundaries. In the page view the column repeats for every system (full
names, since the column is always there). Dark: `option-1-dark.png`, `option-1-scrolled-dark.png`,
`option-1-page-dark.png`.

- Pro: the most explicit and readable; room for more per-track controls later (mute, solo,
  visibility, as in GP's global view and DAW track headers); the layout is familiar from DAWs.
- Pro: names are visible even when scrolled horizontally and in any zoom.
- Con: costs 132 px of width permanently (the score is laid out for the narrower area; on a small
  window or in Focus layout this hurts); duplicates the track list.
- Implementation: a DOM overlay beside the canvas (Solid component) fed with the engine's per-track
  vertical extents (new field in the layout output: track index to top/bottom per system) and the
  view's scroll; the canvas width becomes `width - column`. No WebGL changes. Effort: medium (about 2
  days incl. page view, resizing, tests, handbook, German strings).

## Option 2: tinted bands with a pinned name tab

![Option 2](option-2.png)
![Option 2, scrolled](option-2-scrolled.png)
![Option 2, page view](option-2-page.png)

Every track gets a band: a 4 px colour stripe on the left, a 2 px line in the track colour at its
top edge and, for every second track, a faint tint of the track colour behind the staves. The name
sits in a small coloured tab hanging from the top line at the left (icon plus name); when the line
scrolls out, the tab stays at the top edge of the viewport until the band ends. Dark:
`option-2-dark.png`, `option-2-scrolled-dark.png`.

- Pro: takes no width and almost no height; the least intrusive, close to the current look.
- Pro: strong grouping by colour; tab and band make the extent of a track obvious.
- Con: the tab can cover notes at the left edge when pinned (it is 22 px high; in the horizontal
  view it sits over the first bar after scrolling); names are short-lived on screen when the
  track's band is tall; alternating tints must stay subtle to keep AA contrast of the ink.
- Implementation: tints and lines can be drawn in the WebGL renderer (rectangles behind the
  ink); the tab is a DOM overlay or a text sprite (names need the UI font; the renderer draws only
  Bravura and score text). Easiest as DOM overlay with the same per-track extents as option 1.
  Effort: small to medium (about 1.5 days).

## Option 3: lane bars between the tracks and a bracket

![Option 3](option-3.png)
![Option 3, scrolled](option-3-scrolled.png)
![Option 3, page view](option-3-page.png)

A full-width bar (24 px) with icon, name and "Notation + Tab" in front of each track, like a DAW
lane header or a table's group row, with the track colour as stripe and tint. Notation and tab
of the same track are joined by an engraved bracket in the left margin (as in printed scores for
a group of staves). When scrolling, the bar of the visible track pins to the top and is pushed
off by the next one. The bar sits in the blank space the layout already leaves between tracks
(the first adds about 24 px at the top of a system), so the score hardly moves. Dark:
`option-3-dark.png`, `option-3-scrolled-dark.png`.

- Pro: closest to the music itself (the bracket is real notation) and the most legible separation:
  a hard horizontal break between instruments; the name is wide and uncramped; works unchanged at
  any width.
- Pro: the bar is a natural place for per-track actions later (collapse a track, menu).
- Con: costs vertical space (24 px per track and system, less if the whitespace between tracks is
  reduced); the pinned bar permanently covers 24 px at the top while scrolling; in the horizontal
  view the bracket scrolls away (the bar does not).
- Implementation: the engine reserves the bar's height in the layout (`crates/layout`) and emits
  the bracket as notation geometry (WebGL, with print/export for free); the bar content and its
  pinning are a DOM overlay. Effort: largest (about 3 days; layout change, tests in
  `crates/layout`, export).

## Page view and dark mode

All options were mocked in both views and both themes. In the page view each system repeats the
marking; option 1 keeps the column, option 2 repeats tab and line, option 3 repeats the lane
bars (abbreviated names are possible, as in GP, but not needed for 4 tracks). Dark mode uses the
lighter track hues from the same token set. The files are named
`option-N[-page][-scrolled][-dark].png`.

## Recommendation

**Option 1** if horizontal space is not scarce: it answers all three requirements literally (clear
separation, names at all times, independent of both scroll directions) and prepares per-track
controls. **Option 3** is the best choice if you want the result to look like music notation and
print/export with it. **Option 2** is the cheap first step and fits the Focus layout, but its
name tab is the weakest answer to "easily distinguishable at all times". My pick: option 1, with
the colour stripe and hairlines of option 2 inside the score (small and compatible), and the
column collapsible to icons (44 px) in Focus layout. Please choose; I will implement it with the
handbook, message catalog (en/de) and Playwright checks afterwards.

## Files

`current*.png` (now), `option-N*.png` (mockups), `mockups/` (HTML sources, `render.mjs`), `raw/`
(demo song screenshots used as base, geometry).
