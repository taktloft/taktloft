---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Chord diagrams
description: Write a chord name above a beat, with a small fretboard diagram if you like.
---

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

1. Put the cursor on the beat and open the [Edit panel](/getting-started/inspector/#chord-and-lyrics) (<kbd>F2</kbd>).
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
  the strings they press, the way Guitar Pro does; only a chord with fingers takes the extra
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

Chord names and diagrams of Guitar Pro 5 and of Guitar Pro 6, 7 and 8 files are imported. A chord
that has a name but no diagram in the file shows only its name. Guitar Pro 5 repeats the diagram
on every beat that shows it; Taktloft keeps one chord per different diagram. The fingering is
imported and drawn under the diagram; Guitar Pro's switches to hide all diagrams or all fingers
are not used.

Songs with chords are saved in a newer file level: older versions of Taktloft refuse to open
them rather than lose the chords.
