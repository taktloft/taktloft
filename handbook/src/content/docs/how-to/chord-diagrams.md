---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Chord diagrams
description: Write a chord name above a beat, with a small fretboard diagram if you like.
---

Press <kbd>C</kbd> on a beat with notes to name its chord and draw its diagram
([From the notes](#from-the-notes)).

A beat can show a **chord**: its name (for example "Am7") above the staff, and, if you want, a
small fretboard diagram with the dots, the strings that are not played (x) or open (o), the
number of the first fret and a bar across the strings of a barre. Chords belong to a track's
staff: each staff has its own list, and every beat of that staff can refer to one of them.
Changing a chord in the list changes it everywhere it is shown.

The chords are written above the staff of their track, at their beat. If several tracks are
shown, every track that uses chords writes its own above its own top staff; a track without
chords gets no extra room. The first chord of a track makes room above its staff (a name needs
less than a diagram), so the staves below move down a little.

## Put a chord on a beat

1. Put the cursor on the beat and open the [Edit panel](/getting-started/inspector/#the-note-tab) (<kbd>F2</kbd>).
2. In the Note tab, open the folded **Chord** row: **Chord** lists the chords of the track. Choose one, or *No chord*
   to take it off.

Over a selection, the choice goes onto every selected beat.

## From the notes

Press <kbd>C</kbd> with the cursor on a beat that has notes (or press **New from the notes**
in the Edit panel). Taktloft

- names the chord from the notes that sound together (root and quality: major, m, 7, maj7, m7,
  sus2, sus4, dim, aug, 5, add9, 6, m6, 9; a seventh or ninth chord may leave out its fifth, and
  a bass note that is not the root is written as "C/E"), taking the tuning and the capo into
  account,
- draws a diagram of the fret numbers of the notes (a string without a note is not played), with
  a bar where the lowest pressed fret lies across several strings,
- adds the chord to the track's list, unless it has the same one, and puts it on the beat.

If the notes fit none of the known qualities the chord has no name and only the diagram: type
a name in the chord editor. A beat without notes can't be named; Taktloft says so. The whole
thing is one undo step.

## Edit a chord

With a chord on the beat, the **Chord** row shows its editor under the **Chord** choice:

- **Name:** what is written above the staff.
- **First fret:** the fret at the top of the diagram. At 1 the top line is the nut; higher
  numbers are written next to the grid.
- **Frets:** one box per string, the lowest string first (the numbers are the strings as Guitar
  Pro counts them, 1 being the highest). Type a fret number, 0 for an open string, or *x* for a
  string that is not played.
- **Fingers:** one choice per string, the lowest string first: none, *T* (thumb) or 1 to 4
  (index to pinky). A chord with fingers shows them as small numbers under its diagram, under
  the strings they press; only a chord with fingers takes the extra
  room under its diagram.
- **Show the diagram:** without it only the name is written.
- **Delete this chord** removes it from the list and from every beat that showed it; undo brings
  both back.

**New empty chord** adds a chord without a name or a shape and puts it on the beat, to fill in.

## Copy and paste

A chord goes along with the beats you copy. Pasted into another track, the beats get the chord
of that track that is the same (same name and diagram), or the chord is added to its list. Paste
into another song works the same way. Pasting takes the chords back with undo.

## Guitar Pro files

Chord names, diagrams and fingering of Guitar Pro 3 to 8 files are imported. A chord with a name
but no diagram in the file shows only its name. Guitar Pro 3 to 5 repeat the diagram on every
beat that shows it; Taktloft keeps one chord per different diagram.

## Where the diagrams stand and how large they are

[Page and style](/how-to/stylesheet/#chords) sets it for the whole song: above the score, in a
list on page 1 or both, small, medium or large, with or without finger numbers, and whether a
repeated chord shows its diagram again. It can also hide all diagrams.
