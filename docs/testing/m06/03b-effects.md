<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying M06, group 3b: slash notation and guitar techniques

What to do and what you should see. If something is different, write the step and what you saw
into a comment on the pull request. Example files, in `docs/testing/m06/files/`:
**`guitar-marks.tlft`**, and the same song as `guitar-marks.gp` and `guitar-marks.musicxml`. Undo what
you try with <kbd>Ctrl</kbd>+<kbd>Z</kbd>.

What is where in the song (4/4). The first guitar has slashes above its notes and tab, the second one
slashes alone; the drums show slashes in every second bar.

| Bar | First guitar |
| --- | --- |
| 1 | strummed, with a rest and a tie |
| 2 | slashes instead of the notes, in the staff and in the tab |
| 3 | vibrato, wide vibrato, whammy bar vibrato, wide whammy bar vibrato |
| 4 | golpe with a finger on a chord and on a rest, then with the thumb on both |
| 5 | rasgueado *ami*, then *eamii* over two chords |
| 6 | pick scrape down, then up on two strings |
| 7 | a legato slur over the whole bar into bar 8 |
| 8 | the end of the slur, a dip of a quarter tone |

## Slash notation (#176)

- [ ] The line of slashes has the same rhythm as the notes below it: stems up, beams, rests, ties; a
      half note is an open slash.
- [ ] Play bars 1 and 2: the slashed bar sounds as its notes do, not silent.
- [ ] Click in bar 1 and untick **Standard notation** and **Tab** in **Edit → Track → Notation**: only
      the slashes stay, and **Slashes** can't be unticked.
- [ ] Do the same with the drums: they have **Standard notation** and **Slashes**.
- [ ] Select a few beats and click the slash in **Edit → Note**: slashes
      stand in the staff and the tab. A second click brings the notes back.
- [ ] Open the instrument panel and click through bar 2: it still shows where to put the fingers.

## Guitar techniques (#185)

- [ ] Each mark in bars 3 to 8 is there, and none touches a note or another mark.
- [ ] Play bars 3 to 8 with **Taktloft Guitar**, then with the **SoundFont** (**Edit → Track → Sound**).
      The wide vibratos swing further; the golpes knock (a conga on the SoundFont), also on the rests;
      the rasgueados are quick strums one after the other; the scrape goes down, then up; under the
      slur only the first note is struck.
- [ ] **Edit → Note → Technique → ▾**: choose each technique below the line on a note
      of bar 1. The mark appears; a second click takes it away.
- [ ] The last three signs of **Technique**: fade in, fade out, volume swell (#828). Give each to a long
      note: a filled wedge appears, unlike the open crescendo. Play it: the note comes up from silence,
      goes down to it, or both. A second click takes it away.
- [ ] Choose **Strum → ▾ → Rasgueado** on a chord and choose other **Rasgueado
      fingers** under **Details → Strum**: the text in the score and the rhythm of the strokes change.
- [ ] The slur over the bar line between bars 7 and 8 is one arch, on the staff and in the tab.
- [ ] Select four beats and click **Legato**: one slur from the first to the last. Do the same with three
      whole bars: one long arch. In the page view, narrow the window until a line ends inside it: it
      goes on at the start of the next line.

## Files and print

- [ ] Open `guitar-marks.gp`, then `guitar-marks.musicxml`: the score looks the same.
- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd>: the preview shows all of it too.

## Only you can check

- [ ] Does the golpe of **Taktloft Guitar** sound like a guitar? Its values were chosen by calculation.
- [ ] The pick scrape (bar 6) is the version chosen by ear (#825): scraping noise and uneven clicks, and
      you hear the pitch fall (down, towards the neck), then rise (up, towards the bridge). Try it on other strings and through a distorted amp too.
- [ ] Open `guitar-marks.gp` in Guitar Pro 8: it opens, and slashes and marks are the same. Look at
      where the golpe with the thumb stands and what it looks like.
- [ ] A Guitar Pro 3, 4 or 5 song with a vibrato on the whole beat: Taktloft takes it as slight vibrato
      with the whammy bar. Save it as `.gp` in Guitar Pro 8 and compare.
- [ ] A Guitar Pro 4 or 5 song with a rasgueado: the file doesn't say which fingers, and Taktloft takes
      *ii*. What does Guitar Pro 8 show?
- [ ] The *ppp* rasgueado in Guitar Pro 8: which way does each stroke go?
- [ ] Open `guitar-marks.musicxml` in MuseScore 4 or Dorico: slashes, slur and vibratos are there.
