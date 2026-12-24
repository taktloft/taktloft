<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying M06, group 2: time

What to do and what you should see. If something is different, write the step and what you saw
into a comment on the pull request. Example files, in `docs/testing/m06/files/`: **`time.tlft`**,
and the same song as `time.gp` and `time.musicxml`. Unless a step names another file, it is about
`time.tlft`; undo what you try with <kbd>Ctrl</kbd>+<kbd>Z</kbd>.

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
- [ ] With the cursor on a note, use the three fermata tiles after the dynamics in **Edit → Note**.
      The pressed one is the one that is set.

## Simile signs (#179)

- [ ] Play from bar 1. Bar 2 sounds like bar 1. In bars 5 and 6 the guitar plays bars 3 and 4 again.
- [ ] Change a note in bar 1: bar 2 plays the change too. Undo.
- [ ] Click a note in bar 8 and press the first button of **Repeat the bars before** in
      **Edit → Bar**: the notes give way to the sign, in this track only. The second button puts the
      double sign on the line between bars 8 and 9. A click on the pressed button takes the sign
      away. Undo until the notes are back.
- [ ] Click in bar 2, type a fret: the sign goes and the note is there. Undo.
- [ ] In the first bar, press a sign's button: a message says that there is nothing to repeat.
- [ ] In the track overview, bars 2, 5 and 6 are filled like the bars they repeat.

## Files and print

- [ ] Open `time.gp`, then `time.musicxml`: the pickup, the signs and the fermatas are the same.
- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd>: the preview shows them too.
- [ ] Export the song as MIDI and as audio: the repeated bars and the holds are in it.

## Only you can check

- [ ] Open `time.gp` in Guitar Pro 8. It opens without an error; the pickup, the simile signs and the
      three fermatas are there. Write down how long Guitar Pro holds on each fermata: its file has a
      length whose meaning isn't documented (`knowledge/gpif-time-marks.md`).
- [ ] Open `time.musicxml` in MuseScore 4 or Dorico: the same marks.
- [ ] Open your own Guitar Pro songs with these marks. They look and sound as in Guitar Pro.
- [ ] Do the three holds (1.5, 2 and 3 times as long as written) feel right?

## What the milestone's test song needs

A pickup shorter than the bar in one track and empty in another; a single and a double simile sign,
one of them in a drum track; each of the three fermatas, one on a note that another track holds
through; a repeat back to the bar after the pickup.
