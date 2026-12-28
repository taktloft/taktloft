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
| 1 | plain treble clef | bass clef |
| 2 | 8va over the whole bar, into bar 3; a text and a fermata above it | |
| 3 | 8va on the first and the last beat | tenor clef |
| 4 | 8va on the first beat, 15ma on the last two | treble clef |
| 5 | low notes, a repeat end | treble clef with an 8 above |
| 6 | treble clef with an 8 above | alto clef |
| 7 | 8vb below, with a crescendo | alto clef with an 8 below |
| 8 | 15mb below | bass clef with an 8 below |
| 9 | plain treble clef | bass clef |

## Clefs (#177)

- [ ] Each new clef is a little smaller than the one at the start of the line, and stands in front of
      the bar line, without touching a note or the line.
- [ ] Page view, narrow the window until a line starts with a bar that has a new clef: the small clef
      is at the end of the line before, the full one at the start of the line.
- [ ] Click in the guitar's bar 2, **Edit → Bar**, click the clef, set **A change reaches** to *this
      bar only* and choose *Bass*: only bar 2 changes, and bar 3 starts with the treble clef
      again. The frets in the tab are the same.
- [ ] Set **A change reaches** to *up to the next change* and the clef of bar 1 to *Treble, 8 above*: bars 1
      to 5 change, and the clef in front of bar 6 is gone.
- [ ] **View → Page and style → Notation → Clefs** (#823): *Clef changes* → *After the bar line*: the small
      clefs stand behind their bar lines. A line that starts with a new clef has only the full one, and
      the line before doesn't announce it. Back to *Before the bar line*.
- [ ] There, switch on *8 at the clef of guitars and basses*: the guitar's clefs have an 8 below, the one in
      bar 6 is plain. The cello and all notes stay. Switch it off again.
- [ ] Select bars 2 to 4 in both tracks and choose *Tenor*: these bars change in both.
- [ ] Click a drum track in another song: the **Bar** tab shows no clef.

## Octave signs (#178)

- [ ] The brackets go on over the bar line between bars 2 and 3 and end with a hook at the last note.
- [ ] Page view, narrow the window until bar 4 starts a line: the line starts with 8va again.
- [ ] Play the song: every note sounds as its fret in the tab says, with and without a sign.
- [ ] Select the notes of bar 1 and click **8va** under **Marks** in **Edit → Note**, then the other
      three behind **▾**: the notes move, the tab doesn't. A second click takes the sign away.
- [ ] Click a line of the staff under the 8va in bar 2: the new note stands where you clicked.

## Files and print

- [ ] Open `clefs.gp`, then `clefs.musicxml`: both tracks look the same.
- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd>: the preview shows them too.

## Only you can check

- [ ] Open `clefs.gp` in Guitar Pro 8. The clefs and signs are the same as in Taktloft, also
      the guitar's in bars 1 and 6.
- [ ] Open `clefs.musicxml` in MuseScore 4 or Dorico: the same clefs, signs and sounding notes.
- [ ] Open your own Guitar Pro songs with octave signs or clef changes.
