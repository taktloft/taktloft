---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Copy and paste
description: Select, copy, cut, paste over, insert or merge, paste special (rhythm, pitches, effects, dynamics, drum pieces, several tracks, other tunings), fill bars, and duplicate bars.
---

Select, then <kbd>Ctrl</kbd>+<kbd>C</kbd> to copy, <kbd>Ctrl</kbd>+<kbd>X</kbd> to cut and
<kbd>Ctrl</kbd>+<kbd>V</kbd> to paste at the cursor. <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd>
copies the bars on all tracks, <kbd>Ctrl</kbd>+<kbd>D</kbd> duplicates them.

## Select

- <kbd>Shift</kbd>+<kbd>←</kbd> <kbd>→</kbd> extend the selection by a beat,
  <kbd>Shift</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> to the staff above or below.
- <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>→</kbd> selects from the cursor to the end of its bar
  and no further. With the cursor on the last beat of the bar, it selects the next bar as well,
  and each further press adds one more bar. <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>←</kbd> is the
  mirror: it selects back to the first beat of the bar, then adds the previous bar, and so on.
- Drag a rectangle, or Shift+click ([mouse](/how-to/edit-with-the-mouse/)).
- Double-click a beat to select its bar on that track
  ([mouse](/how-to/edit-with-the-mouse/#select-a-bar)).
- <kbd>Alt</kbd>+drag selects only the notes inside the rectangle
  ([single notes](/how-to/edit-with-the-mouse/#select-single-notes)); copying them keeps the
  rhythm of their beats and leaves the other notes out.
- <kbd>Ctrl</kbd>+<kbd>A</kbd> selects the whole song; <kbd>Esc</kbd> clears the selection.

The selection is shown on the staves it covers. Looping uses its bars
([looping](/getting-started/play/#loop-a-passage)).

## Copy, cut and paste

<kbd>Ctrl</kbd>+<kbd>C</kbd> copies the selection, <kbd>Ctrl</kbd>+<kbd>X</kbd> cuts it (the
content becomes rests), <kbd>Ctrl</kbd>+<kbd>V</kbd> pastes at the cursor. The first copied
staff goes to the cursor's staff, the next ones to the staves below it. Drums can't go onto
strings or notes, and the other way round; those staves are skipped with a message. Between
two fretted staves the frets are kept as they are (string and fret stay), even when the tuning
differs; notes on a string the target doesn't have, say string 5 pasted onto a four-string
bass, are left out, and Taktloft says how many. A fretted staff and a keyboard staff convert
by pitch. [Paste special](#paste-special) can keep the pitch instead.

If the copy is longer than the song is from the cursor on, Taktloft adds the bars it needs at
the end of the song and fills them with the rest, so nothing is cut off. A new bar takes the
time signature of the copied bar that goes into it (when you copied whole bars), otherwise the
time signature of the song's last bar; its key is that of the last bar. Undo takes back the
paste and the new bars in one step.

### Copy all tracks

<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd> copies the bars of the selection on **all
tracks** of the song, however many tracks the selection covers: select one bar on one track
(a double-click on a beat does) and you get that bar of the whole band. Without a selection it
copies the cursor's bar on all tracks. **Hidden tracks are copied too**, and
<kbd>Ctrl</kbd>+<kbd>V</kbd> pastes them even though you don't see them: the first track goes on
the cursor's track and the others on the tracks after it, in the order of the song, shown or
hidden. A selection that starts or ends inside a bar counts as its whole bars.

The same goes for a selection you drag over several tracks in the
[track overview](/getting-started/panels/#the-track-overview): <kbd>Ctrl</kbd>+<kbd>C</kbd> and
<kbd>Ctrl</kbd>+<kbd>X</kbd> take every track from the first to the last you dragged over, the
hidden ones in between included (the overview highlights all of them, the score the ones it
shows), and <kbd>Ctrl</kbd>+<kbd>V</kbd> pastes them all, track for track. After such a paste the
pasted bars are selected on all those tracks, so you can copy them on at once. A selection you
make in the score itself, with the keys or the mouse, copies the staves it shows, and a paste
of it goes onto the staves you see below the cursor.

Taktloft also puts the notes on the system clipboard as ASCII tab, so you can paste them into
a text. Where the system allows it, the same notes go beside it as MusicXML, in the web format
`web application/vnd.recordare.musicxml+xml`, which another program has to know. A selection of more than 1,000 beats, counted over all its
staves, goes there as ASCII tab only. For a notation program, [save a MusicXML file](/how-to/print-and-export/#save-as-musicxml). Pasting back into Taktloft uses the exact copy. If you copied the text of a MusicXML
document in another program since, its notes are pasted at the cursor. Drum notes whose sound the
track's kit doesn't have are left out, and Taktloft says how many. With any other text,
<kbd>Ctrl</kbd>+<kbd>V</kbd> says there is nothing to paste. Reading ASCII tab is on the
roadmap ([#156](https://github.com/taktloft/taktloft/issues/156)).

## Paste modes

- **Overwrite** (<kbd>Ctrl</kbd>+<kbd>V</kbd>): the pasted notes replace what is in their time
  span.
- **Insert** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd>): whole bars are inserted before the
  cursor's bar in all tracks, with their time signatures and tempo changes (and [automation](/how-to/automation/#copy-paste-and-arrange)); anything else
  is inserted before the cursor beat and pushes the rest to the right.
- **Merge** (<kbd>Ctrl</kbd>+<kbd>M</kbd>): the pasted notes are combined with the notes
  already there. Copy a hi-hat pattern of eighth notes and merge it onto a kick and snare
  groove of quarter notes, and you get one bar with all three; the kick and snare keep their
  places. If the rhythms can't be written together, the pasted beats go into a free voice and
  Taktloft says so.

Whole bars carry their [automation](/how-to/automation/#copy-paste-and-arrange) points along.
A paste is one undo step.

## Paste special

<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd> (also **▾** beside paste in the Edit panel's
Note tab) opens a dialog with everything a plain paste can't say. <kbd>Tab</kbd> moves
through the fields, <kbd>Enter</kbd> pastes, <kbd>Esc</kbd> cancels. Taktloft remembers what you
chose until you close the window.

- **Mode:** overwrite, insert or merge, as above.
- **What to paste.** *Everything* is the plain paste. The others write over the notes that are
  there, in place, and ignore the mode and the bars' properties:
  - **Rhythm only:** the clip's durations and rests, with your notes. The notes that sound in
    the target, in order, go one after the other onto the clip's sounding beats, and start
    again from the first when the clip has more; a note tied to the one before it in the clip
    stays tied to it. A rest in the clip is a rest. A target without notes ends up with rests.
  - **Pitches and frets only:** the clip's notes on the target's own rhythm, in order. The
    target keeps its durations, rests, effects and dynamics; the clip's notes start again from
    the first when the target has more beats.
  - **Effects and articulations only:** the note effects (palm mute, bends, slides, accents and
    so on) and the beat marks (strokes, tremolo picking, slap) of the clip's beats, put on the
    target's notes that start at the same moment. A note takes the effects of the clip's note
    on the same string (or pitch); on strings and pitches it falls back to the note at the same
    place in the chord. Frets, rhythm and dynamics stay.
  - **Dynamics only:** the beat's dynamic and the per-note dynamics, in the same way.
- **Paste it this many times** puts the clip after itself that often, in one undo step.
  **Fill this many bars** repeats the clip until that many bars are filled, starting at the
  cursor's bar, and cuts it at the end: a two-bar clip filling five bars ends after its first
  bar. With insert, a clip of whole bars inserts exactly that many bars. A clip that is only
  part of a bar is repeated until the end of the last bar. Bars past the end of the song are
  added, as for any paste.
- **Paste into these tracks:** the checked tracks, in order. By default these are the cursor's
  track and as many after it as the clip has staves, as with a plain paste. A clip with one
  staff goes into every checked track at once (fan-out); a clip with several gives its first
  staff to the first checked track, its second to the second, and so on.
- **Drum pieces** (for a drum clip). The clip's pieces are listed: uncheck one to leave it out.
  Merge keeps each piece apart, so a hi-hat pattern merged onto a kick and snare groove adds to
  it. With overwrite and some pieces left out, only the pasted pieces are cleared where they
  land: paste a kick pattern with only the kick checked, and the target's hi-hat and snare
  stay. The arrow to the right of each piece **remaps** it to another piece of the kit, for
  example the closed hi-hat to the ride.
- **Between different tunings and instruments** (for strings and keys). *Keep the frets* is the
  default. *Keep the pitch* finds a string and fret for every note on the target's tuning: the
  lowest fret that is within reach of where the hand was on the notes before, chords on
  different strings. A note the target's strings can't reach, too low or too high, moves by
  whole octaves into range, and Taktloft says how many it moved. **Move by octaves** shifts
  all pitches first, for example one octave down for a guitar riff on a bass. A tied note stays
  on its string.

Drums and melodic instruments never exchange notes. Section copies across all tracks are
described under [Duplicate](#duplicate).

## Duplicate

<kbd>Ctrl</kbd>+<kbd>D</kbd> copies the selected bars, in all tracks, right after the last of
them, with their time signatures, tempo changes, automation points and section marks. Without a selection it
duplicates the cursor's bar.
