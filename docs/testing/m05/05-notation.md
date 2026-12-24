<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Test: text, feel and free time, strums (#138, #139, #367)

Open `files/notation.tlft` (one guitar, 12 bars). Press <kbd>V</kbd> until you see the page view.

## Text on the score (#138)

- [ ] Bars 1–3 have texts above the staff. In bar 2, "clean", "let ring" and "sul ponticello" stand
      side by side without touching, and "let the feedback grow" ends before bar 3.
- [ ] Click the first note of bar 4 and press <kbd>Shift</kbd>+<kbd>X</kbd>: a field opens above
      it. Type `with d`: "with distortion", "used 1×" is offered. <kbd>↓</kbd>, <kbd>Enter</kbd>:
      the text is on the score.
- [ ] <kbd>Shift</kbd>+<kbd>X</kbd> again, change the text, <kbd>Tab</kbd>: the text is kept and
      the field is above the second note. Type `dry`, <kbd>Esc</kbd>: the second note has no text.
- [ ] Click the text "rubato" in bar 3: the field opens with it. Empty it, <kbd>Enter</kbd>: it is
      gone. <kbd>Ctrl</kbd>+<kbd>Z</kbd> brings it back.
- [ ] <kbd>Shift</kbd>+<kbd>X</kbd>, type something and click a note in another bar: the text is
      kept on its beat, and the cursor is where you clicked.
- [ ] Double-click bar 1, <kbd>Ctrl</kbd>+<kbd>C</kbd>, click bar 9, <kbd>Ctrl</kbd>+<kbd>V</kbd>:
      "with distortion" comes along.
- [ ] Edit panel, tab **Note**, at the first note of bar 1: the folded row **Text** shows "with
      distortion"; open it and change the text there. Tab **Bar**: **Text on beat 1** shows the
      same.
- [ ] <kbd>Ctrl</kbd>+<kbd>S</kbd>, close the song and open it again: the texts are still there.
- [ ] Open a Guitar Pro file of yours with texts: they stand above the same beats as in Guitar Pro.

## Feel and free time (#139)

- [ ] Bar 3 has "Free time" above it and no time signature; bar 4 shows 4/4 again.
- [ ] Bars 4–9 each have the mark of another feel ("♫ = …"), bar 10 has "Swing 62 %, Laid back
      80 %", bar 11 "♫ = ♫" (straight again).
- [ ] Click bar 1, tab **Bar**, tick **Free time (no meter)**: "Free time" appears and the 4/4 goes;
      bar 2 now has the 4/4.
- [ ] Tab **Bar** in bar 2, **Triplet feel** → *Triplet eighths*: the mark is under the list and on
      the score above bar 2, and bar 3 says that it is straight again. It plays as a shuffle.
- [ ] Tab **Bar**: the number of the time signature is readable in the normal width of the panel
      and in a narrower one.

## Strum length and position (#367)

- [ ] Click a chord in bar 11, tab **Note**: under **Details** are **Strum length** ("natural") and
      **Strum position** ("on the beat"). A note of bar 1 has no such sliders.
- [ ] Drag **Strum length** slowly to the right end: the value goes up to "1/4 · 500 ms". Let go
      and play the bar: the strings come one after another over a whole quarter note.
- [ ] **Natural length** makes it a normal strum again.
- [ ] Play bar 12: the first chord starts on the beat, the second one ends on it (switch the
      metronome on to hear it).
- [ ] Select bars 11 and 12, tab **Note**, drag **Strum position** to the middle: all four strums
      have it. One <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes the whole drag back.
- [ ] Copy bar 12 to bar 1 and play it: the strums sound the same.
- [ ] Guitar Pro 8: make a chord with a brush, set its position to one end, save, and open the file
      here. **Strum position** should be at the same end. (Guitar Pro doesn't document which end is
      which, so this is a guess to check.)
