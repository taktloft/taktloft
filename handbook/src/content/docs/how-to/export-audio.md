---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Export audio
description: Save the song, some bars or each track as a WAV, FLAC, MP3 or Ogg Vorbis file.
---

Taktloft turns a song into an audio file that sounds as it does when you press Play: with the
mixer (volume, pan, mute and solo), the sound of each track, the amps, your plugins and the
automation. It renders the song faster than it plays, without the audio device.

## Export the song

1. Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>, or choose **Audio** in the window
   [Print and export](/how-to/print-and-export/).
2. Choose the **File type** and its **Quality**:

   | File type | Quality | What it is for |
   |---|---|---|
   | WAV | 16-bit (CD), 24-bit, 32-bit float | Uncompressed; for other music programs and further work |
   | FLAC | 16-bit (CD), 24-bit | Lossless and about half the size of WAV |
   | MP3 | 128 to 320 kbit/s | Plays everywhere; for sharing |
   | Ogg Vorbis | Quality 4 to 10 (about 128 to 500 kbit/s) | Smaller than MP3 at the same quality |

3. Choose **What to export**: **The whole song**, **The selected bars** (select them in the score
   first) or **The loop** (when looping is on). Selected bars and the loop are played once,
   from the first bar to the last, with repeats as they come in between.
4. Choose the **Files**: **One file: the mix**, or **One file per track**.
5. Tick **Metronome** and **Count-in** to hear the clicks in the file; both are off by default.
6. Click **Export…**, and choose where to save the file and its name. The format's
   ending (such as `.wav`) is added if you leave it out.

A progress bar shows how far it is; **Cancel** (or <kbd>Esc</kbd>) stops the export. When it is
done, the window lists the files; **Close** goes back to the score. Music that was playing stops
when the export starts. Your choices are remembered for the song.

If files of the same names are there already, with **One file per track** too, the window names
them and asks before it replaces them. Each is replaced only when the new one is complete: after a
cancelled or failed export it is still there. Until then the export writes to `taktloft-….tmp` in the same
folder; if Taktloft is closed in the middle, that file stays, and you can delete it.

The file goes on for as long as the last notes ring: two seconds after the last bar, and longer
while a reverb or delay still sounds (up to ten seconds more).

## One file per track

With **One file per track**, every track you hear in the mix gets a file of its own, named after
the file you chose and the track: `Song - 01 Lead guitar.wav`, `Song - 02 Bass.wav`, and so on.
With the metronome or the count-in on, the clicks get a file too (`Song - Metronome.wav`).
Muted tracks, and tracks that a solo silences, get no file.

Each track's file is the track as it goes into the mix: its sound, its inserts, its volume, pan
and automation, and the master volume. The master's inserts only shape the mix, so with plugins
on the master the track files don't add up to the mix exactly.

## Good to know

- The sample rate is the one your audio device runs at (usually 44.1 or 48 kHz), so that every
  plugin keeps its settings; MP3 goes up to 48 kHz. Choosing the rate is on the roadmap
  ([#396](https://github.com/taktloft/taktloft/issues/396)).
- A 16-bit file gets a little dither, the usual noise that keeps quiet passages clean.
- The file holds the song as it is when the export begins, after you have chosen where to save it.
  If another song is in front by then, or the first or last bar you chose is gone, nothing is
  exported and the window says so.
- The playback speed of the transport is not used: the export plays at the written tempo.
- MP3 files are made with LAME and Ogg Vorbis files with libvorbis (aoTuV); WAV and FLAC with
  Taktloft's own Rust libraries ([credits](/reference/credits/)).
