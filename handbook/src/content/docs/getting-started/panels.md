---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Arrange the panels
description: Show, hide and move the panels around the score, and use the track overview.
sidebar:
  order: 6
---

The score is in the middle, with panels such as the mixer around it. Show a panel with its button at the
left edge of the window, and drag its tab to move it. Taktloft remembers the arrangement for each song.

## Show and hide

Click the panel's button at the left edge of the window, or press its key. Click the button again to hide
the panel. You open the settings with the gear at the top right.

| Panel | Keys | Or |
|---|---|---|
| [Edit](/getting-started/inspector/) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> | <kbd>F6</kbd> |
| [Mixer](/getting-started/mixer/) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd> | <kbd>F8</kbd> |
| [Track overview](#the-track-overview) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>O</kbd> | <kbd>F9</kbd> |
| [Instrument](/how-to/instrument-view/) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F</kbd> | <kbd>F3</kbd> |
| [Tuner](/how-to/tune/) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>U</kbd> | <kbd>F10</kbd> |
| [Automation](/how-to/automation/) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>A</kbd> | <kbd>F4</kbd> |
| [Drum grid](/how-to/enter-drums/) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd> |  |
| [Page and style](/how-to/stylesheet/) | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> |  |
| [Settings](/getting-started/settings/) | <kbd>Ctrl</kbd>+<kbd>,</kbd> | |

The same keys hide the panel again. If a panel is behind another one in the same place, the keys bring it to the
front first. <kbd>Esc</kbd> takes you back to the score and leaves the panel open.

To go from panel to panel with the keyboard, press <kbd>Ctrl</kbd>+<kbd>F6</kbd>. <kbd>F2</kbd> opens
the Edit panel at its **Note** tab.

All panels are also in the **View** menu. In a narrow window, use that menu, because the buttons at the
left edge are hidden.

## The focus layout

To hide all panels and see more of the score, click **Focus** in the title bar (<kbd>F7</kbd>). To bring
them back, click **Desk** or press the key again.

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
| Select one bar | Double-click its tile |
| Select several bars | Drag across the tiles, also over several tracks |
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
| At an edge of another panel, where a coloured area appears | Both share that side, two at most |
| Outside the window | It gets a window of its own |

To change the size of a panel, drag the line beside it.

To let a panel float over the others, right-click its tab and choose **Floating in the window**. You can
then put it anywhere.

With the keyboard, open the **View** menu and choose where to move the panel you used last.

### Separate windows

A separate window is useful on a second screen. It works like the main window and has room for
four panels, or more as tabs. Close it, and its panels go back to where they were. They also go back when
you start Taktloft again.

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
