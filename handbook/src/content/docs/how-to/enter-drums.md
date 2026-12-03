---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Enter drums
description: Type drum notes with their General MIDI numbers.
---

## Type drum numbers

On a drum staff the digits are General MIDI drum numbers, not frets: <kbd>3</kbd>
<kbd>6</kbd> is the kick (36), <kbd>3</kbd> <kbd>8</kbd> the snare, <kbd>4</kbd>
<kbd>2</kbd> the closed hi-hat. Type both digits within about half a second. A number that is
not in the song's drum kit is refused with a message.
<kbd>↑</kbd> <kbd>↓</kbd> move through the notes of the beat, from the top of the staff
down. <kbd>Delete</kbd> removes the note the cursor is on.

All other keys work as on strings: [enter tab](/how-to/enter-tab/). To build a groove from
parts, copy a pattern and [merge](/how-to/copy-and-paste/#paste-modes) it. With
[paste special](/how-to/copy-and-paste/#paste-special) you can paste only some pieces (say the
kick and snare), fill bars with a pattern, and remap a piece, the closed hi-hat to the ride for
instance.

## The drum grid

The **Drum grid** panel (**View** menu, or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd>) shows
a drum track as a timeline of the whole song: one lane per drum sound, one tile per step, and a
ruler on top with the bar numbers and the beats of each bar. Scroll sideways to move through the
song. It is tabbed with the mixer along the bottom and comes up by itself the first time the
cursor goes onto a drum staff.

**The grid and the score share the cursor.** A blue line in the grid shows where the score's
cursor is, and the grid scrolls to it when it leaves the view: click somewhere in the score, or
move with the keys, and the grid follows. When the cursor is on another track, the line stands
at the start of its bar, more faintly. The other way round, a click on a tile, or on the ruler,
puts the score's cursor on that beat of the drum track and scrolls the score there. While the
song plays, an orange line shows the playhead and the grid keeps it in view.

**Lanes.** A song whose drum track has no lanes set up yet (a new song, or one imported from
Guitar Pro) shows a standard kit, each sound in its plain form (no rim shot or side stick), top
to bottom as you see a drum set: crash 1 and 2, ride and ride bell, hi-hat (closed), high, mid
and floor tom, snare, kick.
Every other sound that has a hit in the song is shown too, so nothing is hidden, next to its
family: a rim shot under the snare, extra toms between the toms (high to low), a china or a
choked crash with the crashes, the open hi-hat under the hi-hat; other percussion comes last.

Guitar Pro's kits name each sound with the way it is played, in brackets: *(hit)* is a normal
stroke, *(choke)* a cymbal stopped by hand, *(rim shot)*, *(side stick)*, *(open)* and so on.
The grid leaves out *(hit)* and shows the other ways (hover over a name for the full one).

**One lane per sound.** A kit often has several pieces for the same sound: pieces that play the
same note and differ only in their name or how they are written, or the two kicks (35 and 36)
and the two snares (38 and 40). They share one lane, which shows the hits of all of them; a new
hit goes to the piece the song plays most. Sounds that really differ keep lanes of their own:
the open and the closed hi-hat, the ride and the ride bell, toms of different pitch. No two
lanes share a name.

After each lane's name, in a lighter colour, stand its **General MIDI numbers**, for example
`Kick 35 · 36`: the numbers that play that sound when you type them in the drum track's tab.

Set the lanes up the way you like; the setup is saved with the drum track in the song, so it
opens the same way next time, and bandmates see it too. Every change is one undo step.

- **Drag** a lane's name up or down to move it; or focus the name and press
  <kbd>Alt</kbd>+<kbd>Up</kbd> or <kbd>Alt</kbd>+<kbd>Down</kbd>.
- **Add lane…** shows another sound: the other sounds of the track's kit, and the sounds of the
  General MIDI kit the track's kit lacks, each once, with its General MIDI numbers, and never
  one that already has a lane. Type in its search field to narrow the list, for example *tom*
  for every tom that has no lane yet, or a number such as *49*; the arrow keys choose and <kbd>Enter</kbd>
  adds. The list stays open, so you can add several sounds in a row; <kbd>Esc</kbd> closes it. Such a sound is written in grey until it has a hit;
  the first hit adds it to the track's kit, in the same undo step.
- The **×** at a lane's name hides it; it is there for lanes without hits. A sound with hits is
  always shown: if the saved setup doesn't have it, it comes after the others.
- **Add lane… → Standard lanes** (or search *standard*) takes the saved setup away: back to
  the standard kit.

Which drum track it shows picks itself. A song with one drum track needs no choice: the grid
shows that track, whatever track the cursor is on, and names it. With several drum tracks, a
drop-down lists them by name. It starts on the cursor's track if that is a drum
track, else on the first one. Choosing a track moves the score's cursor to it, in the bar the
cursor is in, and scrolls the score there. When the cursor moves onto another drum track in the
score, the drop-down follows it. A song without a drum track shows a hint instead: add one with
**Add track** in the [Edit panel's Song tab](/getting-started/inspector/#the-song-tab).

- **Click** a tile to focus it: it gets a ring, and the score's cursor goes to that beat.
  **Click the focused tile** to set a hit (at mf), or to clear the hit it has. A quick
  **double-click** on any tile does both at once: it focuses the tile and sets or clears its
  hit, as one change. The score changes at once, and each hit set or cleared is one undo step.
- **Shift+click on the focused tile** (or <kbd>Shift</kbd>+<kbd>Enter</kbd>) sets a loud hit
  (f) with an accent; an accent shows as a small mark.
- The **mouse wheel** scrolls as in the score: sideways through the song, with
  <kbd>Shift</kbd> up and down through the lanes.
- <kbd>Alt</kbd>+**wheel** over a set tile, or <kbd>Page up</kbd> and <kbd>Page down</kbd> on a
  focused one, change its velocity from ppp to fff; the strength of the colour shows it.
- The arrow keys move between the tiles, also across bar lines, <kbd>Enter</kbd> presses one,
  <kbd>Esc</kbd> goes back to the score.
- **Step** chooses the grid: sixteenths, eighths, thirty-seconds, or the triplet grids 1/12 and
  1/24. Hits that are not on the chosen grid (a triplet on a sixteenth grid) are not shown; the
  panel counts them.
- The grid shows the hits of **every voice** of the drum staff: drums are usually written in
  two voices, the hands with stems up (voice 1) and the feet with stems down (voice 2).
  Clearing a hit takes it out of whichever voice has it. A new hit goes into the voice the song
  already uses most for that sound; a sound the song doesn't use yet goes where the song puts
  the sounds played the same way (feet: the kicks and the pedal hi-hat; hands: everything
  else), and in an empty drum track the feet go into voice 2, the hands into voice 1.

**How long the notes are.** Within a voice, a hit lasts until the next hit (or the end of the
bar), so there are no rests between hits: four kicks on the quarters of a sixteenth grid are
four quarter notes. Setting a hit shortens the hit before it; clearing one lengthens the hit
before it over the gap, and a cleared first hit of a bar leaves rests up to the next one. Where
the gap is one plain or dotted value that fits the beat, the hit gets that value (beat 1 to the
"and" of 2 is a dotted quarter); where it isn't (beat 1 to the "e" of 3), the hit lasts to a
beat and rests fill the rest, because drum notes aren't tied. Only the part between the hit
before and the hit after the one you change is rewritten, so a bandmate's edits elsewhere in the
same bar survive. On the triplet grids, and in a part of a bar that has triplets, the grid splits
the note or rest it hits instead, as before. Every hit has its own velocity, shown in the
[Edit panel's Note tab](/getting-started/inspector/#the-note-tab) as the note's dynamic.

### Select, copy and paste

- **Drag** across the tiles to select them: a rectangle of lanes and steps, also across bar
  lines (past the grid's edge the view scrolls along). Or click a tile and **Shift+click**
  another: everything between them is selected; a further Shift+click changes where the
  selection ends. <kbd>Shift</kbd> with the arrow keys selects from the focused tile,
  <kbd>Ctrl</kbd>+<kbd>A</kbd> selects the whole grid. <kbd>Esc</kbd> drops the selection (a
  second <kbd>Esc</kbd> goes back to the score); so does a click.
- <kbd>Ctrl</kbd>+<kbd>C</kbd> copies the selected hits, <kbd>Ctrl</kbd>+<kbd>X</kbd> cuts them,
  <kbd>Delete</kbd> or <kbd>Backspace</kbd> clears them. Without a selection they work on the
  focused tile.
- <kbd>Ctrl</kbd>+<kbd>V</kbd> pastes at the selection's top left, or at the focused tile. What
  you copied from several lanes goes onto the same sounds (in another drum track: the sounds
  with the same name); what you copied from one lane goes onto the lane you paste on, so a
  hi-hat pattern can become a ride pattern. The pasted area replaces what was there, and is
  selected afterwards, ready to paste again further on.
- A paste, a cut or a clear is one undo step. What you copied stays until you copy again, also
  when you switch to another drum track or song.
