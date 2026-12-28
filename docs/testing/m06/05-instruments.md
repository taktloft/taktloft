<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying M06, group 5: the instrument views (#192)

What to do and what you should see. If something is different, write the step and what you saw into a
comment on the pull request. Open `docs/testing/m06/files/instruments.musicxml` (made for this list):
tracks 1 to 6 are a guitar, a guitar with 8 strings, a guitar with a capo, a bass with 5 strings, a
piano and drums.

## Fretboard

- [ ] Click the first note of track 1, press <kbd>F3</kbd>. The fretboard opens under the score: a filled
      **G** on the highest string, fret 3, and a lighter **G** on the lowest string (voice 2).
- [ ] Drag the panel's upper edge slowly up and down, with a guitar, the keyboard and the drums: nothing
      flickers, and scrollbars are there only when the panel is very small (#824).
- [ ] Move the mouse over the neck: a dashed circle with the note's name follows it.
- [ ] Click the B string at fret 5: an **E**, in the tab too. Click it again: it is gone.
      <kbd>Ctrl</kbd>+<kbd>Z</kbd> twice: the bar is as before.
- [ ] Press <kbd>→</kbd> and click two strings: a chord at the next beat. No click in the score is needed
      between.
- [ ] Bar 3 has a simile sign: the neck shows bar 2's notes lighter. Click a fret: a note takes the
      sign's place. <kbd>Ctrl</kbd>+<kbd>Z</kbd>.
- [ ] Switch **Left-handed** on: the nut is on the right. Close Taktloft and start it again: still so.
      Switch it off. *Preferences → Instruments* has the same switch.
- [ ] **Frets**: the circles show fret numbers. **Notes** again.
- [ ] Track 2: eight strings, all easy to hit. Track 4: five.
- [ ] Track 3 (capo at fret 3): a black bar at the capo, what is behind it is pale and can't be clicked,
      the fret numbers count from the capo as in the tab.

## Keyboard

- [ ] On track 1 choose **Keyboard**: the same notes as keys. Click a free key: the note appears in the
      tab on a free string. Choose **Fretboard** again.
- [ ] Track 5: a keyboard only. The right hand's keys are filled, the left hand's lighter. The names
      are those of F major (B♭, not A♯). Click a key: the note is in the right hand's staff.

## Drum kit

- [ ] Click the first beat of track 6: crash filled, kick lighter (voice 2).
- [ ] Click the snare, then **side stick** above the kit: the hit changes in the score.
- [ ] **More… → Cowbell low**: a cowbell in the score, and a button for it above the kit. Click that
      button: it is gone.

## While it plays

- [ ] Play from bar 1 on tracks 1, 5 and 6 in turn: the panel shows what you hear, in time. The score
      scrolls as smoothly as with the panel closed. A click on the instrument enters nothing.

## Windows and sizes

- [ ] Drag the panel's upper edge down until it is very low: the options go behind **⋯** at the right.
- [ ] Interface size 80 % and 200 %, light and dark: nothing is cut off or overlaps.
- [ ] Drag the panel's tab out into a window of its own: clicks enter notes there too, and the focus
      stays in that window.
