---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Arrange the panels
description: Show, hide, move and tear off the panels around the score.
sidebar:
  order: 4
---

Taktloft's window is laid out like Guitar Pro's: the toolbar on top, the score in the middle and
**panels** around it. By default:

- The **Drum grid** is tabbed with the mixer along the bottom ([enter drums](/how-to/enter-drums/#the-drum-grid)).
- The **Edit palette** is on the left (<kbd>F2</kbd>): note values, effects and bar symbols for
  editing, in groups ([enter tab](/how-to/enter-tab/#the-edit-palette)).
- The **Inspector** is on the right (<kbd>F6</kbd>): the [song and the chosen
  track](/getting-started/inspector/), including the track list.
- The [**Mixer**](/getting-started/play/#mix-the-tracks) is along the bottom (<kbd>F8</kbd>).
- The **Track overview** is tabbed with the mixer (<kbd>F9</kbd>), see below.

The score is always in the middle and always in the main window. Everything else you can
arrange to suit you; Taktloft remembers the arrangement.

## The track overview

Like the track panel of Guitar Pro, the **Track overview** lists every track in a row, with a
grid of the song's bars: a bar is filled in the track's colour where the track plays, and
empty where it rests. The sections (Intro, Verse, …) are named above the grid, with the bar
numbers. The bar with the cursor is outlined, and while the song plays the bar that sounds is
lit.

Click a bar to put the cursor there, on that track. Each row also has a small mixer: **M**
(mute), **S** (solo) and a volume slider (a double-click sets it to 0 dB). They are the same
settings as in the [mixer](/getting-started/play/#mix-the-tracks); click a track's name to
show its settings in the inspector.

## Show and hide

Open the **View** menu in the toolbar. Each panel has a checkmark; choose it to show or hide
the panel. Panels also have a key (function keys, so they work on every keyboard layout):

| Panel | Key |
|---|---|
| Edit palette | <kbd>F2</kbd> |
| Inspector | <kbd>F6</kbd> |
| Mixer | <kbd>F8</kbd> |
| Track overview | <kbd>F9</kbd> |

Press a key to show the panel and move the focus into it. If the panel is shown but the
focus is elsewhere, the key moves the focus there. Press it once more, while the focus is in
the panel, to hide it again; the focus returns to the score. In a panel, <kbd>Esc</kbd> also
returns to the score. <kbd>Ctrl</kbd>+<kbd>F6</kbd> moves the focus on from the score to each
panel that is shown, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F6</kbd> goes back.

## Move a panel

With the mouse, drag a panel's tab and drop it on the left, right, top or bottom edge of the
score, or of another panel: a coloured area shows where it will go. Drop it on another panel's
middle to share its space as tabs (for example the palette and the inspector in one place). Drag the line between two areas to change their sizes. The
score itself can't be moved, and nothing can be dropped onto its middle.

With the keyboard, use the **View** menu. Below the panel list, **Move *panel* to** applies to
the panel you used last:

- **Left**, **Right**, **Bottom**, **Top** dock it at that edge of the score.
- **Floating in the window** lifts it above the score as a small window you can drag and resize.
- **Separate window** opens it in a window of its own (see below).

Right-click a panel's tab for the same choices and **Hide**.

## Separate windows

A panel in a separate window stays part of Taktloft: it works as before, follows the light or
dark theme and the interface size, and the function keys work in it. Close the window and the
panel returns to where it came from. If a window can't be opened (a pop-up blocker, say), the
panel floats in the main window instead and a message says so.

When you start Taktloft again, panels that were in separate windows come back floating in the
main window; open them in their windows again if you want them there. Closing the main window
closes the panel windows too.

Separate windows work in the browser and in the desktop app. In the desktop app they are new in
this version and checked on Linux; on Windows they are not confirmed yet. If the system can't
create the window, the panel floats in the main window instead, as described above.

## Reset

**View** → **Reset layout** puts every panel back in its default place. Taktloft also does this
by itself once if a new version changes the default layout so much that your saved arrangement
no longer fits.
