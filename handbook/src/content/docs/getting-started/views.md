---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The views of the score
description: Show a song as one line, a continuous scroll or pages, zoom, scroll, and what the score shows.
sidebar:
  order: 5
---

Choose how the score is shown in the dropdown at the right end of the transport, between the
**View** menu and the zoom. It shows the current view:

| View | |
|---|---|
| **Horizontal line** | The whole song is one long line. Every bar has the width its notes need, and nothing moves when you change a bar except the bars after it: the view for editing and playing along. |
| **Continuous scroll** | Lines (systems) that fill the width of the window, one below the other with a grey band between them, without pages. |
| **Pages, one below the other** | The pages as they are printed, with title, header and footer. |
| **Pages, side by side** | The pages in one row that goes sideways. |
| **Pages, grid** | As many pages beside each other as fit, the next ones below. |

<kbd>V</kbd> switches between the horizontal line and the view you used last. The bar you are
working on stays in view. You can edit and play in every view.

**Page and style…** in the same dropdown opens the panel for paper, margins, texts and what the
notation shows ([Page and style](/how-to/stylesheet/)).

## Every song has its own view

Taktloft remembers how you left each song and opens it that way again: the view, the zoom, the
tracks shown, the place you had scrolled to and the cursor. A song you open for the first time
starts at its beginning as the horizontal line. None of this is part of the song: it doesn't mark
the song as changed, and someone you send it to sees it in their own way.

Songs are recognised by where their file is, like the recent songs. **Save as** takes the view
along; a file you move or rename outside Taktloft starts as the horizontal line again.

## Zoom

The buttons beside the view dropdown, <kbd>Ctrl</kbd>+<kbd>+</kbd>, <kbd>Ctrl</kbd>+<kbd>-</kbd>
and <kbd>Ctrl</kbd>+wheel zoom; <kbd>Ctrl</kbd>+<kbd>0</kbd> goes back to your
[score size](/getting-started/settings/). A click on the percentage opens a list of sizes; for
pages it starts with **Page width** and **Whole page**.

When you choose one of the page views and its pages are larger than the window has room for,
they are made smaller: to the window's width one below the other, to a whole page side by side,
to two pages beside each other in the grid. When the room changes, for example because a panel
opens beside them, or the paper changes, they are fitted again; the same goes for **Page width** and
**Whole page**. A size you set yourself stays. The next view has the size from before again, unless you zoomed in
between.

## Scrolling

- **Mouse wheel:** over the score, sideways in the horizontal line and along pages side by side,
  up and down in the other views; over the [track names](#track-names), always up and down.
  <kbd>Shift</kbd> goes the other way (in the continuous scroll there is only up and down).
- **Touchpad** (two fingers on a laptop): scrolling always follows your fingers, sideways or up
  and down, over the score and the names alike, in the score, the track overview, the drum grid
  and the automation panel. <kbd>Shift</kbd> changes nothing there; the continuous scroll goes up
  and down only. Taktloft tells a touchpad from a mouse wheel by the size and direction of the steps,
  so a mouse with very fine steps may be taken for a touchpad.
- **Scrollbars** at the right and bottom edge appear when the song doesn't fit the window. Drag
  the handle, or click beside it to move by almost a screen; a focused scrollbar takes the arrow
  keys, <kbd>Page Up</kbd>/<kbd>Page Down</kbd>, <kbd>Home</kbd> and <kbd>End</kbd>.
- The track overview, the drum grid and the automation panel scroll by the same rule: over their
  names up and down, over their bars sideways.

While the song plays: [Scroll while it plays](/getting-started/play/#scroll-while-it-plays).

## Lines and pages

In every view but the horizontal line, the song is broken into lines:

- Each line is stretched to end at the right edge; the last line only a little. Taktloft chooses
  the line breaks for the whole song together, so that no line is much wider spaced than its
  neighbours and the last one isn't left with a single bar where that can be helped.
- Each line is as high as its notes and marks need: a line with chord diagrams and lyrics takes
  more room than one without.
- Every line starts with the clef and the key signature; the time signature appears where it
  changes. Endings and ties carry on into the next line.
- The arrow keys move on into the next line; while the song plays, the view scrolls to the line
  that plays.

In the continuous scroll the lines are as wide as the window: resize it or zoom, and they are
broken again. On pages they are as wide as the paper allows, so a zoom changes nothing on the
page. A page takes as many lines as fit, and a line is never split between two pages. If all
tracks together are higher than a page, the music is drawn smaller, so that a line fits; hide
some tracks for larger notes
([Choose which tracks to show](/getting-started/first-song/#choose-which-tracks-to-show)).

To put the pages on paper or into a PDF file, press <kbd>Ctrl</kbd>+<kbd>P</kbd>
([Print and export](/how-to/print-and-export/)).

## Track names

A column at the left edge of the score names the track of every staff: its icon, name and kind
(for example "Guitar, 6 strings"), with a stripe in the track's colour. A thin line in that
colour runs across the score where a track begins.

- **Click a track's name**, or anywhere in its part of the column, to go to that track: the
  cursor moves there, in the same bar (while the song plays: where the
  [music is](/getting-started/play/#switch-track-while-it-plays)), and the Edit panel's **Track**
  tab shows it. A click beside the music, level with the track, does the same and leaves the
  score where it is.
- **Under each name** is the track's mixer: **M**, **S**, a volume slider, a pan knob and a
  level meter ([Faders and pan knobs](/getting-started/mixer/#faders-and-pan-knobs)). Using the
  mixer leaves the cursor where it is.
- The names stay when you scroll sideways. Scrolling down, a track's name stays at the top of
  the part of the track still in view. In the continuous scroll every line has its own names.
- On pages the names stand on the paper instead, before the first line
  ([Page and style](/how-to/stylesheet/#spacing)).
- A track too short for its name and controls (a bass shown as tab only, or any track when you
  zoom far out) gets room below it.

To hide the column, untick **Track names** in the **View** menu or in the
[settings](/getting-started/settings/#track-names-beside-the-score).

## What the score shows

Every track shows tab, standard notation, [slashes](/how-to/slash-notation/) or any of them together
([Track tab](/getting-started/inspector/#the-track-tab)); drums show a drum staff, slashes or both. Most marks can be hidden in
[Page and style](/how-to/stylesheet/#notation). Besides the notes the score draws:

- **Form:** repeat signs with "×3", endings ("1.", "2."), simile signs, Segno, Coda, D.C., D.S. and Fine,
  section names, tempo marks, triplet feels and grooves,
  [free time](/how-to/text-and-free-time/#free-time), fermatas, octave signs.
- **Techniques:** tuplet brackets (also one inside another), grace notes, ties and slurs, hammer-ons and pull-offs ("H", "P"), slides, bends ("full",
  "½") and whammy bar dips, vibrato, palm mute (P.M.), let ring, harmonics, dead notes (x), ghost
  notes in brackets, accents, tremolo picking, trills ("tr"), slap, pop and tap ("S", "P", "T"),
  strokes and arpeggios, the [pedal and fingering](/how-to/piano/) of a piano, and the rarer [guitar techniques](/how-to/guitar-techniques/).
- **Dynamics:** *ppp* to *fff*, crescendo and decrescendo hairpins, [fades](/how-to/enter-tab/#fades) as filled
  wedges.
- **Text:** [text above a beat](/how-to/text-and-free-time/), chord names and diagrams
  ([Chord diagrams](/how-to/chord-diagrams/)) and lyrics ([Lyrics](/how-to/lyrics/)).

Marks keep clear of the notes and of each other: labels in one row move apart, very high and low
notes push what is above and below them away, and a section name is shortened when the next
section starts soon. In the horizontal line each mark stands as close to its staff as the notes
of its bar allow, while the staves keep one distance through the whole song, as its fullest bar
needs; they move apart when you write something that needs more room. The Guitar Pro marks still to come (a guitarist's fingering, wah and others) are on the roadmap: [Guitar Pro parity](/coming-from-guitar-pro/parity/).
