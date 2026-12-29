<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying M06, group 4: practising

What to do and what you should see and hear. If something is different, write the step and what you
saw into a comment on the pull request. Use the demo song (start page, **Demo song**). The **speed
button** is the one with **100 %** in the toolbar.

## Speed (#199)

- [ ] Click the speed button. A menu opens; <kbd>Esc</kbd> closes it.
- [ ] Click bar 1, press <kbd>Space</kbd>, then <kbd>-</kbd> four times: 80 %, slower at each press, the
      pitch stays, no gap or crackle.
- [ ] Drag the slider in the menu to the far left and the far right while it plays: 10 % and 300 %; the
      music never stops.
- [ ] Stop. Press <kbd>+</kbd> on a note: the note gets shorter, the speed stays. <kbd>Ctrl</kbd>+<kbd>Z</kbd>.
- [ ] In the menu choose **BPM** and type `56` over the large number, <kbd>Enter</kbd>: the button shows
      50 %.
- [ ] Do the first two steps with a guitar on **Taktloft Guitar** with the amp, and with a track on an
      instrument plugin: the pitch stays there too.

## Speed trainer (#198)

- [ ] Select bars 2 to 4, press <kbd>L</kbd>. In the menu: from 60 to 100 %, 10 % faster every 1 times,
      **Speed trainer** on. Below the stairs: 5 times and about how long.
- [ ] <kbd>Space</kbd>. Every pass is faster, and the first beat of each pass comes exactly in time,
      without a gap or a cut-off note. The button shows 60, 70, 80, 90, 100 % and the step.
- [ ] At 100 % it goes on until you stop.
- [ ] Play again and press <kbd>+</kbd>: one step ahead. <kbd>Space</kbd> twice: it goes on at that step.
      <kbd>Ctrl</kbd>+<kbd>Space</kbd>, then <kbd>Space</kbd>: from 60 % again.
- [ ] Press <kbd>F7</kbd> (Focus) and play: the button with the step and the lights are there too.

## Count-in and metronome (#201)

- [ ] In the menu switch the trainer off and choose Count-in **2**. <kbd>Space</kbd>: 1 2 3 4, 1 2 3 4 in
      large numbers over the score, with clicks, then the music.
- [ ] **Count-in** beside **Metronome** is coloured. Click it: no count-in at the next play. Click it
      again: two bars, as before (#826).
- [ ] The speed button has a speedometer beside **100 %** (#826).
- [ ] Tick **Silent (only shown)**: the same without clicks.
- [ ] Watch the lights beside the speed button: one per beat, together with what you hear.
- [ ] Go to **C Odd part** (bar 17) and play: the count-in and the lights have that bar's beats.
- [ ] Click **Metronome** while it plays: the click comes and goes at once.
- [ ] Switch off **Beat lights** and **Countdown in large numbers**: both are gone at the next play.

## With a pickup bar, fermatas and simile signs

Open `docs/testing/m06/files/time.tlft`: a pickup of one quarter, a simile sign in bar 2, fermatas on
the fourth beat of bars 7, 8 and 9. Switch the metronome, the beat lights and the countdown on.

- [ ] Count-in **1**, play from the first note: 1 2 3 4, 1 2 3 in large numbers, then the pickup with the
      fourth light, and bar 1 follows in time. With **4**: the same after four bars.
- [ ] Bar 2 (the simile sign) has its four clicks and lights like bar 1.
- [ ] Play from bar 7: at each sign the fourth light stays on as long as the notes are held, and the next
      bar starts with the first light and a click.
- [ ] Select bars 7 and 8, press <kbd>L</kbd>, trainer from 60 to 100 %, 20 % faster every 1 times, play:
      the holds get shorter with each step like everything else, and each pass starts without a gap.
- [ ] Trainer off, play the loop and press <kbd>+</kbd> while a note is held: the hold goes on, a little
      faster.

## What it remembers

- [ ] Save the demo song as a file, set 70 %, close the tab and open the file again: 70 %. A new song
      has 100 %.
- [ ] Quit Taktloft and start it again: metronome, count-in and lights are as you left them.
- [ ] <kbd>Ctrl</kbd>+<kbd>,</kbd>, **Playback**: the same metronome and count-in settings.
