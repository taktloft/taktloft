---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Enter tab with the keyboard
description: Type notes, note values, rests, ties, voices and effects, and add bars.
---

To write a note, put the cursor where you want it and type. Every instrument but the drums has
strings, so a piano or a violin is written in tab as well
([Strings and tab for every instrument](/how-to/add-a-track/#strings-and-tab-for-every-instrument)). Every
shortcut on this page is in the [shortcut reference](/reference/keyboard-shortcuts/); the
tiles of the [Edit panel's Note tab](/getting-started/inspector/#the-note-tab) do the same.

## Move the cursor

Click a beat, or use the arrow keys: <kbd>←</kbd> <kbd>→</kbd> move by a beat,
<kbd>↑</kbd> <kbd>↓</kbd> by a string and, past the top or bottom string, to the staff above or
below. <kbd>Ctrl</kbd>+<kbd>→</kbd> goes to the first beat of the next bar.
<kbd>Ctrl</kbd>+<kbd>←</kbd> goes to the first beat of the bar the cursor is in; when the
cursor is on that beat already, it goes to the first beat of the previous bar, so pressing
it twice in the middle of a bar takes you back one bar. (In an empty bar the end slot is its
first beat.) <kbd>Ctrl</kbd>+<kbd>↑</kbd> and <kbd>Ctrl</kbd>+<kbd>↓</kbd> go to the previous
and next track, in the same bar and at about the same place; at the first and last track they
stay. <kbd>Home</kbd> and <kbd>End</kbd> go to the start and end of the bar, with
<kbd>Ctrl</kbd> to the start and end of the song.

While the music plays, <kbd>Ctrl</kbd>+<kbd>←</kbd> and <kbd>Ctrl</kbd>+<kbd>→</kbd> also move
the music: it goes on from the bar the cursor went to, as after a click in the score
([Play](/getting-started/play/)).

At the **end slot**, the place after the last beat of a bar that is not full, a faint
**ghost rest** is shown in the standard notation and the tab: the beat that
typing adds there, with the note value it will get. Type a fret to make it a note, or press
<kbd>Enter</kbd> to keep it as a rest. An empty bar is all end slot: the cursor and the ghost
rest are where the first note will appear, to the right of the clef, key and time signature in
the first bar of a track. Clicking a string there puts the cursor on that string. Moving right from the last beat of a full bar goes on to the next bar.

**Past the end of the song** <kbd>→</kbd> adds a bar: at the last beat of the song, when its
bar is full, <kbd>→</kbd> appends an empty bar (in all tracks, with the time and key signature
of the last bar) and the cursor goes into it. When the last bar isn't full, <kbd>→</kbd> first
goes to its end slot and the next <kbd>→</kbd> adds the bar. <kbd>Ctrl</kbd>+<kbd>→</kbd> in
the last bar adds one at once. One <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes the bar away again. A
held key, and <kbd>Shift</kbd> with the arrows (selecting), never add a bar, nor do
<kbd>←</kbd> and <kbd>Ctrl</kbd>+<kbd>←</kbd> at the start of the song.

## Type frets

Type a digit to set the fret of the note on the cursor's string, or to add a note there. At
the end slot the digit adds a new beat. Two digits typed within about half a second make a
two-digit fret (<kbd>1</kbd> <kbd>2</kbd> is fret 12); frets go up to 30. A fret the
instrument can't play (the string doesn't exist) is refused with a message.

A selection works as if the cursor were on all of its notes at once: with beats, bars or
single notes selected, a digit sets **every selected note** to that fret (each stays on its
string), and two digits typed in a row make the two-digit fret for all of them. A click, or
moving the cursor without <kbd>Shift</kbd>, clears the selection and the cursor is back on a
single beat.

<kbd>Delete</kbd> or <kbd>Backspace</kbd> removes the note on the cursor's string, or the notes
of the selection. On a [rest](#rests-and-ties) it deletes the beat, so pressing it twice on a
note first makes a rest and then removes the beat.

The new beat gets the note value of the one before it, so a run of eighth notes needs the
value only once. On a drum staff, the digits are the General MIDI drum number; see
[Enter drums](/how-to/enter-drums/).

## Note values and dots

<kbd>+</kbd> makes the note value one step shorter and <kbd>-</kbd> one step longer; the <kbd>+</kbd> and <kbd>-</kbd> of the number pad work too. The Note tab has a
tile for every value from whole to sixty-fourth. <kbd>.</kbd> adds a dot, and pressing it
again takes it away; the Note tab also has a double dot. Chosen at the end slot before you type, the value
is used for the next beat, and the ghost rest shows it. With a selection, the value changes for every selected beat.

## Tuplets

<kbd>Shift</kbd>+<kbd>T</kbd> makes a triplet (three in the time of two); pressing it again
removes it. Quintuplets and septuplets are in the Note tab.

## Rests and ties

<kbd>R</kbd> turns the beat into a rest; at the end slot it adds a rest, so pressing it
repeatedly fills the bar with rests. <kbd>Enter</kbd> at the end slot does the same: it keeps
the ghost rest, and the cursor goes on to the next end slot; on a beat, <kbd>Enter</kbd> does
nothing. <kbd>T</kbd> ties the note to the one before it on the
same string; on an empty string it copies that note and ties it. <kbd>Insert</kbd> inserts a
rest before the cursor, <kbd>Alt</kbd>+<kbd>Insert</kbd> after it (with the note value of the
beat at the cursor, the cursor on the new rest), and <kbd>Shift</kbd>+<kbd>Delete</kbd> deletes
the beat and closes the gap. <kbd>Delete</kbd> or <kbd>Backspace</kbd> on a rest does the same, and the cursor lands in
the same place, on the next beat. Only a beat without any note counts: on a chord,
<kbd>Delete</kbd> removes just the note on the cursor's string, and on a string without a
note it does nothing. With a selection, <kbd>Delete</kbd> clears the selected notes and keeps the
beats. On a drum staff the same holds: <kbd>Delete</kbd> removes the piece on the cursor's row,
and once a beat has no piece left, the next <kbd>Delete</kbd> deletes the beat.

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
play it.

On a string without a note, the keys work on every note of the beat; with a selection, on every
selected note, as one undo step. If a note can't go where it should (there is no string, the
fret would be below 0 or above 30, or the string is taken), nothing changes and a message says
why. Drum notes have no pitch and stay as they are. The Note tab's **Pitch** group has the same
commands as tiles.

## Move notes to the other staff

A piano on a grand staff (Track tab, **Notation**) has two staves, joined by a brace and by
their bar lines: usually the right hand above and the left hand below.
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>↑</kbd> and <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>↓</kbd>
move the note under the cursor (all notes of the beat if the cursor is on none of them) to the
staff above or below, at the same time and with the same pitch; with a selection, every selected
note, as one undo step. The cursor goes along.

In the other staff, a note goes into the beat that starts at its time with the same note value
(a rest, or a chord without that pitch), in its own voice if it can, else in another one. If
there is none, it goes into an empty voice, which takes the rhythm of the note's voice as rests.
On a piano's two tab staves a note keeps its pitch and gets a free string of the other staff;
a pitch those strings can't reach, or a beat without a free string for it, counts as no room.
If neither is possible, nothing changes and a message names the bar. A beat whose notes all
moved away becomes a rest. Songs keep the staff of every note, also in a saved file.

## Effects

Each effect key toggles the effect on the note under the cursor, or on every selected note:
<kbd>P</kbd> palm mute, <kbd>I</kbd> let ring, <kbd>X</kbd> dead note, <kbd>G</kbd> ghost note,
<kbd>W</kbd> vibrato, <kbd>H</kbd> hammer-on or pull-off, <kbd>S</kbd> slide,
<kbd>B</kbd> bend, <kbd>A</kbd> accent, <kbd>O</kbd> harmonic. For the whole beat:
<kbd>K</kbd> tremolo picking, <kbd>D</kbd> down-stroke, <kbd>U</kbd> up-stroke. If every
selected note already has the effect, the key removes it from all.
<kbd>B</kbd> sets a bend of one whole tone; other bends (pre-bend, release, ¼ to 3 tones) and the
whammy bar are in the [Note tab's details](/getting-started/inspector/#bends-and-the-whammy-bar);
<kbd>Shift</kbd>+<kbd>B</kbd> opens the [bend editor](/how-to/edit-bends/) to shape a bend point by point.

## Strokes

A beat can say how its strings are struck. Set it in the Note tab's
**Strum** group, or with <kbd>D</kbd> and <kbd>U</kbd> for a pick stroke:

- **Pick stroke** down or up (<kbd>D</kbd>, <kbd>U</kbd>): the down-bow sign (⊓) or the
  up-bow sign (V) above the tab, or above the standard notation when the track has no tab.
- **Strum** (brush) down or up: a straight arrow left of the chord, on the standard notation
  and on the tab. A strum played from the low strings to the high ones (down) points up, towards
  the higher notes; one played back (up) points down. A strum set here plays at the natural
  speed of a strum; one imported from Guitar Pro keeps its length.
- **Arpeggio** down or up: a wavy arrow, the chord rolled slowly, string after string.

A click on the pressed tile takes the stroke away. Rests have no stroke to show.

## Dynamics

Every beat has a dynamic, from *ppp* to *fff*; a new song starts at *mf*. It sets how loud the
beat plays, and the score shows it where it changes: under the standard notation (under the tab
when a track shows tab only, under the drum staff for drums). Rests have no
dynamic: the next note shows whether it changed.

<kbd>Alt</kbd>+<kbd>Page up</kbd> makes the beat under the cursor, or every selected beat, one
step louder (*p* to *mp*, *mf* to *f*), <kbd>Alt</kbd>+<kbd>Page down</kbd> one step softer.
Each beat steps from its own dynamic, so a crescendo you wrote stays one. The Note tab's
**Dynamics** tiles set one dynamic for all of them. The stylesheet can
[hide the dynamics](/how-to/stylesheet/#notation); they still play.

### Crescendo and decrescendo

A **hairpin** makes the music grow louder (crescendo, opening) or softer (decrescendo,
closing) over several beats. Select the beats and click the **Crescendo** or **Decrescendo**
tile under the Dynamics tiles; a click on the pressed tile takes the hairpin away. The hairpin
leads to the dynamic of the beat after it: write *p* on its first beat and *f* on the beat after
it for a crescendo from *p* to *f*. It is drawn under the staff next to the dynamics, and goes
on over bar lines and line breaks.

Playback follows it: each beat under the hairpin is a little louder (or softer) than the one
before, and the beat after it plays at the target dynamic. A hairpin whose next dynamic doesn't
go its way (a crescendo to the same or a softer dynamic, or with nothing after it) changes the
loudness by one step, *mf* to *f* for example. Guitar Pro 6, 7 and 8 files bring their hairpins
along (Guitar Pro 5 files have none). **Hide dynamics** in the stylesheet hides the hairpins
too; they still play.

## Bars

<kbd>Ctrl</kbd>+<kbd>Insert</kbd> inserts an empty bar before the cursor's bar and
<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Insert</kbd> after it, in all tracks, with the same time
and key signature; <kbd>→</kbd> past the end of the song adds one
there ([Move the cursor](#move-the-cursor)). <kbd>Ctrl</kbd>+<kbd>Delete</kbd> deletes the
cursor's bar or the selected bars, in all tracks; the last bar can't be deleted.

## Undo and redo

Every command is one undo step, however many notes it touches.
<kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes and <kbd>Ctrl</kbd>+<kbd>Y</kbd> redoes.

## The Edit panel

The [Edit panel's Note tab](/getting-started/inspector/#the-note-tab) ([<kbd>F2</kbd>](/getting-started/panels/))
has the same commands as tiles, and shows what the selected notes have (at the end slot, the
ghost rest; a song always has a cursor, so the tab always has a beat to show): their note value,
voice, dynamic and techniques are highlighted. Its **More…** opens the rarer techniques in
place. Inserting, deleting and duplicating bars and the time and key signature are in the
[Bar tab](/getting-started/inspector/#the-bar-tab).
