---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: The status bar
description: Tips for where you are at the bottom left, and where the cursor is or what you have selected at the bottom right.
sidebar:
  order: 10
---

The bar at the bottom of the window tells you two things: at the left **what you can do here**,
at the right **where you are**.

## Tips

Up to four keys or mouse gestures for the place you are in. The tip follows the mouse first: rest
it on a fader, a knob, a track's name, a tab or an automation lane, for example, and the tip says
what that control understands, such as a right-click to type a fader's value. Elsewhere it
follows the keyboard focus (the mixer, the track overview and the track list, the drum grid, the
Edit panel's buttons), and with the focus in the score, the cursor or the selection. In a text
field or a drop-down list, where what you type goes into the field, there is no tip.

The keys in the tips are yours: change a [shortcut](/getting-started/settings/#keyboard-shortcuts)
and the tip shows the new one.

## Cursor and selection

While there is a cursor, the right side shows:

| Field | What it says |
|---|---|
| Track | the track the cursor is in |
| Bar | the bar's number and how many bars the song has |
| Beat | the beat's place among the beats written in the bar |
| String, Note or Drum | the string with its fret and sounding pitch; the pitch on a staff without tab; the drum |
| Note value | the value of the beat, such as an eighth note, dotted or a rest |
| Voice | the voice you write in |
| Bar fill | how much of the bar is written, against its time signature (off at first) |

With a selection, it shows **Selection** and then:

| Field | What it says |
|---|---|
| Bars | how many bars, and which |
| Beats, Notes, Tracks | how many of each |
| Pitch range | the lowest and highest pitch |
| Length | how long the selected music plays, each bar once, at the song's tempo |

When the bar has no room for every field, **+n** lists them all; <kbd>Esc</kbd> closes the list.

Messages, such as the file you opened or the bar that is playing, show at the left of the tip.

## Choose what shows

Under **Status bar** in the [settings](/getting-started/settings/), **Show tips** turns the tips
off or on, and each field has its own checkbox.

The [focus layout](/getting-started/panels/#the-focus-layout) and the
[compact layout](/getting-started/panels/#the-compact-layout) have no status bar.
