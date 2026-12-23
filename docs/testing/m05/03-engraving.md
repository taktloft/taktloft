<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Test: engraving (#167, #168)

Open `files/engraving.tlft`: bars 1–5 are crowded on purpose, bars 6–12 are calm. Press
<kbd>V</kbd> until you see the page view.

## Marks keep clear of each other and the notes (#167)

- [ ] Bar 1: from the notes upwards you see the chord "C" with its diagram, the coda sign, the
      tempo "Moderate ♩ = 120" and the section "A Crowded". None of them touches another or a
      note.
- [ ] Bar 2: under the very low notes come *p*, the hairpin and *ff*, then two lines of words.
      Nothing touches a note, and each line of words is straight.
- [ ] Bar 3: the tie of the upper voice goes over the lower voice's higher note.
- [ ] Bar 4: the bracket of the triplet ("3") is above the high note, the ending "1." above that.
- [ ] Bar 5, over the tab: vibrato, "P.M.", "let ring", "T" and the bend are all readable.
- [ ] The line with the calm bars is much lower than the first line.
- [ ] The track name at the left stands beside its staves in every line; scroll down to check.

## Typing doesn't make the score jump (#167)

- [ ] Page view: click the first number in the tab of the last line, press <kbd>↑</kbd> until the
      cursor is on the top line and type `24`. The line gets higher so that the note fits, and
      nothing overlaps. <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes it back.
- [ ] The same in the middle of a long song, scrolled down: the tab you type in stays where it is
      on the screen while the line gets higher.
- [ ] Press <kbd>V</kbd> for the horizontal view. Type frets between 0 and 12 in several bars:
      the staves don't move up or down.
- [ ] Scroll to the right end and back: the staves and the track name stay at their height.
- [ ] In a song with several tracks, click notes and drag a selection over two lines of the page
      view: cursor, selection and playhead are exactly on the staves of the right track.

## Even lines (#168)

- [ ] Page view of a longer song: no line has clearly wider spaced notes than its neighbours, and
      the last line isn't a single bar, unless the song leaves no choice.
- [ ] Make the window narrower and wider, and zoom with <kbd>Ctrl</kbd>+wheel: the lines are
      broken again, always filling the width.
- [ ] In the middle of that song, fill a bar with many short notes: its line changes, sometimes a
      few lines around it, and typing stays fast.
