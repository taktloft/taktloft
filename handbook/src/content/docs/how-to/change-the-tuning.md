---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Change the strings and the tuning
description: Turn a 6-string guitar into a 7-string with a low B in one click, pick a tuning preset, type a tuning, and set the capo.
---

To give a guitar a seventh string, open the **Track** tab of the [Edit panel](/getting-started/inspector/)
(<kbd>Shift</kbd>+<kbd>F3</kbd>), open **Tuning** and press **+ String below (B1)**. The track
has a low B string now, and every note stays on the string it was on, at the same fret: the
tab grows a line under the notes, nothing is re-fingered. One <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes
it back.

## Add or remove a string

- **+ String below** and **+ String above** add a string at that end of the list. The new string
  is a fourth from the string next to it: a low B under a guitar's E, a high C over a bass's G.
  A track has at most 12 strings.
- **×** removes the lowest or the highest string. The notes on the removed string are deleted
  (Taktloft says how many); the others stay where they are. Only the two ends have a ×, because
  every other string would move the notes above it.
- The chord diagrams of the track follow: a string that is new is marked as not played.

Strings are numbered from the highest, as in Guitar Pro: string 1 is the high E, and a new low
string is the last number.

## Pick a tuning

The **Preset** menu lists the tunings for the instrument, by number of strings: standard, half
and whole step down, drop D, C, B and A, DADGAD, open G and open D for guitars, and the
standard tunings of 4-, 5- and 6-string basses, 7- and 8-string guitars. Pick one and the
track gets it. If the preset has more or fewer strings, the strings are added or removed at the
low end, so a 6-string guitar given the 7-string preset gets its new string below, and the notes
stay on their strings.

For any other tuning choose **Custom…** and type the open strings, lowest first:
`B1 E2 A2 D3 G3 B3 E4`. Octaves can be left out (`E A D G B E`, `DADGAD`), and `Bb`, `F#` and
`F♯` all work. A note name typed into a single string, or the **−** and **+** buttons next to it,
changes only that string.

## What happens to the notes when a pitch changes

Changing a string's pitch (drop D, a half step down) asks what the notes do. **When a string's
pitch changes, keep** …

- **the pitches** fingers the notes again so that they sound as before (the default);
- **the frets** leaves every note on its string and fret, so it sounds higher or lower.

Adding or removing a string leaves the other notes on their strings and frets, whichever you choose.

## The capo

**Capo** sets the fret of the capo (0 to 30). The same choice, **the pitches** or **the frets**,
applies to the notes.

The Tuning section is about the first staff of the track; a piano's lower staff can't be
retuned yet ([#554](https://github.com/taktloft/taktloft/issues/554)).
