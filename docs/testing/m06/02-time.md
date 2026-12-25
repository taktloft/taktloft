<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying M06, group 2: time

What to do and what you should see. If something is different, write the step and what you saw
into a comment on the pull request. Example files, in `docs/testing/m06/files/`: **`time.tlft`**,
and the same song as `time.gp` and `time.musicxml`. Unless a step names another file, it is about
`time.tlft`; undo what you try with <kbd>Ctrl</kbd>+<kbd>Z</kbd>.
The tuplets have files of their own: `tuplets.tlft`, `tuplets.gp` and `tuplets.musicxml`.

What is where in the song (guitar and bass, 4/4, bar numbers as in the score):

| Bar | To look at |
| --- | --- |
| before 1 | a pickup of one quarter note |
| 2 | a single simile sign in both tracks |
| 5 and 6 | a double simile sign in the guitar; the bass plays notes |
| 7, 8, 9 | a short, a medium and a long fermata on the fourth beat |

## Pickup bar (#399)

- [ ] The first bar holds one note and has no number; the bar after it is bar 1. Click the first
      note: the status bar says bar 0.
- [ ] Turn on the metronome and the count-in and play from the start: the count is
      "1 2 3 4 1 2 3", the pickup's note is beat 4, and the first bar starts without a gap.
- [ ] Click the pickup's note, then **Edit → Bar**, untick **Pickup bar**: rests fill the bar up in
      front of the note, the bar is bar 1, and all other numbers go up by one. Undo.
- [ ] Click any other bar: the **Bar** tab has no **Pickup bar**.
- [ ] No bar line of the song is red. Delete a note in bar 4 with
      <kbd>Shift</kbd>+<kbd>Delete</kbd>: the bar line after bar 4 is red. Undo.

## Fermatas (#175)

- [ ] The signs in bars 7, 8 and 9 stand over both tracks and are three different ones.
- [ ] Play from bar 7. Both tracks hold together at each sign, each time longer, and go on together.
- [ ] Click the first note of bar 1 and press <kbd>Shift</kbd>+<kbd>H</kbd>: a fermata over both
      tracks, and the song's length in the transport grows. The same key takes it away.
- [ ] With the cursor on a note, click the fermata under **Marks** in **Edit → Note**, then
      choose the short and the long one behind **▾**. ▾ is in the accent colour while one
      of them is set.

## Simile signs (#179)

- [ ] Play from bar 1. Bar 2 sounds like bar 1. In bars 5 and 6 the guitar plays bars 3 and 4 again.
- [ ] Change a note in bar 1: bar 2 plays the change too. Undo.
- [ ] Click a note in bar 8 and click the simile sign (%) under **Repeats** in
      **Edit → Bar**: the notes give way to the sign, in this track only. The tile beside it puts the
      double sign on the line between bars 8 and 9. A click on the pressed tile takes the sign
      away. Undo until the notes are back.
- [ ] Click in bar 2, type a fret: the sign goes and the note is there. Undo.
- [ ] In the first bar, click a simile sign: a message says that there is nothing to repeat.
- [ ] In the track overview, bars 2, 5 and 6 are filled like the bars they repeat.

## Tuplets (#181)

Open `tuplets.tlft` (one guitar, every bar is full).

- [ ] Bar 1 shows 3, 6, 5 and 7. Bar 2 shows 7:5 and 5:3, with both numbers.
- [ ] Bar 3: a small bracket with 3 inside a longer one with 5. Bar 4: a 5 inside a 3. Bar 5: a 3 at
      both ends of a longer 3, then five times 3 under one 5. Notation and tab show the same.
- [ ] No bar line is red. Play with the metronome: the clicks stay even, and every bar's first note
      is on the click.
- [ ] Click the second note of bar 3: the status bar says "3:2 in 5:4", and in **Edit → Note** the
      tiles **3** and **7:4** are pressed. Click **3**: the inner tuplet goes, the outer one stays,
      and the bar line after bar 3 turns red. Undo.
- [ ] Select the four quarters of bar 6, click **7:4**, type 5 : 4 and press <kbd>Enter</kbd>: a
      bracket with 5. Select the first three of them, choose **▾ → Tuplet in a
      tuplet…**, type 3 : 2, click **Set**: a 3 inside the 5. **No tuplet** in the box
      of **7:4** takes both away. Undo.
- [ ] Make the window narrow and set the interface size to 200 %: the box of **7:4** can be
      reached and used.
- [ ] Open `tuplets.gp`, then `tuplets.musicxml`: every bar looks the same.

## Files and print

- [ ] Open `time.gp`, then `time.musicxml`: the pickup, the signs and the fermatas are the same.
- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd>: the preview shows them too.
- [ ] Export the song as MIDI and as audio: the repeated bars and the holds are in it.

## Only you can check

- [ ] Open `time.gp` in Guitar Pro 8. It opens without an error; the pickup, the simile signs and the
      three fermatas are there. Write down how long Guitar Pro holds on each fermata: its file has a
      length whose meaning isn't documented (`knowledge/gpif-time-marks.md`).
- [ ] Open `time.musicxml` in MuseScore 4 or Dorico: the same marks.
- [ ] Open `tuplets.gp` in Guitar Pro 8: no bar is marked as wrong, and in bars 3 to 5 the same tuplet
      is the outer one as in Taktloft. Which one Guitar Pro takes as the outer one is known from
      other projects only.
- [ ] Open `tuplets.musicxml` in MuseScore 4 or Dorico: the same brackets and numbers.
- [ ] Open your own Guitar Pro songs with these marks. They look and sound as in Guitar Pro.
- [ ] Do the three holds (1.5, 2 and 3 times as long as written) feel right?

## What the milestone's test song needs

A pickup shorter than the bar in one track and empty in another; a single and a double simile sign,
one of them in a drum track; each of the three fermatas, one on a note that another track holds
through; a repeat back to the bar after the pickup; a triplet inside a quintuplet, a 7:5 or another
ratio without a tile, and a rest inside a nested tuplet.
