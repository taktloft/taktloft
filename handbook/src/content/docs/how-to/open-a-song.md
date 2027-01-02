---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Open a song
description: Open Taktloft songs and files from Guitar Pro, MuseScore, TuxGuitar, MIDI and MusicXML.
---

Press <kbd>Ctrl</kbd>+<kbd>O</kbd> and choose a file. You can also drop a file on the window.
Taktloft opens its own songs (`.tlft`) and [files from other programs](/reference/file-formats/),
such as Guitar Pro. Every song opens in [its own tab](/how-to/several-songs/).

To open a song you used before, click **Recent** next to the folder button.

## The start page

You see the start page when you start Taktloft and when you close the last song. To get back to
it, click the logo at the top left. Your open songs stay open.

- **New song** (<kbd>Ctrl</kbd>+<kbd>N</kbd>) gives you an empty song with one guitar track.
- **Open file…** (<kbd>Ctrl</kbd>+<kbd>O</kbd>) opens a file.
- **Demo song** opens [a finished rock song](/getting-started/first-song/) to explore.
- **Restore last session** brings back the songs you had open, with
  [unsaved changes](/how-to/save-and-restore/#get-your-work-back). It appears only if
  there is something to restore.
- **Recent songs** lists songs you opened before. Click **×** to take one off the list. A song is
  crossed out if its file is missing.

## Files from other programs

Taktloft never changes a file from another program. When you save, you get a new Taktloft song
next to it.

If a file contains something Taktloft can't use, or had to guess, a message lists it. Check those
places first.

- **MIDI** files contain only keys and times. Taktloft chooses the note values, strings and frets.
  On guitars and basses, notes that ring into each other get *let ring*.
  If someone played the file by hand, check the rhythms.
- **MuseScore** files must come from MuseScore 3 or 4. Open an older file in MuseScore and save it
  there again. Volume and pan from MuseScore 4's mixer don't come along, so check the mix.
- **TuxGuitar** files keep volume, pan, mute and solo. Chorus, reverb, phaser and tremolo are left
  out.

## If a file doesn't open

A message says why. Check the [list of file formats](/reference/file-formats/). If yours isn't on
it, export the song from the other program as MusicXML.

## Open a song from the command line

```sh
taktloft-desktop "My song.gp"
```
