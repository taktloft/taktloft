<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying M06, group 3a: clefs and octave signs

What to do and what you should see. If something is different, write the step and what you saw
into a comment on the pull request. Example files, in `docs/testing/m06/files/`: **`clefs.tlft`**,
and the same song as `clefs.gp` and `clefs.musicxml`. Undo what you try with
<kbd>Ctrl</kbd>+<kbd>Z</kbd>.

What is where in the song (4/4):

| Bar | Guitar | Cello |
| --- | --- | --- |
| 1 | treble clef with an 8 below | bass clef |
| 2 | 8va over the whole bar, into bar 3; a text and a fermata above it | |
| 3 | 8va on the first and the last beat | tenor clef |
| 4 | 8va on the first beat, 15ma on the last two | treble clef |
| 5 | low notes, a repeat end | treble clef with an 8 above |
| 6 | plain treble clef | alto clef |
| 7 | 8vb below, with a crescendo | alto clef with an 8 below |
| 8 | 15mb below | bass clef with an 8 below |
| 9 | treble clef with an 8 below | bass clef |

## Clefs (#177)

- [ ] Each new clef is a little smaller than the one at the start of the line, and stands in front of
      the bar line, without touching a note or the line.
- [ ] Page view, narrow the window until a line starts with a bar that has a new clef: the small clef
      is at the end of the line before, the full one at the start of the line.
- [ ] Click in the guitar's bar 2, **Edit → Bar**, set **A change reaches** to *this bar only* and
      **Clef** to *Bass*: only bar 2 changes, and bar 3 starts with the treble clef again. The frets in
      the tab are the same.
- [ ] Set **A change reaches** to *up to the next change* and the **Clef** of bar 1 to *Treble*: bars 1
      to 5 change, and the clef in front of bar 6 is gone.
- [ ] Select bars 2 to 4 in both tracks and choose *Tenor*: these bars change in both.
- [ ] Click a drum track in another song: the **Bar** tab has no **Clef**.

## Octave signs (#178)

- [ ] The brackets go on over the bar line between bars 2 and 3 and end with a hook at the last note.
- [ ] Page view, narrow the window until bar 4 starts a line: the line starts with 8va again.
- [ ] Play the song: every note sounds as its fret in the tab says, with and without a sign.
- [ ] Select the notes of bar 1 and click the four tiles after the fermatas in **Edit → Note**, one after
      the other: the notes move, the tab doesn't. The pressed tile is the sign that is set; a second
      click takes it away.
- [ ] Click a line of the staff under the 8va in bar 2: the new note stands where you clicked.

## Files and print

- [ ] Open `clefs.gp`, then `clefs.musicxml`: both tracks look the same.
- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd>: the preview shows them too.

## Only you can check

- [ ] Open `clefs.gp` in Guitar Pro 8. The clefs and signs are the same as in Taktloft. Look at bar 6 of
      the guitar: Taktloft reads a clef's octave sign as counted from the guitar's usual writing, so
      8va makes it a plain treble clef and the notes stand an octave lower than in bar 1. This is how
      other projects read the file; Guitar Pro itself has not been asked.
- [ ] Open `clefs.musicxml` in MuseScore 4 or Dorico: the same clefs, signs and sounding notes.
- [ ] Open your own Guitar Pro songs with octave signs or clef changes.

## What the milestone's test song needs

A clef change in the middle of the song and one at the start of a line; an octave sign over a bar line
and one over a line's end; one below the staff together with dynamics.
