---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Enter tab with the keyboard
description: Type notes, note values, rests, ties, voices, effects and dynamics, and add bars.
---

Put the cursor where the note goes and type the fret. Every instrument but the drums has strings
and tab, so a piano or a violin is written the same way
([Strings and tab for every instrument](/how-to/add-a-track/#strings-and-tab-for-every-instrument)).
A piano also has a [pedal and fingering](/how-to/piano/).
The [Edit panel's Note tab](/getting-started/inspector/#the-note-tab) has a tile for every
command, and every key is in the [shortcut reference](/reference/keyboard-shortcuts/).

## The keys you use most

| Keys | What they do |
|---|---|
| <kbd>0</kbd> … <kbd>9</kbd> | Set the fret, or add a note on an empty string |
| <kbd>←</kbd> <kbd>→</kbd> / <kbd>↑</kbd> <kbd>↓</kbd> | Previous or next beat / string above or below |
| <kbd>+</kbd> <kbd>-</kbd> | Shorter or longer note value (while the song plays: [faster or slower](/how-to/practise/#speed)) |
| <kbd>.</kbd> | Dot |
| <kbd>R</kbd> | Rest |
| <kbd>T</kbd> | Tie to the note before; a new tied note takes its pitch and effects |
| <kbd>Delete</kbd> | Remove the note (on a rest: the beat) |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> | [Undo / redo](/how-to/undo-and-redo/); every command is one step |

## Type frets

Type a digit to set the fret of the note on the cursor's string, or to add a note there. Two
digits within about half a second make a two-digit fret (<kbd>1</kbd> <kbd>2</kbd> is fret 12),
up to 30. A new beat gets the note value of the one before it, so a run of eighths needs the
value only once. On a drum staff the digits are drum numbers ([Enter drums](/how-to/enter-drums/)).

With a selection, a digit sets **every selected note** to that fret, each on its own string.
<kbd>Delete</kbd> or <kbd>Backspace</kbd> removes the note on the cursor's string, or the
selected notes; pressed on a note twice, it first leaves a rest, then removes the beat.

## Hear your edits

A beat you change plays once, so you hear what you wrote: type a fret and the whole beat sounds,
on its track only, with that track's sound and effects. It works the same for
[drums](/how-to/enter-drums/), the [fretboard and the other instruments](/how-to/instrument-view/),
and changes to effects and dynamics.

- The **speaker button** beside **Count-in** switches it off and on, as does
  [**Hear notes as you edit**](/getting-started/settings/#playback) in the settings. It is on to
  start with.
- The beat sounds as long as it is written, at most about two seconds. The next change takes its
  place.
- The track is heard even if it is muted or another one is soloed.
- Nothing sounds while the song plays, when the cursor moves, after undo, redo or pasting, when
  you change a selection of several beats, or when you remove a beat's last note.
- A new note value alone makes no sound, and neither does a change that moves the beats after
  it, such as turning a beat into a grace note.

## Move the cursor

- <kbd>←</kbd> <kbd>→</kbd> by a beat; <kbd>↑</kbd> <kbd>↓</kbd> by a string, past the
  outer strings to the staff above or below.
- <kbd>Ctrl</kbd>+<kbd>→</kbd> to the next bar; <kbd>Ctrl</kbd>+<kbd>←</kbd> to the start of the
  bar, then to the previous bar. While the music plays, the music follows.
- <kbd>Ctrl</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> to the previous or next track, in the same bar.
- <kbd>Home</kbd> and <kbd>End</kbd> to the start and end of the bar; with <kbd>Ctrl</kbd>, of
  the song.

**The end slot.** After the last beat of a bar that isn't full, a faint **ghost rest** shows the
beat that typing adds, with its note value. Type a fret to make it a note, or press
<kbd>Enter</kbd> to keep it as a rest. An empty bar is all end slot.

**Past the end of the song,** <kbd>→</kbd> on the last beat of a full last bar adds an empty
bar in all tracks (with the last bar's time and key signature); <kbd>Ctrl</kbd>+<kbd>→</kbd> in
the last bar adds one at once. A held key and <kbd>Shift</kbd>+arrows never add a bar.

## Note values, dots and tuplets

<kbd>+</kbd> makes the note value one step shorter, <kbd>-</kbd> one step longer (also on the
number pad); <kbd>.</kbd> adds or removes a dot. <kbd>Shift</kbd>+<kbd>T</kbd> makes a triplet,
or removes it. The Edit panel's **Note** tab has tiles for the tuplets 6 and 5 and the double dot, and
the 64th and the 7 behind **▾**.
At the end slot the value applies to the next beat; with a selection, to every selected beat.

**Any other tuplet:** click **7:4** in the Note tab and type how many notes are played in the time
of how many, for example 7 : 5, then **Set** or <kbd>Enter</kbd>. The score shows both numbers when
the second isn't the usual one.

**A tuplet inside another one,** for example a triplet in a quintuplet: select the beats of the
quintuplet that become the triplet, click **▾** at the end of the note values and choose
**Tuplet in a tuplet…**, type 3 : 2 and click **Set**. The score draws one bracket around the other, and the status bar shows "3:2 in
5:4". A click on the pressed **3** takes the inner tuplet away and leaves the outer one;
**No tuplet** takes both away. Two levels are possible.

## Rests, ties and beats

- <kbd>R</kbd> turns the beat into a rest; at the end slot it adds a rest, so pressing it again
  fills the bar. <kbd>Enter</kbd> at the end slot does the same.
- <kbd>T</kbd> ties the note to the one before it on the same string; on an empty string it
  copies that note and ties it.
- <kbd>Insert</kbd> inserts a rest before the cursor, <kbd>Alt</kbd>+<kbd>Insert</kbd> after it.
- <kbd>Shift</kbd>+<kbd>Delete</kbd> deletes the beat and closes the gap, as <kbd>Delete</kbd>
  does on a rest. On a chord, <kbd>Delete</kbd> removes only the note on the cursor's string.

## Voices

A bar has up to four voices. <kbd>Ctrl</kbd>+<kbd>1</kbd> to <kbd>Ctrl</kbd>+<kbd>4</kbd> move
the cursor to that voice, to its nearest beat or its end slot; typing there starts the voice.
On the track you write on, the notes, stems and rests of the other voices are grey, in tab and
notation; not while the song plays, in print or in a PDF file.

## Effects

Each key toggles the effect on the note under the cursor or every selected note (if all have it,
it removes it from all):

| Key | Effect | Key | Effect |
|---|---|---|---|
| <kbd>P</kbd> | Palm mute | <kbd>H</kbd> | Hammer-on or pull-off |
| <kbd>I</kbd> | Let ring | <kbd>S</kbd> | Slide |
| <kbd>X</kbd> | Dead note | <kbd>B</kbd> | Bend ([Edit bends](/how-to/edit-bends/)) |
| <kbd>G</kbd> | Ghost note | <kbd>A</kbd> | Accent |
| <kbd>W</kbd> | Vibrato | <kbd>O</kbd> | Harmonic |

For the whole beat: <kbd>K</kbd> tremolo picking, <kbd>D</kbd> down-stroke, <kbd>U</kbd>
up-stroke, <kbd>Shift</kbd>+<kbd>G</kbd> [grace note](/how-to/grace-notes/). The rarer techniques are behind **▾** in the Note tab's **Technique** group
([Guitar techniques](/how-to/guitar-techniques/)).

### Fades

**Fade in**, **Fade out** and **Volume swell** in the **Technique** group turn the volume of a beat up from
silence, down to silence, or up and down again, as with the guitar's volume knob. In the score they are
filled wedges: a [crescendo](#crescendo-and-decrescendo) is open, and is about how hard you play over
several beats.

### Stop a let ring: ring break

A let ring note sounds until the next note on its string, so the strings a new chord doesn't
use keep ringing. To stop everything at a chord change, select the first beat of the new chord
and press <kbd>Shift</kbd>+<kbd>I</kbd> (or choose **Ring break** behind **▾** in the Note tab's **Technique** group). Every note of
that staff that is still ringing on from a let ring stops where the beat starts; a note keeps at
least its written length. The dashed let ring line ends before the beat and a new one starts on
it, with its own "let ring" label.

- The beat can be a rest, or have notes without let ring: the break stops what rang before it.
  Notes on the break beat itself ring as usual.
- With several beats selected, the break goes on the first of them. Press the key again, or
  choose **Ring break** again, to remove it.

## Strokes

Set in the Note tab's **Strum** group, or <kbd>D</kbd> and <kbd>U</kbd> for a pick stroke. A
click on the pressed tile removes the stroke.

- **Pick stroke** down or up: ⊓ or V above the tab (above the standard notation without tab).
- **Strum** (brush) down or up: a straight arrow left of the chord. A down strum points up,
  towards the higher notes.
- **Arpeggio** down or up: a wavy arrow, the chord rolled slowly.

**Strum** in the Note tab's **Details** has the kind, and two sliders for a strum. With several
beats selected they set all strums among them; each drag is one undo step.

- **Strum length:** the time from the first to the last string, from very short to a quarter
  note, shown as a note value and in milliseconds. **Natural length** goes back to the speed of a
  hand, which is what a new strum has.
- **Strum position:** at the right the first string sounds on the beat, which is what a new strum
  has. Further left the strum begins earlier, until at the left the last string sounds on the beat.

Double-click a slider to reset it.

## Dynamics

Every beat has a dynamic from *ppp* to *fff* (a new song starts at *mf*), which sets how loud it
plays. The score shows it where it changes, under the staff.

- <kbd>Alt</kbd>+<kbd>Page up</kbd> / <kbd>Page down</kbd>: one step louder or softer for the
  beat or every selected beat, each from its own dynamic.
- The Note tab's **Dynamics** tiles set one dynamic for all.

### Crescendo and decrescendo

Select the beats and click the crescendo or decrescendo sign under **Marks** (click again to
remove it). The hairpin leads to the dynamic of the beat after it: *p* on its first beat and
*f* after it is a crescendo from *p* to *f*. Each beat under it starts a little louder (or
softer), and a held note or chord swells or fades while it sounds, right up to the next attack.
Without a fitting target dynamic, the loudness changes by one step.

Drum hits only get louder or softer from hit to hit. An
[instrument plugin](/how-to/choose-a-sound/#instrument-plugins) swells held notes if it follows
MIDI expression (CC 11).

[Page and style](/how-to/stylesheet/#notation) can hide dynamics and hairpins; they still play.

## Move and transpose notes

| Keys | What they do |
|---|---|
| <kbd>Alt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> | Move the note to the string above or below, keeping its pitch |
| <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> | Transpose a semitone |
| <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>Page up</kbd> <kbd>Page down</kbd> | Transpose an octave |

On a string without a note, the keys work on the whole beat; with a selection, on every selected
note. A transposed note stays on its string while the fret fits, else it moves to the nearest
free string. If a note can't go where it should, nothing changes and a message says why. The
Note tab's **Pitch** group has the same commands.

## Move notes to the other staff

On a grand staff (a piano, with **Grand staff** in the Track tab's **Notation**),
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>↑</kbd> and <kbd>↓</kbd> move the note under the cursor
(or the whole beat, or the selection) to the staff above or below, at the same time and pitch.
It joins the beat that starts there with the same note value, or a free voice. If there is no
room, nothing changes and a message names the bar.

## Bars

<kbd>Ctrl</kbd>+<kbd>Insert</kbd> inserts an empty bar before the cursor's bar,
<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Insert</kbd> after it, in all tracks.
<kbd>Ctrl</kbd>+<kbd>Delete</kbd> deletes the cursor's bar or the selected bars (the last bar
of a song stays). Time and key signatures are in the
[Bar tab](/getting-started/inspector/#the-bar-tab).
