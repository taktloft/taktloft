---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Write chord names and diagrams
description: Write a chord name above a beat, with a fretboard diagram if you like.
---

Taktloft can name a chord from its notes and draw its diagram.

## From the notes

1. Put the cursor on a beat with at least two notes.
2. Press <kbd>C</kbd>. The name and the diagram appear above the staff.

Taktloft takes the tuning and the capo into account. If it doesn't know the chord, only the diagram appears. You can
then [type a name](#edit-a-chord).

It knows major and minor chords, power chords (5), and these: 6, m6, 7, maj7, m7, 9, add9, sus2, sus4, dim and aug.
If the bass plays another note than the root, the name shows it, such as C/E.

## Use a chord again

Each track keeps a list of its chords. To put one on another beat:

1. Put the cursor on the beat, or select several beats.
2. On the **Note** tab of the **Edit** panel (<kbd>F2</kbd>), open **Chord**.
3. Choose the chord from the list. To take a chord off the beat, choose **No chord**.

## Edit a chord

1. Put the cursor on a beat with the chord.
2. On the **Note** tab of the **Edit** panel (<kbd>F2</kbd>), open **Chord**.
3. Change the fields.

The chord changes on every beat of the track where you use it.

| Field | What it does |
|---|---|
| **Name** | The name above the staff |
| **First fret** | The fret at the top of the diagram |
| **Frets** | One box for each string, the lowest string first: a fret, `0` for an open string or `x` for a string you don't play |
| **Fingers** | The finger for each string: 1 (index finger) to 4 (little finger) or T (thumb) |
| **Show the diagram** | If it is off, only the name is written |

**Delete this chord** removes the chord from the list and from all its beats.

To draw a chord without writing notes, click **New empty chord** and fill in the fields.

## Change how diagrams look

Open [Page and style](/how-to/stylesheet/#chords) and choose **Chords**. You can choose the size of the diagrams, or
hide them all. You also choose where they stand: above the score, in a list on page 1, or both.

## Copy chords

When you copy beats, their chords go along, also to another track or song.

## Chords from Guitar Pro

Taktloft reads the chord names, diagrams and fingers of Guitar Pro 3 to 8 files.
