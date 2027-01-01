---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Arrange the panels
description: Show, hide and move the panels around the score, and use the track overview.
sidebar:
  order: 6
---

The score is in the middle, with panels such as the mixer around it. Press a panel's key to show it,
and drag its tab to move it. Taktloft remembers the arrangement for each song.

## Show and hide

| Panel | Key |
|---|---|
| [Edit](/getting-started/inspector/) | <kbd>F6</kbd> |
| [Mixer](/getting-started/mixer/) | <kbd>F8</kbd> |
| [Track overview](#the-track-overview) | <kbd>F9</kbd> |
| [Instrument](/how-to/instrument-view/) | <kbd>F3</kbd> |
| [Tuner](/how-to/tune/) | <kbd>F10</kbd> |
| [Automation](/how-to/automation/) | <kbd>F4</kbd> |
| [Drum grid](/how-to/enter-drums/) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd> |
| [Settings](/getting-started/settings/) | <kbd>Ctrl</kbd>+<kbd>,</kbd> |

To hide a panel, press its key again while you work in it. Hide the drum grid with its button or the
**View** menu, because its key only opens it. <kbd>Esc</kbd> takes you back to the score and leaves the
panel open.

To go from panel to panel with the keyboard, press <kbd>Ctrl</kbd>+<kbd>F6</kbd>. <kbd>F2</kbd> opens
the Edit panel at its **Note** tab.

You can also use the buttons along the left edge of the window or the **View** menu.

## The focus layout

Press <kbd>F7</kbd> to hide all panels and see more of the score. Press it again to bring them back.

Two small bars stay on the score:

- **Tracks** at the top right: click a track to see only that one, or **All tracks**.
- At the bottom: the most common note values and techniques. **More…** opens all of them.

## The track overview

The track overview shows the whole song: one row per track, one tile per bar. A tile has the track's
colour if the track plays in that bar.

| To | Do |
|---|---|
| Go to a bar | Click its tile |
| Go to a track | Click its name |
| Select bars | Drag across the tiles, also over several tracks |
| Show or hide a track in the score | Click the eye |
| Add a track | Click **+ Add track** |
| Move or remove a track | Right-click its name |

With bars selected, press <kbd>L</kbd> to [loop them](/getting-started/play/#loop-a-passage) or
<kbd>Ctrl</kbd>+<kbd>C</kbd> to [copy them](/how-to/copy-and-paste/#copy-all-tracks).

To make the column with the names wider, drag its right edge.

## Move a panel

Drag the panel's tab. A coloured area shows where the panel will go:

| Drop it | Result |
|---|---|
| At an edge of the score | It sits on that side |
| On the tabs or the middle of another panel | Both share the space as tabs |
| At an edge of another panel | Both sit next to each other |
| Outside the window | It gets a window of its own |

To change the size of a panel, drag the line beside it.

With the keyboard, open the **View** menu and choose where to move the panel you used last. There you
also find **Floating in the window**: the panel then lies over the others, and you can put it anywhere.

### Separate windows

A separate window is useful on a second screen. It works like the main window and holds up to four
panels. Close it, and its panels go back to where they were.

### Where the areas meet

The panels at the bottom use the whole width of the window. To let a panel at the side reach down to
the bottom edge, right-click its tab and choose **Use whole height**.

## Your default and a layout for each song

A **layout** is the arrangement of the panels, the
[interface size](/getting-started/settings/#interface-size) and the zoom. Each song keeps its own on
your computer.

- **Start new songs with your layout:** arrange the panels, then open **View** and choose
  **Save layout as my default**.
- **Go back to your default:** open **View** and choose **Reset layout**.
- **Go back to Taktloft's own layout:** choose **Forget my default layout**, then **Reset layout**.

If the window is very small, Taktloft switches to the
[compact layout](/reference/window/#the-compact-layout).

Next: [change the settings](/getting-started/settings/).
