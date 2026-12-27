---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Grace notes
description: Turn any note into a short note before a beat or on it.
---

A grace note is a technique like any other. To put one before a note:

1. Put the cursor on the note and press <kbd>Insert</kbd>: a new beat comes before it.
2. Press <kbd>Shift</kbd>+<kbd>G</kbd>, or click **Grace note** in the Edit panel's **Note** tab,
   under **Technique**.
3. Type its fret, on any string.

A grace note is written small and takes no space in the bar. <kbd>Shift</kbd>+<kbd>G</kbd> makes it
a normal note again, and turns a normal note into a grace note too.

## Change it

Click the small number, or go there with <kbd>←</kbd> and <kbd>→</kbd>. Everything you do with a note
works on a grace note:

- <kbd>+</kbd> and <kbd>-</kbd> change its note value, shown by its flags. A note longer than a
  sixteenth becomes a sixteenth when you make it a grace note.
- The [effects](/how-to/enter-tab/#effects) have their usual keys. <kbd>H</kbd> is a hammer-on or a
  pull-off to the next note on the same string, <kbd>G</kbd> a ghost note, <kbd>S</kbd> a slide.
- More frets on other strings make a chord.

For several grace notes in a row, insert more beats: they are played one after another.

## Before the beat or on it

**Grace note** in the Note tab's **Details** says when it plays, and makes a normal note a grace note
too:

- **Before the beat:** right after the note before it, which ends earlier. Its stem has a slash.
- **On the beat:** with the beat, and the next note comes right after it.

To put a grace note before the bar line, press <kbd>Alt</kbd>+<kbd>Insert</kbd> on the bar's last
note, then <kbd>Shift</kbd>+<kbd>G</kbd>.

A grace note lasts as long as its note value, but at most half of the note it takes the time from.

## Other programs

Grace notes come along from Guitar Pro, TuxGuitar, MuseScore and MusicXML files, and are written to
Guitar Pro and MusicXML files. Imported ones are played as a thirty-second note at most, whatever
their value; as soon as you change one's note value, it is played for that value.
