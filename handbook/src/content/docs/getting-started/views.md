---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The two views
description: Show a song as one long line or as lines below each other, scroll, and what the score shows.
sidebar:
  order: 5
---

Press <kbd>V</kbd> (or **Page view** in the transport) to switch between the two views. The bar
you are working on stays in view, and Taktloft remembers your choice.

- **Horizontal view:** the whole song is one long line. Every bar has the width its notes need,
  and nothing moves when you change a bar except the bars after it: the view for editing and
  playing along.
- **Page view:** the song is broken into lines (systems) that fill the width of the window, one
  below the other, like a printed score.

## Scrolling

- **Mouse wheel:** over the score, sideways in the horizontal view and up and down in the page
  view; over the [track names](#track-names), always up and down. <kbd>Shift</kbd> inverts it.
  <kbd>Ctrl</kbd>+wheel zooms.
- **Touchpad** (two fingers on a laptop): scrolling always follows your fingers, sideways or up
  and down, over the score and the names alike, in the score, the track overview, the drum grid
  and the automation panel. <kbd>Shift</kbd> changes nothing there; the page view scrolls up and
  down only. Taktloft tells a touchpad from a mouse wheel by the size and direction of the steps,
  so a mouse with very fine steps may be taken for a touchpad.
- **Scrollbars** at the right and bottom edge appear when the song doesn't fit the window. Drag
  the handle, or click beside it to move by almost a screen; a focused scrollbar takes the arrow
  keys, <kbd>Page Up</kbd>/<kbd>Page Down</kbd>, <kbd>Home</kbd> and <kbd>End</kbd>.
- The track overview, the drum grid and the automation panel scroll by the same rule: over their
  names up and down, over their bars sideways.

While the song plays: [Scroll while it plays](/getting-started/play/#scroll-while-it-plays).

## The page view

- Each line is stretched to end at the right edge; the last line only a little. Taktloft chooses
  the line breaks for the whole song together, so that no line is much wider spaced than its
  neighbours and the last one isn't left with a single bar where that can be helped.
- Each line is as high as its notes and marks need: a line with chord diagrams and lyrics takes
  more room than one without.
- Every line starts with the clef and the key signature; the time signature appears where it
  changes. Endings and ties carry on into the next line.
- Bar numbers stand above every bar, unless the [stylesheet](/how-to/stylesheet/#notation)
  switches them off.
- Resize the window or zoom, and the lines are broken again.
- The arrow keys move on into the next line; while the song plays, the view scrolls to the line
  that plays.

The page view is one continuous scroll. Paper pages with margins and page breaks, and printing,
are on the roadmap ([#143](https://github.com/taktloft/taktloft/issues/143),
[#151](https://github.com/taktloft/taktloft/issues/151)).

## Track names

A column at the left edge of the score names the track of every staff: its icon, name and kind
(for example "Guitar, 6 strings"), with a stripe in the track's colour. A thin line in that
colour runs across the score where a track begins.

- **Click a name** to go to that track: the cursor moves there, in the same bar (while the song
  plays: where the [music is](/getting-started/play/#switch-track-while-it-plays)), and the Edit
  panel's **Track** tab shows it.
- **Under each name** is the track's mixer: **M**, **S**, a volume slider, a pan knob and a
  level meter ([Faders and pan knobs](/getting-started/mixer/#faders-and-pan-knobs)).
- The names stay when you scroll sideways. Scrolling down, a track's name stays at the top of
  the part of the track still in view. In the page view every line has its own names.
- A track too short for its name and controls (a bass shown as tab only, or any track when you
  zoom far out) gets room below it.

To hide the column, untick **Track names** in the **View** menu or in the
[settings](/getting-started/settings/#track-names-beside-the-score).

## What the score shows

Every track shows tab, standard notation or both ([Track tab](/getting-started/inspector/#the-track-tab));
drums show a drum staff. Besides the notes the score draws:

- **Form:** repeat signs with "×3", endings ("1.", "2."), Segno, Coda, D.C., D.S. and Fine,
  section names, tempo marks.
- **Techniques:** ties and slurs, hammer-ons and pull-offs ("H", "P"), slides, bends ("full",
  "½") and whammy bar dips, vibrato, palm mute (P.M.), let ring, harmonics, dead notes (x), ghost
  notes in brackets, accents, tremolo picking, trills ("tr"), slap, pop and tap ("S", "P", "T"),
  strokes and arpeggios.
- **Dynamics:** *ppp* to *fff*, crescendo and decrescendo hairpins, fades and volume swells.
- **Text:** tuplet brackets, grace notes, chord names and diagrams
  ([Chord diagrams](/how-to/chord-diagrams/)) and lyrics ([Lyrics](/how-to/lyrics/)).

Marks keep clear of the notes and of each other: labels in one row move apart, very high and low
notes push what is above and below them away, and a section name is shortened when the next
section starts soon. In the horizontal view the staves move apart only where something would
collide, and then stay there while you edit. The Guitar Pro marks still to come (fermatas,
fingering, wah and others) are on the roadmap: [Guitar Pro parity](/coming-from-guitar-pro/parity/).
