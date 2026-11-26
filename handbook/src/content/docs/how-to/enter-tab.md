---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Enter tab with the keyboard
description: Type notes, note values, rests, ties, voices and effects, and add bars.
---

Taktloft works like Guitar Pro: you put the cursor where you want a note and type. Every
shortcut on this page is in the [shortcut reference](/reference/keyboard-shortcuts/); the
buttons of the edit palette do the same.

## Move the cursor

Click a beat, or use the arrow keys: <kbd>←</kbd> <kbd>→</kbd> move by a beat,
<kbd>↑</kbd> <kbd>↓</kbd> by a string and, past the top or bottom string, to the staff above or
below. <kbd>Ctrl</kbd>+<kbd>←</kbd> <kbd>Ctrl</kbd>+<kbd>→</kbd> move by a bar,
<kbd>Home</kbd> and <kbd>End</kbd> go to the start and end of the bar, with
<kbd>Ctrl</kbd> to the start and end of the song.

At the **end slot**, the place after the last beat of a bar that is not full, the cursor
is a thin box with no note in it. That is where typing adds a beat. An empty bar is all end
slot. Moving right from the last beat of a full bar goes on to the next bar.

## Type frets

Type a digit to set the fret of the note on the cursor's string, or to add a note there. At
the end slot the digit adds a new beat. Two digits typed within about half a second make a
two-digit fret (<kbd>1</kbd> <kbd>2</kbd> is fret 12); frets go up to 30. A fret the
instrument can't play (the string doesn't exist) is refused with a message.
<kbd>Delete</kbd> or <kbd>Backspace</kbd> removes the note, or the notes of the selection.

The new beat gets the note value of the one before it, so a run of eighth notes needs the
value only once. On a drum staff, the digits are the General MIDI drum number; see
[Enter drums](/how-to/enter-drums/).

## Note values and dots

<kbd>+</kbd> makes the note value one step shorter and <kbd>-</kbd> one step longer, as in
Guitar Pro; the <kbd>+</kbd> and <kbd>-</kbd> of the number pad work too. The palette has a
button for every value from whole to sixty-fourth. <kbd>.</kbd> adds a dot, and pressing it
again takes it away; the palette also has a double dot. Chosen at the end slot before you type, the value
is used for the next beat. With a selection, the value changes for every selected beat.

## Tuplets

<kbd>Shift</kbd>+<kbd>T</kbd> makes a triplet (three in the time of two); pressing it again
removes it. Quintuplets and septuplets are in the palette.

## Rests and ties

<kbd>R</kbd> turns the beat into a rest; at the end slot it adds a rest, so pressing it
repeatedly fills the bar with rests. <kbd>T</kbd> ties the note to the one before it on the
same string; on an empty string it copies that note and ties it. <kbd>Insert</kbd> inserts a
rest before the cursor and <kbd>Shift</kbd>+<kbd>Delete</kbd> deletes the beat and closes the
gap.

## Voices

A bar has up to four voices. <kbd>Ctrl</kbd>+<kbd>1</kbd> to <kbd>Ctrl</kbd>+<kbd>4</kbd>
switch the cursor to a voice, to the beat of that voice nearest to where you were, or to its
end slot. Typing there starts the voice.

## Move and transpose notes

<kbd>Alt</kbd>+<kbd>↑</kbd> and <kbd>Alt</kbd>+<kbd>↓</kbd> move the note on the cursor's
string to the string above or below and keep its pitch: the fret follows from the tuning
(fret 5 on the A string becomes the open D string), and the cursor goes along.
<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>↑</kbd> and <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>↓</kbd>
transpose it a semitone up or down, <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>Page up</kbd> and
<kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>Page down</kbd> an octave. A transposed note stays on its
string while the fret fits (0 to 30); otherwise it moves to the nearest free string that can
play it. The keys are the same as in Guitar Pro.

On a string without a note, the keys work on every note of the beat; with a selection, on every
selected note, as one undo step. If a note can't go where it should (there is no string, the
fret would be below 0 or above 30, or the string is taken), nothing changes and a message says
why. Drum notes have no pitch and stay as they are. The palette's **Pitch** group has the same
commands as buttons.

## Effects

Each effect key toggles the effect on the note under the cursor, or on every selected note:
<kbd>P</kbd> palm mute, <kbd>I</kbd> let ring, <kbd>X</kbd> dead note, <kbd>G</kbd> ghost note,
<kbd>W</kbd> vibrato, <kbd>H</kbd> hammer-on or pull-off, <kbd>S</kbd> slide,
<kbd>B</kbd> bend, <kbd>A</kbd> accent, <kbd>O</kbd> harmonic. For the whole beat:
<kbd>K</kbd> tremolo picking, <kbd>D</kbd> down-stroke, <kbd>U</kbd> up-stroke. Dynamics are
in the palette. If every selected note already has the effect, the key removes it from all.
<kbd>B</kbd> sets a bend of one whole tone; other bends (pre-bend, release, ¼ to 3 tones) and the
whammy bar are in the [inspector](/getting-started/inspector/#bends-and-the-whammy-bar);
<kbd>Shift</kbd>+<kbd>B</kbd> opens the [bend editor](/how-to/edit-bends/) to shape a bend point by point.

## Bars

<kbd>Ctrl</kbd>+<kbd>Insert</kbd> inserts an empty bar before the cursor's bar, in all
tracks, with the same time and key signature. <kbd>Ctrl</kbd>+<kbd>Delete</kbd> deletes the
cursor's bar or the selected bars, in all tracks; the last bar can't be deleted.

## Undo and redo

Every command is one undo step, however many notes it touches.
<kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes and <kbd>Ctrl</kbd>+<kbd>Y</kbd> redoes.

## The edit palette

The palette on the left ([<kbd>F2</kbd>](/getting-started/panels/)) has the same commands as
buttons, in groups:

- **Note values:** whole to sixty-fourth, then dot, double dot, triplet, quintuplet,
  septuplet, rest and tie (⌒).
- **Voice:** 1 to 4 (<kbd>Ctrl</kbd>+<kbd>1</kbd> … <kbd>4</kbd>).
- **Dynamics:** *ppp* to *fff*.
- **Technique:** palm mute (P.M.), let ring, dead and ghost notes, hammer-on/pull-off,
  slide, bend, vibrato, accent, harmonic, tremolo picking and the strum direction.
  **More…** opens the [inspector](/getting-started/inspector/), which has every effect of
  the selected notes with its kinds (which slide, which harmonic).
- **Beat:** shorter, longer, insert a beat, delete it.
- **Pitch:** to the string above or below, a semitone up or down, an octave up or down.
- **Bar:** insert, delete, duplicate, start or remove a section, and the time and key
  signature.
- **Edit:** copy, cut, paste, paste inserting, paste merging, undo, redo.

Each group is one stop for <kbd>Tab</kbd>; the arrow keys move between
its buttons and <kbd>Enter</kbd> presses one (<kbd>Space</kbd> plays). <kbd>Esc</kbd> goes back
to the score. Hover a button to see its name and shortcut.
