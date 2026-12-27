<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying M06: grace notes (#797)

What to do and what you should see. If something is different, write the step and what you saw into a
comment on the pull request. Example files, in `docs/testing/m06/files/`: **`grace-notes.tlft`**, and
the same song as `grace-notes.gp` and `grace-notes.musicxml`. Undo what you try with
<kbd>Ctrl</kbd>+<kbd>Z</kbd>.

What is where in the song (4/4):

| Bar | Guitar |
| --- | --- |
| 1 | hammer-on, pull-off, a ghost note on another string |
| 2 | a thirty-second, an eighth, a dotted sixteenth and a quarter note as grace notes |
| 3 | two on the beat (no slash), two in a row, a slide |
| 4 | a hammer-on to a grace note, a chord, a slide from before the bar line into bar 5 |
| 5 | an empty one, staccato and accent, a dead note |
| 6 | palm mute, a bend, a harmonic |

The drums have grace notes in bar 1.

## Make one

- [ ] In an empty song, type 5 on the second string, three times. With the cursor on the second note
      press <kbd>Insert</kbd>, then <kbd>Shift</kbd>+<kbd>G</kbd>, then <kbd>7</kbd>: a small 7 stands
      before the second note, the bar has as much room as before, and the status bar says
      "grace note before 2 of 3".
- [ ] Press <kbd>-</kbd> and <kbd>+</kbd>: its flags change, and you hear it longer and shorter.
- [ ] Press <kbd>H</kbd>: a slur with "P" to the 5. Type <kbd>3</kbd>: it says "H".
- [ ] Press <kbd>G</kbd>: brackets around it. Move to another string and type a fret: a grace note there.
- [ ] Press <kbd>Shift</kbd>+<kbd>G</kbd>: a normal note. Again: a grace note.
- [ ] The same with the mouse: **+ Beat** and the tile right of **(g)** in **Edit → Note**.
- [ ] Click another note, then the small number: the cursor is on the grace note.
- [ ] On a bar's last note press <kbd>Alt</kbd>+<kbd>Insert</kbd>, <kbd>Shift</kbd>+<kbd>G</kbd> and a
      fret: it stands before the bar line.

## When it plays

- [ ] With the cursor on a grace note, open **Grace note** under **Details** and choose **On the beat**: the
      slash is gone, and the grace note is heard on the beat, the note right after it.
- [ ] **Before the beat** again: the beat is on time, the note before it ends a little earlier.

## The example files

- [ ] Open `grace-notes.tlft` and compare it with the table. Nothing overlaps.
- [ ] Play it: the quarter note in bar 2 is heard for half of the note before it.
- [ ] Print it as a PDF: the grace notes look the same.
- [ ] Open `grace-notes.gp` in Guitar Pro 8 and `grace-notes.musicxml` in MuseScore 4: the same grace
      notes.
- [ ] Open a song of yours with grace notes: they sound as before, and you can change them the same way.
