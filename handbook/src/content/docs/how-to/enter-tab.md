---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Enter tab with the keyboard
description: Type frets, set note values, add rests, ties, voices and bars, and move notes.
---

Put the cursor on a string and type the fret. The note is there, and you hear it. This works for every
instrument except [drums](/how-to/enter-drums/), also for a piano or a violin.

## Type your first riff

1. Press <kbd>Ctrl</kbd>+<kbd>N</kbd> for a new song. The cursor is on the top string of bar 1.
2. Press <kbd>↓</kbd> until the cursor is on the lowest string.
3. Press <kbd>+</kbd>. The next note will be an eighth instead of a quarter.
4. Press <kbd>0</kbd>. You have an open low E.
5. Press <kbd>→</kbd> and type the next fret. It is an eighth too.
6. Press <kbd>Home</kbd> to go back to the first note, then <kbd>Space</kbd> to listen.

Made a mistake? Press <kbd>Ctrl</kbd>+<kbd>Z</kbd>.

## The keys you use most

| Key | What it does |
|---|---|
| <kbd>0</kbd> … <kbd>9</kbd> | Sets the fret |
| <kbd>←</kbd> <kbd>→</kbd> | Goes to the previous or next beat |
| <kbd>↑</kbd> <kbd>↓</kbd> | Goes to the string above or below |
| <kbd>+</kbd> <kbd>-</kbd> | Makes the note shorter or longer |
| <kbd>.</kbd> | Adds a dot |
| <kbd>R</kbd> | Makes a rest |
| <kbd>T</kbd> | Ties the note to the one before |
| <kbd>Delete</kbd>, <kbd>Backspace</kbd> | Removes the note, or the beat if it is a rest |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Undoes the last change. <kbd>Ctrl</kbd>+<kbd>Y</kbd> does it again |

Every key is in the [list of keyboard shortcuts](/reference/keyboard-shortcuts/). If you prefer
buttons, use the [Edit panel](/getting-started/inspector/#the-note-tab).

## Type frets

For a fret above 9, type both digits quickly: <kbd>1</kbd> <kbd>2</kbd> is fret 12. The highest fret is
30.

To write a chord, type a fret, press <kbd>↑</kbd> or <kbd>↓</kbd> and type the next one.

If you have selected several notes, a digit sets all of them to that fret.

## Move the cursor

| To go to | Press |
|---|---|
| The next bar | <kbd>Ctrl</kbd>+<kbd>→</kbd> |
| The start of the bar, then the bar before | <kbd>Ctrl</kbd>+<kbd>←</kbd> |
| The track above or below | <kbd>Ctrl</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> |
| The start or end of the bar | <kbd>Home</kbd>, <kbd>End</kbd> |
| The start or end of the song | <kbd>Ctrl</kbd>+<kbd>Home</kbd>, <kbd>Ctrl</kbd>+<kbd>End</kbd> |

If a bar isn't full, a grey rest after the last beat shows where the next one goes. Press
<kbd>Enter</kbd> to keep it as a rest. At the end of the
song, press <kbd>→</kbd> in a full bar to add a new bar.

## Note values, dots and tuplets

A new beat gets the note value of the beat before it.

- <kbd>+</kbd> makes it shorter: quarter, eighth, sixteenth. <kbd>-</kbd> makes it longer.
- <kbd>.</kbd> adds or removes a dot.
- <kbd>Shift</kbd>+<kbd>T</kbd> makes a triplet or removes it.

For other tuplets, use the note values in the [Edit panel](/getting-started/inspector/#the-note-tab):

1. Click the tile for 5 or 6. For any other, click **7:4**.
2. Type how many notes play in the time of how many, such as 7 and 5.
3. Click **Set**.

To put a tuplet inside another one, select its beats, click **▾** at the end of the note values and
choose **Tuplet in a tuplet…**.

## Rests, ties and beats

| To | Press |
|---|---|
| Turn a beat into a rest | <kbd>R</kbd> |
| Fill a bar with rests | <kbd>R</kbd> or <kbd>Enter</kbd> several times at the end of the bar |
| Tie a note to the one before | <kbd>T</kbd>. On an empty string it copies that note too |
| Insert a rest before the cursor | <kbd>Insert</kbd> |
| Insert a rest after the cursor | <kbd>Alt</kbd>+<kbd>Insert</kbd> |
| Delete the whole beat and close the gap | <kbd>Shift</kbd>+<kbd>Delete</kbd> |

## Bars

| To | Press |
|---|---|
| Insert a bar before this one | <kbd>Ctrl</kbd>+<kbd>Insert</kbd> |
| Insert a bar after this one | <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Insert</kbd> |
| Delete the bar, or all selected bars | <kbd>Ctrl</kbd>+<kbd>Delete</kbd> |

These keys change the bar in all tracks. To change the time or key signature, use the
[Bar tab](/getting-started/inspector/#the-bar-tab).

## Move and transpose notes

| To | Press |
|---|---|
| Play the same pitch on another string | <kbd>Alt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> |
| Move up or down a semitone | <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> |
| Move up or down an octave | <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>Page up</kbd> <kbd>Page down</kbd> |

To move a whole chord, go to a string without a note first. To move several beats, select them. If a note doesn't fit on any string, nothing changes and a
message says why.

## Voices

A **voice** is a line of notes with its own rhythm. Use two voices for a bass line under a melody, for
example. A bar has up to four.

1. Press <kbd>Ctrl</kbd>+<kbd>2</kbd> to go to voice 2.
2. Type its notes. The notes of voice 1 turn grey.
3. Press <kbd>Ctrl</kbd>+<kbd>1</kbd> to go back to voice 1.

The grey is only for editing. It doesn't show in print.

## Move notes to the other staff

In a piano track with two staves, press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>↑</kbd> or
<kbd>↓</kbd> to move the note to the other staff. Its pitch and its place in the bar stay the same.

## Hear your edits

Taktloft plays each beat you change, even in a muted track. To switch this off, click **Hear edits** in
the bar with the **Play** button. Your edits don't sound on their
own while the song plays, and moving the cursor makes no sound.

Next: [add techniques](/how-to/techniques/) or
[strums and dynamics](/how-to/strums-and-dynamics/).
