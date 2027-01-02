---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Change the tuning
description: Choose a tuning such as drop D, type your own, add a seventh string and set the capo.
---

1. Click the name of the track.
2. On the **Track** tab of the **Edit** panel (<kbd>Shift</kbd>+<kbd>F3</kbd>), go to **Tuning**.
3. If the track has notes, choose [what they keep](#keep-the-pitches-or-the-frets) under **When a string's pitch
   changes, keep**.
4. Choose a tuning under **Preset**, such as **Drop D**.

To go back, press <kbd>Ctrl</kbd>+<kbd>Z</kbd>.

The list has the common tunings for your instrument, sorted by the number of strings. If you choose one with
more or fewer strings, Taktloft adds or removes them at the low end.

## Keep the pitches or the frets

If you change the pitch of a string, its notes can follow in two ways:

- **the pitches:** the song sounds as before, and Taktloft finds new frets for the notes. This is the setting at
  first.
- **the frets:** the tab stays as it is, and the notes sound higher or lower.

Choose **the frets** if you have typed a tab and then notice that the song is in drop D.

## Type your own tuning

1. Under **Preset**, choose **Custom…**. A field with the open strings appears.
2. Click the field and type your strings, the lowest first: `B1 E2 A2 D3 G3 B3 E4`.
3. Press <kbd>Enter</kbd>.

The number is the octave, and you can leave it out: `E A D G B E` or `DADGAD`. For sharps and flats, write `F#` and
`Bb`.

To change only one string, type its note in its row, or click **−** and **+** beside it.

## Add a string

To turn a 6-string guitar into a 7-string, click **+ String below (B1)**. For a higher string, click
**+ String above**. All notes stay on their strings and frets.

A track has at most 12 strings. Strings are counted from the highest, so string 1 of a guitar is the high E.

## Remove a string

Click **×** beside the lowest or the highest string. The notes on it are deleted, and Taktloft says how many.
All other notes stay where they are.

## Set the capo

Under **Capo**, type the fret, from 0 (no capo) to 30. The choice between **the pitches** and **the frets** counts
here too.

If a track has two staves, such as a piano, **Tuning** changes only the first
one ([#554](https://github.com/taktloft/taktloft/issues/554)).
