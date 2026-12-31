---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Enter drums
description: Type drum notes with their General MIDI numbers.
---

Open the **Drum grid** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd>) and click tiles to set
hits (<kbd>Shift</kbd>+click for an accent, <kbd>Alt</kbd>+click for a ghost note), or type
General MIDI drum numbers in the drum staff: <kbd>3</kbd> <kbd>6</kbd> is the kick.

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
cursor goes onto a drum staff, unless the [drum kit](/how-to/instrument-view/#the-drum-kit) is
open.

### Enter and change hits

Each hit is a **diamond** at its exact time. Its size is the velocity, from a dot (ppp) to nearly
the height of the row (fff). A ring marks an accent, a hollow diamond a ghost note.

Three **modes** in the toolbar say what the mouse does on the tiles:

| Mode | Click | Drag |
| --- | --- | --- |
| **Select** (<kbd>V</kbd>) | goes to the tile, never changes a hit | selects |
| **Single** (<kbd>N</kbd>) | sets or clears a hit | selects |
| **Paint** (<kbd>P</kbd>) | sets or clears a hit | sets a hit at every line you cross |

A tap on a mode's key switches to it. Hold the key to use the mode only for as long as you hold
it. A stroke in Paint that starts on a hit clears instead, and one that starts on an empty tile
leaves the hits it passes as they are. <kbd>Esc</kbd> during a drag takes it back.

| Mouse (Single and Paint) | Keyboard | Sets |
| --- | --- | --- |
| Click | <kbd>Enter</kbd> | a hit at the chosen level; on a hit: clears it |
| <kbd>Shift</kbd>+click | <kbd>Shift</kbd>+<kbd>Enter</kbd> | an accent (f); on an accent: back to a normal hit |
| <kbd>Alt</kbd>+click | <kbd>Alt</kbd>+<kbd>Enter</kbd> | a ghost note (p); on a ghost note: back to a normal hit |

A stroke in Paint starts with the tile you press. From there it sets a hit where you cross the
vertical line a diamond sits on, so a diagonal across the lanes gives one hit per line. In a lane
where you cross no line, the tile under the mouse gets the hit: a stroke straight down sets the
same beat on every lane. A lane you only slip into and leave on the same side, without crossing a
line, gets none. Shift and Alt work for a stroke too. A ghost note is in parentheses in the score. Where
the desktop uses <kbd>Alt</kbd>+click itself (some Linux desktops), use
<kbd>Alt</kbd>+<kbd>Enter</kbd>.

**Velocity.** The buttons **ppp** to **fff** choose the level of new hits; in a narrow panel they
are a drop-down. To change hits that are there:

- <kbd>Page up</kbd> and <kbd>Page down</kbd>, or <kbd>Alt</kbd>+wheel over a hit: one level
  louder or softer.
- <kbd>Alt</kbd>+drag a hit up or down.
- <kbd>1</kbd> to <kbd>8</kbd>: ppp to fff, also for new hits.

With a [selection](#select-copy-and-paste) these change all its hits. Every click, stroke and
turn of the velocity is one undo step.

### Fast with the keyboard

The arrow keys move between the tiles, also across bar lines. <kbd>Ctrl</kbd>+<kbd>↑</kbd> and
<kbd>↓</kbd> go by category (crashes, toms, snare …), <kbd>Ctrl</kbd>+<kbd>←</kbd> and
<kbd>→</kbd> by bar.

A **letter** sets or clears a hit of its drum at the focused tile's time, whatever lane you are on:

| Key | Drum | Key | Drum |
| --- | --- | --- | --- |
| <kbd>K</kbd> | kick | <kbd>U</kbd> | high tom |
| <kbd>S</kbd> | snare | <kbd>I</kbd> | mid tom |
| <kbd>H</kbd> | closed hi-hat | <kbd>O</kbd> | floor tom |
| <kbd>J</kbd> | open hi-hat | <kbd>C</kbd> | crash |
| <kbd>R</kbd> | ride | | |

With <kbd>Shift</kbd> it is an accent, with <kbd>Alt</kbd> a ghost note. The lane names show the
letters. A drum without a lane gets one with its first hit.

### Lanes, cursor and resolution

**The grid and the score share the cursor.** A blue line in the grid shows where the score's
cursor is, and the grid scrolls to it when it leaves the view: click somewhere in the score, or
move with the keys, and the grid follows. When the cursor is on another track, the line stands
at the start of its bar, more faintly. The other way round, a click on a tile, or on the ruler,
puts the score's cursor on that beat of the drum track and scrolls the score there; a click on a
beat number in the ruler also selects that beat (Shift+click: several beats). While the
song plays, an orange line shows the playhead and the grid keeps it in view.

**Lanes.** A drum track whose lanes you haven't set up (a new song, or one imported from
Guitar Pro) shows a standard kit, each sound in its plain form (no rim shot or side stick), top
to bottom as you see a drum set: crash 1 and 2, ride and ride bell, hi-hat (closed), high, mid
and floor tom, snare, kick.
Every other sound that has a hit in the song is shown too, so nothing is hidden, in its group:
a rim shot under the snare, extra toms between the toms (high to low), a choked crash with the
crashes, the open hi-hat under the hi-hat.

**Groups.** Every lane belongs to the group of its drum or cymbal: **Crash**, **China**,
**Splash**, **Ride**, **Hi-hat**, **Toms**, **Snare**, **Kick**, and **Percussion** for the
sounds of no drum or cymbal of the set (cowbell, tambourine, hand clap …). A sound goes by its
General MIDI number, or, for a Guitar Pro piece on another number, by the drum or cymbal its
name mentions. The lanes stand indented under their group's **header**: a chevron and the
group's name. The header's row is a **band** across the whole timeline with the group's name
in every bar, so you can tell which drum you are on far from the names. The groups start in the
order of a drum set, top to bottom: crashes, china and splash, ride, hi-hat, toms, snare, kick,
percussion. When you scroll down through a group's lanes, its header stays at the top until the
next group's header pushes it away.

Each group has its **own colour**, in the header, the band, a slim bar at the left of its lanes
and its hits; the tiles stay neutral. The colours are
chosen so they stay apart in the light and the dark theme and for colour-blind eyes, and the
name is always written in the header and the band, so colour is never the only cue.

- **Click** a header, or focus it and press <kbd>Enter</kbd>, to **collapse** the group or
  expand it again; <kbd>←</kbd> collapses, <kbd>→</kbd> expands (and on an expanded group goes to
  its first lane), <kbd>↑</kbd> and <kbd>↓</kbd> move between the headers and lane names. A
  collapsed header shows how many lanes it holds, and its band shows a mark at every step where
  one of its sounds has a hit (one mark however many sounds hit there). The marks can't be
  edited: expand the group to change its hits.
- The two buttons after **Add lane…** **collapse all** groups and **expand all** of them.
- The arrow keys in the grid skip a collapsed group.

Guitar Pro's kits name each sound with the way it is played, in brackets: *(hit)* is a normal
stroke, *(choke)* a cymbal stopped by hand, *(rim shot)*, *(side stick)*, *(open)* and so on.
The grid leaves out *(hit)* and shows the other ways (hover over a name for the full one).

After each lane's name, in a lighter font, stands its **General MIDI number**, for example
`Kick  36`: the number that plays that sound when you type it in the drum track's tab. Each
lane is one piece of the track's kit (or one General MIDI sound it lacks). A kit can have
several pieces with the same number, for example a crash's hit and its choke: they sound the
same, and each one with hits keeps its own lane. Two kicks (35 and 36) are told apart by their
numbers. No two lanes show the same name and number: where they would, a lane shows the
piece's full name.

Set the lanes up the way you like; the setup (the order of the groups and lanes, the hidden
lanes and which groups are collapsed) is saved with the drum track in the song, so it opens the
same way next time, and bandmates see it too. Every change is one undo step, collapsing and
expanding a group too.

- **Drag** a group's header up or down to move the group with its lanes; or focus the header
  and press <kbd>Alt</kbd>+<kbd>Up</kbd> or <kbd>Alt</kbd>+<kbd>Down</kbd>. A line in the accent
  colour shows where it goes.
- **Drag** a lane's name up or down to move it within its group; or click the name (it is
  highlighted) and press <kbd>Alt</kbd>+<kbd>Up</kbd> or <kbd>Alt</kbd>+<kbd>Down</kbd>. A lane stays in its group:
  dragged over another group it says so, and <kbd>Alt</kbd>+<kbd>Up</kbd> or
  <kbd>Alt</kbd>+<kbd>Down</kbd> stops at the group's edge.
- **Add lane…** shows another sound: the other sounds of the track's kit, and the sounds of the
  General MIDI kit the track's kit lacks, listed under their groups' names, each with a dot in
  its group's colour and its General MIDI number. The new lane goes at the end of its group; a
  group that wasn't shown comes in at its place in a drum set, a collapsed one expands. It never offers a
  number that already has a lane (that number sounds the same in the player), and each number
  once. Type in its search field to narrow the list, for example *tom* for every tom that has
  no lane yet, a group such as *ride*, or a number such as *49*; the arrow keys choose and <kbd>Enter</kbd> adds. The list stays open, so you can add several sounds in a row; <kbd>Esc</kbd> closes it. Such a sound is written in grey until it has a hit;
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
**Add track…** in the [Edit panel's Song tab](/getting-started/inspector/#the-song-tab), and
choose *Drums* ([Add a track](/how-to/add-a-track/)).

- The **mouse wheel** scrolls as in the score: over the bars sideways through the song, over the
  lane names up and down through the lanes. <kbd>Shift</kbd> inverts it, <kbd>Ctrl</kbd> zooms at
  the pointer. Click the percentage to reset the zoom.
- The menu beside the track's name chooses what plays the drums: the SoundFont, the Taktloft Rock
  Kit or a drum plugin (it gets General MIDI drum notes).
  [Mix single drums](/how-to/buses-and-sends/#mix-single-drums) in the mixer.
- <kbd>Esc</kbd> goes back to the score.
- **Resolution** follows zoom in Auto mode. Pick a straight grid from 1/1 to 1/64 or
  triplets from 1/2t to 1/64t. Turning **Snap** off uses the finest writable subdivision.
  Changing the step keeps the notes. Each hit appears as a diamond at its original time.
  When you zoom out, nearby diamonds can overlap within a tile.
  Clearing such a tile removes every note under it; setting it again writes one hit on the
  current grid. Only notes in other tuplets (quintuplets, septuplets …) are not shown; the panel
  counts them as off the grid.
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
before and the hit after the one you change is rewritten. The same holds inside a triplet beat (below). Every hit has its own velocity, shown in the
[Edit panel's Note tab](/getting-started/inspector/#the-note-tab) as the note's dynamic.

### Triplet beats

A beat (a quarter) can be split into **3 cells** (eighth triplets) or **6 cells** (sixteenth
triplets). It keeps the width of a straight beat, so the beats stay in line across the lanes and
with the ruler. The ruler shows a **3** or **6** bracket over a triplet beat and its tiles are
tinted.

- Select one or more beats (click a beat number in the ruler, or select tiles) and press
  <kbd>T</kbd>: the beats become eighth triplets, or straight again if they already are
  triplets. **Triplet** in the toolbar, or a right-click in the grid, opens a menu with
  **Eighth triplets (3)**, **16th triplets (6)** and **Straight (4)**; the button is pressed
  while the selected beats are triplets. Each switch is one undo step.
- Nothing extra is saved in the song: a beat is a triplet beat when the drum track's notes in
  it are a triplet. A switched beat without a hit is kept only for this session and its bracket
  is **dashed**; the first hit writes the triplet.
- A hit in a triplet beat writes a complete triplet group in its voice that fills the beat, and
  within the group a hit lasts until the next hit (a triplet quarter and a triplet eighth, for
  instance).
- **Switching back to straight**: hits on the beat's start stay, the others move to the nearest
  straight tile and a message says how many moved. If two hits would land on the same tile, the
  switch is refused with a message; pick a finer step and try again. Undo brings the triplet
  back.
- Triplets already in a song, imported from Guitar Pro or entered in the score, show as triplet
  beats by themselves. Triplet beats exist in bars counted in quarters (4/4, 3/4 …); bars counted
  in eighths (6/8, 12/8 …) stay straight.

**The whole grid in triplets.** The steps **1/12** and **1/24** show every beat as eighth or
sixteenth triplets, so you can enter a shuffle or a triplet feel throughout. A beat that holds
straight notes keeps its straight tiles. Switch it with <kbd>T</kbd> if you want it in triplets.

### Select, copy and paste

- **Drag** across the tiles to select them: a rectangle of lanes and steps, also across bar
  lines (past the grid's edge the view scrolls along). In Paint, hold <kbd>V</kbd> to select. In
  Select mode, **Shift+click** selects everything from the focused tile to the clicked one; a
  further Shift+click changes where the selection ends. <kbd>Shift</kbd> with the arrow keys selects from the focused tile,
  <kbd>Ctrl</kbd>+<kbd>A</kbd> selects the whole grid. <kbd>Esc</kbd> drops the selection (a
  second <kbd>Esc</kbd> goes back to the score); so does a click.
- <kbd>Enter</kbd> fills the selection: a hit at the chosen level on every empty tile, the hits
  there stay. <kbd>Shift</kbd>+<kbd>Enter</kbd> and <kbd>Alt</kbd>+<kbd>Enter</kbd> make its hits
  accents or ghost notes, or normal again if they all are; a selection without hits is filled with
  them.
- The bar at the selection sets its velocity, [fills and shapes](#fill-and-shape) it and
  [repeats](#move-copy-and-repeat) it.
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

### Fill and shape

While something is selected, a bar stands below the selection (or above it, where there is more
room). In a small panel it is a row under the grid, or takes the toolbar's place, with **Fill** and
**Shape** as menus.

- **ppp** to **fff** set the velocity of all selected hits.
- **Fill** sets hits at the chosen level on every tile, or on every 2nd, 3rd or 4th, counted from
  the selection's left edge. The hits there stay.
- **Shape** changes the velocity of the selected hits:

| Shape | Does |
| --- | --- |
| Ramp up, ramp down | from the softest selected hit to the loudest, or back; over five levels if they are about equally loud |
| Accent the beats | makes the hits on the beats accents (at least f); in 6/8 and the like the beats are dotted |
| Slight variation | makes hits a level louder or softer at random, for a less mechanical groove; press again for another one |

With the keyboard, <kbd>F</kbd> opens the fills and <kbd>D</kbd> the shapes, and a digit picks one:
<kbd>F</kbd> <kbd>2</kbd> fills every 2nd tile, <kbd>D</kbd> <kbd>1</kbd> is a ramp up. Each is one
undo step.

### Draw the velocity

**Velocity lane** in the toolbar shows a bar for each hit under the grid, the higher the louder.
Drag across the bars to draw a crescendo or an accent pattern; a click sets one hit. The level under
the pointer stands beside the lane.

The lane shows the drum of the focused tile or drum name. With a [selection](#select-copy-and-paste) it shows all
selected lanes, and drawing changes only the selected hits; the others are dimmed. A drag is one
undo step, and <kbd>Esc</kbd> takes it back while you draw.

### Move, copy and repeat

| To | Mouse (Select and Single) | Keyboard |
| --- | --- | --- |
| Move the selection | drag it to another lane or beat | <kbd>Alt</kbd>+arrows |
| Copy it there | <kbd>Ctrl</kbd>+drag | <kbd>Ctrl</kbd>+<kbd>C</kbd>, <kbd>Ctrl</kbd>+<kbd>V</kbd> |
| Repeat it right after itself | drag its right edge as far as you like | <kbd>Ctrl</kbd>+<kbd>D</kbd>, or **Repeat** in the selection's bar |

- Without a selection <kbd>Alt</kbd>+arrows move the focused hit. On a lane's name
  <kbd>Alt</kbd>+<kbd>↑</kbd> and <kbd>↓</kbd> move the lane.
- You see where the hits land before you let go of the mouse or <kbd>Alt</kbd>; <kbd>Esc</kbd>
  takes the move back. Each move is one undo step.
- The hits move by whole tiles of the chosen resolution and keep their exact place within the
  tile, their velocity and everything else their notes have. A hit they land on is replaced, all
  others stay.
- A triplet moved onto a free beat stays a triplet. Onto a beat that has other hits, each hit goes
  to the nearest place that beat has (straight or triplet). If two would come together there, they
  don't move, and a message says so; <kbd>Alt</kbd>+arrows go on to the next place with room.
