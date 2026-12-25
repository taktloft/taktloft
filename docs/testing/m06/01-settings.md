<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying M06, group 1: settings

What to do and what you should see. If something is different, write the step and what you saw
into a comment on the pull request. Example file: `docs/testing/m06/files/notation-checks.tlft`.

## The settings by topic (#745)

- [ ] Press <kbd>Ctrl</kbd>+<kbd>,</kbd>. A large window opens: topics at the left, **Search
      settings** at the top.
- [ ] Type `theme` into the search. The theme shows, with **Appearance › Interface** above it.
      <kbd>Esc</kbd> brings the topics back.
- [ ] Drag a corner to make the window smaller, close it with the gear and open it again: it has
      the size you gave it.
- [ ] With the settings open, make Taktloft's window smaller: the settings stay inside it. Make it
      large again: they get their size back (#772).
- [ ] Drag its tab **Settings** to the right edge of the window. It docks there; made narrow, the
      topics are a list at the top.
- [ ] Press <kbd>Ctrl</kbd>+<kbd>K</kbd>, type `metronome volume`, <kbd>Enter</kbd>: the settings
      open at that slider.
- [ ] Close all songs. On the start page, the gear opens the same settings as a dialog.
- [ ] Only with the keyboard: <kbd>Tab</kbd> to the topics, <kbd>↓</kbd> to another one,
      <kbd>Enter</kbd>, <kbd>Tab</kbd> into its settings.

## Audio output (#203)

Use Windows with two outputs, such as speakers and headphones.

- [ ] **Settings → Audio → Device** lists your outputs; the first entry names the system's default.
- [ ] Choose the headphones and click **Play a test sound**: a few notes there.
- [ ] Open the demo song, play it, and change the device: the music goes on at the same place in the
      other output, without a crash or a long gap.
- [ ] While it plays on the headphones, unplug them. The music goes on in the default output, and a
      message says so. In the settings, the device is still chosen, as "not connected".
- [ ] Plug them in again, stop and play: the music is in the headphones again.
- [ ] **Buffer size** 128, then 2048, while the song plays: no crash. Small may crackle, large must not.
- [ ] **Driver → WASAPI, exclusive** and play: it sounds right (not too fast, too high or noisy). A
      video in the browser is silent meanwhile, or can't play. Back to **shared**: both play.
- [ ] Play something in another program that uses the device exclusively, then choose **exclusive** in
      Taktloft: a message says that Taktloft shares the device; nothing crashes.
- [ ] Quit Taktloft and start it again: device, driver and buffer size are as you chose them.

## Notation checks (#203)

- [ ] Open `notation-checks.tlft`. The bar lines after bar 3 (a beat short) and bar 4 (a beat too many)
      are red, and so are fret 26 and the violin's low E in bar 5. Bar 1 is a pickup and isn't marked.
- [ ] In bar 4, click the last note and press <kbd>Shift</kbd>+<kbd>Delete</kbd>: its line isn't red
      any more. <kbd>Ctrl</kbd>+<kbd>Z</kbd>.
- [ ] **Settings → Notation**: switch each of the two off and on. Its marks go and come at once.
- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd>: nothing is red in the preview.
- [ ] Open a few of your own songs. Red notes and bar lines are only where something is really wrong. If
      not, write which instrument and pitch.

## Every song opens where you left it (#206)

- [ ] Open the demo song and save it. Choose **Continuous scroll**, hide a track, scroll to the middle
      and click a note there. Close the song and open it again from the start page: the same view, zoom,
      tracks and place, with the cursor on that note.
- [ ] The same after quitting and starting Taktloft.
