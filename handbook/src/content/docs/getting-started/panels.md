---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Arrange the panels
description: The parts of the window, the track overview, and how to show, hide, move and tear off the panels.
sidebar:
  order: 6
---

The score is in the middle; the panels around it show and hide with a key, and you can put them
wherever you like. Taktloft remembers the arrangement, [for each
song](#your-default-and-a-layout-for-each-song).

## Show and hide

| Panel | Key |
|---|---|
| Edit ([The Edit panel](/getting-started/inspector/)) | <kbd>F6</kbd>; <kbd>F2</kbd> shows its Note tab |
| Mixer ([Mix the tracks](/getting-started/mixer/)) | <kbd>F8</kbd> |
| Track overview ([below](#the-track-overview)) | <kbd>F9</kbd> |
| Instrument: fretboard, keyboard or drum kit ([Enter notes on the instrument](/how-to/instrument-view/)) | <kbd>F3</kbd> |
| Tuner ([Tune your instrument](/how-to/tune/)) | <kbd>F10</kbd> |
| Automation ([Automation](/how-to/automation/)) | <kbd>F4</kbd> |
| Drum grid ([Enter drums](/how-to/enter-drums/#the-drum-grid)) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd> |
| Settings ([Settings](/getting-started/settings/)) | <kbd>Ctrl</kbd>+<kbd>,</kbd> |

A key shows its panel and moves the focus into it; pressed again in the panel, it hides the
panel and the focus returns to the score. <kbd>Esc</kbd> in a panel also returns to the score.
<kbd>Ctrl</kbd>+<kbd>F6</kbd> moves the focus on from panel to panel,
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F6</kbd> back. The **View** menu in the transport and the
buttons on the **rail** along the left edge (lit while their panel is shown) do the same.

## The window

- **The title bar:** the tabs of your open songs, the song's name (also the
  [search](/getting-started/search/), <kbd>Ctrl</kbd>+<kbd>K</kbd>), the **Focus | Desk |
  Studio** switch, the theme button and the settings (gear). **Studio**, the layout for
  recording, is dimmed: recording is on the roadmap
  ([M13](https://github.com/taktloft/taktloft/milestone/10)).
- **The transport:** open and save, undo and redo, **Play**, a display with the bar, the time in
  the song and its length, and the tempo, time signature and key at the cursor, **Loop**,
  **Metronome**, **Count-in**, the speaker button
  ([Hear your edits](/how-to/enter-tab/#hear-your-edits)) and the
  [speed button](/how-to/practise/), and on the right the **View** menu, the
  [view dropdown](/getting-started/views/) and the zoom. In a window narrower than 1500 pixels (at an
  [interface size](/getting-started/settings/#interface-size) of 100 %; 3000 at 200 %),
  the view dropdown shows only its icon (its name appears when you hover it) to keep the
  transport on one row.
- **The rail** along the left edge, with a button for each panel. In a window narrower than 900
  pixels (at 100 %) it makes room for the score; the View menu and the keys still reach every
  panel.
- **The panels:** by default the Edit panel on the left, the track overview along the bottom
  with the mixer as its second tab. The instrument, the drum grid and the automation panel join
  the mixer's tabs when you open them; the tuner opens on the right.

## The focus layout

For practising and quick edits, press <kbd>F7</kbd> (or **Focus** in the title bar): the score
fills the window. The transport keeps play, the display, **Loop**, **Metronome**, **Count-in**, the
speaker button, the [speed button](/how-to/practise/), undo, the view and the zoom, and the
[track names](/getting-started/views/#track-names)
stay beside the score. Two small bars float over it:

- **Tracks**, at the top right: click a track to see only it, or **All tracks**.
- At the bottom, the common note values, dot, triplet, rest and tie, and palm mute, let ring,
  hammer-on/pull-off, slide, bend and vibrato, as on the
  [Note tab](/getting-started/inspector/#the-note-tab). **More…** opens the whole Note tab over
  the score; <kbd>Esc</kbd> closes it.

<kbd>F7</kbd> or **Desk** brings the panels back; so does showing any panel with its key.

## The compact layout

In a window too small for the [interface size](/getting-started/settings/#interface-size),
narrower than 720 or lower than 540 pixels at 100 % (1440 × 1080 at 200 %), Taktloft switches to
a compact layout, with the score over the whole window and one panel at a time. Make the window
larger and the Desk is back as you left it.

- **The top bar:** the logo, the song's name (the [search](/getting-started/search/)), **Play**
  and **Stop**, the bar and the time, **⋯** and the settings (gear). **⋯** holds the rest of the
  title bar and the transport: the song tabs, open and save, undo and redo, back to the start,
  the tempo, time signature and key, **Loop**, **Metronome**, **Count-in**, the speaker button, the
  speed button, **View**, the view dropdown, the zoom and the theme. <kbd>Esc</kbd> or a click on the score closes it.
- **The bar at the bottom** has a button for each panel: **Edit**, **Tracks** (the track
  overview), **Mixer**, **Instrument**, **Drums** (the drum grid), **Tuner** and **Automation**. A tap opens the panel as a
  sheet over the lower part of the score; another button swaps it. Its own button again, the
  **×** on the sheet or <kbd>Esc</kbd> in it closes the sheet.
- **The sheet** scrolls. Drag its top edge to make it higher or lower, or focus the edge and
  press <kbd>↑</kbd> <kbd>↓</kbd>; Taktloft remembers the height.

The panels' keys work as in the Desk: they open and close the panel's sheet, and the settings
open in it too. To see two panels beside each other, make the window larger or choose a smaller
interface size.

## The track overview

Every track is a row of tiles, one per bar: in the track's colour where it plays, grey where it
rests. The sections are named above, with the bar numbers; the cursor is an outline around one
tile, and while the song plays an amber line marks the bar that sounds. Rest the pointer on a
tile to see its bar number.

- **Click a bar** to put the cursor there; the score scrolls to it. While the song plays, the
  music goes on from there.
- **Click a track's name** to go to that track in the cursor's bar (while the song plays: where
  the [music is](/getting-started/play/#switch-track-while-it-plays)) and show its
  [Track tab](/getting-started/inspector/#the-track-tab).
- **Select bars:** double-click a bar, drag over bars (across tracks too), or click and
  <kbd>Shift</kbd>+click. It is the score's selection: <kbd>L</kbd> loops it,
  <kbd>Ctrl</kbd>+<kbd>C</kbd> copies it, with every track you dragged over, hidden ones too
  ([Copy all tracks](/how-to/copy-and-paste/#copy-all-tracks)).
- **The eye** shows or hides the track in the score; at least one stays visible.
- **The row's mixer:** **M**, **S**, volume, pan and a level meter
  ([Faders and pan knobs](/getting-started/mixer/#faders-and-pan-knobs)).
- **Right-click a track's name** (or the context-menu key) for **Add track below** or
  **above**, **Move track up** or **down**, **Change instrument…** and **Remove track**
  ([Add, move and remove tracks](/how-to/add-a-track/#add-above-or-below-move-and-remove)).
- **+ Add track**, above the names, adds a track at the end ([Add a track](/how-to/add-a-track/)).

The bars keep their size; a long song scrolls sideways. To widen the name column, drag its right
edge (or focus it and press <kbd>←</kbd> <kbd>→</kbd>); a double-click restores the standard
width.

## Move a panel

**Drag a panel's tab.** A coloured area shows where it will go:

- **Near an edge of the score:** docks it on that side, or joins the panels there as a tab.
- **On another panel's tab strip or middle:** the two share the space as tabs.
- **Near an edge of another panel:** splits the space. The sides of the score hold at most two
  panels one above the other, the top and bottom two side by side.
- **Outside Taktloft's window:** opens the panel in a separate window. Dragging the empty part
  of a tab strip takes all its tabs along.

The score can't be moved. **Resize** by dragging the line between two areas; where lines meet, a
small square lets you drag both ways at once.

With the keyboard, use **View** → **Move *panel* to**, which applies to the panel you used last:
**Left**, **Right**, **Bottom**, **Top**, **Floating in the window**, **Separate window**, or
**Window with *panels*** for a separate window that is open. Right-clicking a tab offers the same,
and **Hide**.

A floating panel always stays inside Taktloft's window: in a small one it shrinks, and it gets its
size back when the window is large again.

### Where the areas meet

By default the bottom area runs across the whole window, the left and right areas take the
height above it, and the top area sits above the score between them. To let an area reach to the
edge of the window, right-click a tab in it and choose **Use whole height** (left and right) or
**Use whole width** (top and bottom); choose it again to go back. When two areas ask for the
same corner, the one you chose last gets it.

### Separate windows

A separate window can hold up to two by two panels: drag more tabs into it. Panels there work as
in the main window, with the same theme, size and keys. Close the window, or use **Move *panel*
to**, and its panels go back. When Taktloft starts again, they are back in their docked places.
If the system can't open a window, the panel floats in the main window and a message says so.

## Your default, and a layout for each song

A layout is the arrangement of the panels, the
[interface size](/getting-started/settings/#interface-size) and the zoom of the score.

- **Each song keeps its layout.** Leave a song (switch away, close it, or close Taktloft) and
  its layout comes back when you return to it or open the file again. It is kept on this
  computer by the file's name, not in the song, so sharing a file shares no layout.
- **Your default:** arrange the panels, then **View** → **Save layout as my default**. Songs
  without a layout of their own (a new song, a file opened for the first time) start with it.
  **View** → **Forget my default layout** takes it back.
- **Reset:** **View** → **Reset layout** returns to your default, or to Taktloft's own (the
  Edit panel on the left, the track overview and the mixer at the bottom, everything at 100 %).
  If an update changes the default layout so much that your saved one no longer fits, Taktloft
  resets it once by itself.
