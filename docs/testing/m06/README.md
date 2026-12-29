<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying milestone M06: notation and tools

Start with [the most important steps](#most-important-first): they go through everything once,
mostly in one song. Then take [the pages by topic](#by-topic) for what you want to try closely, and
[what only you can check](#only-you-can-check). Every step says what to do and what you should see.
If something is different, write the step and what you saw into a comment on the pull request.

This milestone is built on M05. If you haven't tried M05 yet, you can do both with this program:
[its checklist](../m05/README.md) holds here too, but some places have changed:

- The **Edit** panel shows signs instead of words. The name of each is in its tooltip and behind
  **▾**.
- Text, strum length and position, and the signature of a bar stand elsewhere in the panel:
  <kbd>Ctrl</kbd>+<kbd>K</kbd> and the name goes there.
- `import-guitar-pro-3.gp3` opens without a message: vibrato of whole beats is taken over now.

## Before you start

1. **The program:** on the pull request's page, find the comment "Programs to try this change".
   Download the Windows folder (unpack it, start `taktloft-desktop.exe`) or the Linux AppImage
   (`chmod +x`, start it).
2. **The files:** on the pull request's page, click the branch name under the title, then
   **Code → Download ZIP**. The files are in `docs/testing/m06/files/`.
3. In Taktloft, press <kbd>Ctrl</kbd>+<kbd>O</kbd> and open **`m06-test-song.tlft`**. Undo what you
   try with <kbd>Ctrl</kbd>+<kbd>Z</kbd>; the numbers below are those of the untouched song.

What is where in the song (a pickup and 24 bars; tracks Guitar, Rhythm guitar, Cello, Bass, Drums):

| Bars | Section | To look at |
| --- | --- | --- |
| before 1 | | a pickup of one quarter note |
| 1–8 | A Time | simile signs (2, 5 and 6), a triplet with a rest inside a quintuplet (7), 7:5 and 5:3 and a short fermata (8) |
| 9–13 | B Clefs | octave signs (9–12), a clef for one bar (11), endings (12, 13), a fermata (13); the cello changes its clef from bar 11 to 17 |
| 14–22 | C Techniques | slashes (14), vibratos (15), golpe (16), rasgueado (17), pick scrapes (18), a slur (19 to 21), a dip (21), trill and tremolo picking (22) |
| 23–24 | D Coda | the vibratos again, a long fermata |

The rhythm guitar has a line of slashes only; the drums have slashes in bars 14 to 16.

## Most important first

- [ ] **1. Look:** choose **Pages, one below the other** in the dropdown right of **View**. Nine pages.
      Nothing overlaps, and no bar line or note is red. (Known: the line on page 3 has no bar line at
      its right end, #777.)
- [ ] **2. Listen:** play the whole song from the pickup. Bars 9–12 come twice, then 9–11 and 13; after
      bar 22 it goes back to bar 14, and after bar 17 to bar 23. All tracks hold together at the
      fermatas. The simile bars sound like the bars before them. Nothing hangs, crackles or jumps.
- [ ] **3. Edit panel:** click a note in bar 13 and go through the tiles in **Edit → Note**. You know what
      each is without reading its tooltip. Click **▾** beside **Technique** and choose *Wide vibrato*:
      the box closes, the score shows it.
- [ ] **4. Bar tab:** click bar 13 of the cello, **Edit → Bar**, click the clef and choose another one: the
      notes move, the sound stays.
- [ ] **5. Practice:** click the **100 %** button. Select bars 1 to 4, press <kbd>L</kbd>, switch the
      **Speed trainer** on and play: every pass is faster, at the same pitch, without a gap. While it
      plays, <kbd>-</kbd> and <kbd>+</kbd> change the speed; when it's stopped, they change the note.
- [ ] **6. Fretboard:** click the first note of the guitar, press <kbd>F3</kbd>. Click a fret: the note is
      in the score. Then click a beat of the drums: the panel is a drum kit.
- [ ] **7. Tuner:** press <kbd>F10</kbd> with the guitar track chosen, choose your input and play one string after the
      other: only the row of the one you play moves. With **One string** off, strum: a value for every string.
- [ ] **8. Settings:** <kbd>Ctrl</kbd>+<kbd>,</kbd>: topics at the left, a search at the top. Under
      **Audio**, choose another **Device** while the song plays: it goes on there.
- [ ] **9. Where you left it:** save the song as a file of your own, scroll to bar 15, close it and open it
      again: the same view and place.
- [ ] **10. Guitar Pro 8:** <kbd>Ctrl</kbd>+<kbd>P</kbd> → **Guitar Pro** → **Save Guitar Pro…**. The file
      opens there without an error and has the same signs.
- [ ] **11. Grace note:** click a note, press <kbd>Insert</kbd>, <kbd>Shift</kbd>+<kbd>G</kbd> and a fret:
      a small note stands in front and is heard just before. <kbd>+</kbd>, <kbd>-</kbd>, <kbd>H</kbd>
      and <kbd>G</kbd> work on it like on any note.
- [ ] **12. MuseScore 4 or Dorico:** the same with **MusicXML**.

## By topic

Each page has its own example files and goes through one topic step by step.

| Page | What it is about |
| --- | --- |
| [Settings](01-settings.md) | the new window (#745), audio output (#203), notation checks (#203), opening a song where you left it (#206) |
| [Time](02-time.md) | pickup bars (#399), fermatas (#175), simile signs (#179), tuplets (#181) |
| [Clefs and octave signs](03-clefs.md) | #177, #178 |
| [Slashes and guitar techniques](03b-effects.md) | #176, #185 |
| [Signs in the Edit panel](03c-symbols.md) | #205 |
| [Practising](04-practice.md) | speed trainer (#198), speed (#199), count-in and metronome (#201) |
| [Instrument views](05-instruments.md) | #192 |
| [Tuner](05b-tuner.md) | #202 |
| [Grace notes](06-grace-notes.md) | #797 |

## Only you can check

We had no way to try these: they need real devices, other programs or your ears. The steps are on the
pages above.

- [ ] **Sound devices, on Windows:** two outputs, unplugging one while it plays, buffer sizes, and
      **WASAPI, exclusive**. Nobody has run that yet. ([Settings](01-settings.md#audio-output-203))
- [ ] **A real guitar and a real bass** in the tuner, through an interface and a microphone.
      ([Tuner](05b-tuner.md))
- [ ] **How it sounds:** grace notes before the beat and on it, golpe, pick scrape and rasgueado were set by calculation; other speeds with
      **Taktloft Guitar** and with instrument plugins; how long the fermatas hold.
- [ ] **Guitar Pro 8:** the test song and the `.gp` files of the topics. A few things are guesses there:
      which of two nested tuplets is the outer one, and the golpe with the thumb.
- [ ] **MuseScore 4 or Dorico:** the test song and the `.musicxml` files.
- [ ] **Your own songs:** red notes and bar lines stand only where something is wrong; clefs, octave
      signs, similes and techniques look and sound as in Guitar Pro.
- [ ] **The Windows program itself:** the Edit panel, the instrument view and the tuner in windows of
      their own; the interface at 80 % and 200 % on your screen.
