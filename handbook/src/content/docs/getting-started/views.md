---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The two views
description: Show a song as one long line or as lines below each other.
sidebar:
  order: 4
---

Taktloft shows a song in one of two views. Switch with the **Page view** button in the transport or
<kbd>V</kbd>; Taktloft remembers your choice for the next time. The bar you are working on
stays in view when you switch.

## Scrolling

Scroll with the mouse wheel: over the score sideways in the horizontal view, up and down in the
page view; over the [track names](#track-names) always up and down. <kbd>Shift</kbd> inverts it
in the horizontal view (<kbd>Shift</kbd>+wheel over the score scrolls up and down, over the names
sideways). <kbd>Ctrl</kbd>+wheel zooms. The track overview, the drum grid and the automation
panel scroll by the same rule: over their names up and down, over their bars sideways.

**On a touchpad** (two fingers on a laptop) scrolling always follows your fingers: moving them
sideways scrolls sideways and moving them up and down scrolls up and down, over the score and
the names alike, in the score, the track overview, the drum grid and the automation panel
(<kbd>Shift</kbd> changes nothing there; in the page view the score still only scrolls up and
down). The rules above are for a mouse wheel. Taktloft tells the two apart by the size and
direction of the steps, so a mouse with very fine steps may be taken for a touchpad.

Scrollbars at the right and bottom edge of the score show where you are in the song; they
appear only when the song doesn't fit the window. Drag a bar's handle, or click beside it to
move by almost a screen. A scrollbar you have tabbed to also takes the arrow keys,
<kbd>Page Up</kbd>/<kbd>Page Down</kbd>, <kbd>Home</kbd> and <kbd>End</kbd>.

While the song plays you can scroll freely; see [Scroll while it plays](/getting-started/play/#scroll-while-it-plays).

## Track names

A column at the left edge of the score names the track of every staff: its instrument icon,
its name and its kind (for example "Guitar, 6 strings", or "Keys" for a piano: strings are
named only for guitars and basses), with a stripe in the track's colour.
A thin line in the same colour runs across the score where a track begins, so the notation
and tab staves of one track are easy to tell from the next.

- The column doesn't scroll sideways: the names stay when you scroll right. The mouse wheel
  over the column scrolls the score up and down, also in the horizontal view, where the wheel
  over the score scrolls sideways (<kbd>Shift</kbd>+wheel over the column scrolls sideways).
- When you scroll down and a track's top leaves the window, its name stays at the top of the
  part of the track still in view, until the next track pushes it away.
- In the page view every line has its own names.
- The [focus layout](/getting-started/panels/#the-focus-layout) shows the same column.
- Click a name to go to that track: the cursor moves there, in the bar it was in, and the Edit
  panel's **Track** tab shows and changes that track.

Under each name is the track's little mixer, the same as in the
[track overview](/getting-started/panels/#the-track-overview): **M** (mute), **S** (solo), a
volume slider (a double-click sets it to 0 dB), a pan knob (drag it up or down; a double-click
centres it) and a level meter that moves while the song plays. Right-click the slider or the
knob to type an exact value. They are the same settings as in the
[mixer](/getting-started/play/#mix-the-tracks).

A track whose staves are too short for its name and these controls (a bass shown as tab only,
or any track when you zoom far out) gets empty room below it, so they always fit. Most tracks
are tall enough and don't move.

To hide the column, untick **Track names** in the **View** menu, or turn off **Track names
beside the score** in the [settings](/getting-started/settings/#track-names-beside-the-score).

## Horizontal view

The whole song is one long line, scrolled sideways with the mouse wheel. Every bar has the
width its notes need. This is the view to edit and play along in: nothing moves when you
change a bar, except the bars after it.

## Page view

The song is broken into lines (systems) that fill the width of the window, one below the
other, like a printed score. Scroll with the mouse wheel.

- Each line is stretched evenly so that it ends at the right edge; the last line is only
  stretched a little.
- Every line starts with the clef and the key signature. The time signature appears only
  where it changes.
- Endings and ties that continue into the next line carry on there.
- Bar numbers stand above every bar, unless the song's [stylesheet](/how-to/stylesheet/#notation)
  switches them off.
- When you resize the window or zoom, the lines are broken again for the new width.
- Selected and looped bars are highlighted line by line, and the amber line moves from line
  to line while the song plays; the view scrolls to the line being played.

Click a note to put the cursor there. The arrow keys move on into the next line.

:::note
The page view is one continuous scroll. Paper pages with margins and page breaks come with
printing.
:::
