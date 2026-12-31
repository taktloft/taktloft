---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Open a song and edit it
description: Open a song or the file of another program, choose the tracks to show and change a note.
sidebar:
  order: 2
---

## Open a song

Press <kbd>Ctrl</kbd>+<kbd>O</kbd> (or click the folder button at the left of the transport) and
choose a Taktloft song (`.tlft`) or a Guitar Pro, TuxGuitar, MIDI, MuseScore or MusicXML file ([all
formats](/reference/file-formats/)). You can also drop a file on the window, or pick one of your
recent songs with the **Recent** button next to the folder button.

The song opens in a tab of its own, next to the songs you have open
([Work on several songs](/how-to/several-songs/)). If a file can't be opened, a
[message](#messages) says why. Taktloft never changes another program's file: saving creates a
Taktloft song next to it ([Save and restore](/how-to/save-and-restore/)).

When a file of another program holds something Taktloft can't take over, such as a guitarist's
fingering, or something it had to guess, a message lists it right after opening. No message means that
Taktloft found nothing of the kind.

A MIDI file has only keys and times, so Taktloft chooses the note values, strings and frets. If the
file was played by hand and not entered on a grid, the message asks you to check the rhythms.

**MuseScore** files open if MuseScore 3 or 4 saved them; save older ones there again first. Notation
and tab of one instrument become one staff. Volume and pan come from the instrument's settings in
the file, not from MuseScore 4's mixer, and a guitar's notes without tab get strings and frets that
are easy to play.

**TuxGuitar** files bring their volume, pan, mute and solo along, but not chorus, reverb, phaser and
tremolo; the message names them if the song uses them.

## Change a note

1. **Click a note** in the tab. The cursor marks it.
2. **Type the fret.** For a two-digit fret, type both digits within about half a second:
   <kbd>1</kbd> <kbd>2</kbd> is fret 12.
3. **Move on** with the arrow keys: <kbd>←</kbd> <kbd>→</kbd> by a beat, <kbd>↑</kbd>
   <kbd>↓</kbd> by a string, with <kbd>Ctrl</kbd>+<kbd>←</kbd> <kbd>→</kbd> by a bar.
4. A number on an empty string adds a note; <kbd>Delete</kbd> removes the note under the cursor.

<kbd>Ctrl</kbd>+<kbd>Z</kbd> [undoes](/how-to/undo-and-redo/), <kbd>Ctrl</kbd>+<kbd>Y</kbd>
redoes, <kbd>Ctrl</kbd>+<kbd>S</kbd> saves. Everything about typing notes, note values, rests and effects is in
[Enter tab with the keyboard](/how-to/enter-tab/); every key is in the
[shortcut reference](/reference/keyboard-shortcuts/).

## Choose which tracks to show

The **Tracks** list is on the **Song** tab of the [Edit panel](/getting-started/inspector/#the-song-tab)
(<kbd>F6</kbd>):

- **Click** a track to show only that track.
- <kbd>Ctrl</kbd>+click adds a track or removes it; <kbd>Shift</kbd>+click adds every track from
  the last one you clicked.
- **Show all** brings every track back.

In the list, <kbd>↑</kbd> <kbd>↓</kbd> and <kbd>Enter</kbd> work with the same
<kbd>Ctrl</kbd> and <kbd>Shift</kbd> choices; <kbd>Esc</kbd> returns to the score. Hidden tracks
still play; to silence one, mute it in the [mixer](/getting-started/mixer/). Zoom with
<kbd>Ctrl</kbd>+<kbd>+</kbd> and <kbd>Ctrl</kbd>+<kbd>-</kbd>. What the score shows and its
two views: [The two views](/getting-started/views/).

## The start page

Taktloft shows its start page when it starts, when you close the last song, and when you click
the logo at the top left (your open songs stay in their tabs):

- **New song** (<kbd>Ctrl</kbd>+<kbd>N</kbd>): an empty song with one guitar track
  ([Start a new song](/how-to/several-songs/#start-a-new-song)).
- **Open file…** (<kbd>Ctrl</kbd>+<kbd>O</kbd>).
- **Demo song:** [a finished rock song](#the-demo-song) to listen to, look around in and change.
- **Restore last session:** the songs that were open when Taktloft last closed, each with its
  unsaved changes ([After a crash or a restart](/how-to/save-and-restore/#after-a-crash-or-a-restart)).
  It is there when there is something to restore.
- **Recent songs:** click one to open it. A song whose file is missing is crossed out; **×** (or
  <kbd>Delete</kbd>) takes a song off the list.

<kbd>Tab</kbd> and the arrow keys move between the buttons, <kbd>Enter</kbd> chooses.

Starting Taktloft with a file opens it straight away:

```sh
taktloft-desktop "My song.gp"
```

Next: [play the song](/getting-started/play/).

## The demo song

"Burn the Quiet" is a rock song of about three minutes, written for Taktloft, with everything on
the built-in sounds. Press <kbd>Space</kbd> to hear it, then look at how it is made:

| Where | What to look at |
|---|---|
| Bar 1, bass | A riff in tab with accents, dead notes, a pull-off and a small bend |
| Bar 9, vocals | [Lyrics](/how-to/lyrics/) under a melody; a guitar plays what a singer would sing |
| Bar 21, guitars | [Chord diagrams](/how-to/chord-diagrams/) and strums |
| Bar 53, guitar 2 | [Polymeter](/how-to/polymeter/): eight bars of 7/8 against the band's seven of 4/4 |
| Bar 61, lead guitar | A solo with [bends](/how-to/edit-bends/), tremolo picking, a pinch harmonic and the whammy bar |
| Bar 77 | [A repeat with two endings](/how-to/repeats-and-jumps/), each pass with its own words |
| The whole song | [Grooves](/how-to/swing-and-grooves/) per section, tempo changes, amps and a mix, and [automation](/how-to/automation/) of volume and pan |

Change what you like: the demo song is a new copy each time you open it, and saving asks for a
file name.

## Messages

Taktloft says what it did, or why it couldn't, in small pop-ups at the top right of the score:
"4 bars copied", "Saved Demo", "Select something first". The score never moves for them, and
the keyboard stays with the score.

- A short message goes away after 4 seconds, a longer one after 6 to 12 seconds, by its length.
  A thin line along its bottom edge shows the time left.
- **Point at a message** to hold its time. **Click into it** to stop the time for good: select
  its words and copy them with <kbd>Ctrl</kbd>+<kbd>C</kbd>, or press **Copy text**. <kbd>Esc</kbd>
  or the ✕ closes it and gives the keyboard back to the score.
- Errors ("Can't save …", "Can't open …") and the message about a missing plugin stay until
  you close them. While Taktloft is saving, the message says so and turns into "Saved …".
- The same message again counts up (×3) instead of piling up, and at most three are shown.
- Time runs only while Taktloft is in front.
- Beside a panel on the right or above the score, the stack sits at the score's corner. A panel
  in a window of its own says its messages in that window, and with a dialog open they appear
  above the dialog.
