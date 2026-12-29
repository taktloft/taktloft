<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying M06, group 5b: the tuner (#202)

What to do and what you should see. If something is different, write the step and what you saw into a
comment on the pull request. Everything that listens needs a real guitar or bass, an audio interface
or a microphone: the automatic tests only use generated sound. Open
`docs/testing/m06/files/instruments.musicxml`: tracks 1 to 6 are a guitar, a guitar with 8 strings, a
guitar with a capo, a bass with 5 strings, a piano and drums.

## The panel

- [ ] Click track 1, press <kbd>F10</kbd>. The tuner opens on the right: six rows, **E4** at the top,
      **E2** at the bottom, all empty, and below them "Nothing heard yet".
- [ ] <kbd>F10</kbd> again: it is gone. The tuning fork in the rail and "tuner" in the search
      (<kbd>Ctrl</kbd>+<kbd>K</kbd>) open it too.
- [ ] Click track 2: eight rows. Track 4: five, **B0** at the bottom. Track 6 (drums): the bass's
      rows stay.
- [ ] Track 3 (capo): under the rows it says to tune without the capo.

## The input

- [ ] The list beside the microphone has **No input**, **System default (…)** and your devices; an
      interface with two sockets has two entries.
- [ ] Choose the socket the guitar is in and play: the bar beside the list moves.
- [ ] *Preferences → Audio → Input* shows the same choice. Close Taktloft and start it again: still so.
- [ ] While the tuner is open, the system shows that the microphone is in use (Windows: the symbol in
      the taskbar). Close the tuner: the symbol is gone after a moment.

## Tuning, with a real instrument

- [ ] **One string** (at the top) is on. Play each string alone, the low E first: only its row gets a value,
      also while the others ring along, and it is the right row every time (#827).
- [ ] Switch **One string** off for the next points.
- [ ] Track 1: strum all six open strings. Within about a second every row shows a number, and ✓ or an
      arrow. Compare with another tuner: they agree within 2 cents.
- [ ] Turn one string down a little and strum: only its row changes, with **↑ up**.
- [ ] Play one string alone: only its row moves. No other string shows a value that was not played.
- [ ] Let it ring out: the values turn paler, then go.
- [ ] Don't play, talk or tap on the guitar: no string gets a value.
- [ ] Track 4 with a bass (or track 2 with a guitar with 7 or 8 strings): the lowest strings are
      recognised, too.
- [ ] With a microphone and an acoustic guitar, also with some noise in the room.
- [ ] Start playback while the tuner is open: the song plays without crackling.

## When something is wrong

- [ ] Pull the interface's cable: "… isn't connected", and the list says "(not connected)". Plug it in:
      it goes on without a click.
- [ ] Windows: *Settings → Privacy & security → Microphone*, switch off **Let desktop apps access your
      microphone**: the panel says it can't listen. Which of the messages comes? Switch it on again.
- [ ] **Change** below the rows opens the setting **Concert pitch**. At 444 Hz every string shows about
      16 cents less. Set it back to 440.

## Small and large

- [ ] Interface size 200 %, then 80 %; a window of 800 × 600; dark: every row can be read.
