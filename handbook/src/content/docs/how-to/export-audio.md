---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Export audio
description: Save the song, a part of it or each track as a WAV, FLAC, MP3 or Ogg Vorbis file.
---

The file sounds like the song when you press **Play**, with the mixer and all effects.

1. Press <kbd>Ctrl</kbd>+<kbd>E</kbd>.
2. Under **What to export**, choose **The whole song**. If a loop is on, **The loop** is chosen at first.
3. Choose the **File type**, for example **MP3** to share the song.
4. Click **Export…** and choose a folder and a name.

The window shows when the file is done. To stop the export, click **Cancel**.

## Choose the file type

| File type | Good for |
|---|---|
| **WAV** | Working on in another music program. Large files |
| **FLAC** | The same quality as WAV in about half the size |
| **MP3** | Sharing. Plays everywhere |
| **Ogg Vorbis** | Sharing. Better quality than an MP3 of the same size |

**Quality** sets the size of the file. For WAV and FLAC, choose **24-bit** if you want to mix or master the song
later.

## Export a part of the song

1. Select the bars in the score, or [loop](/getting-started/play/#loop-a-passage) them.
2. Press <kbd>Ctrl</kbd>+<kbd>E</kbd>.
3. Under **What to export**, choose **The selected bars** or **The loop**. They play once.

## One file per track

To mix the song in another program, choose **One file per track**. Each file has the name of its track, such as
`Song - 02 Bass.wav`.

- A track that you can't hear, because of mute or solo, gets no file.
- The files have the sound, the effects, the volume, the pan and the [automation](/how-to/automation/) of each
  track, and the volume of the master channel.
- They don't have what [buses and FX channels](/how-to/buses-and-sends/) add, such as a shared reverb or the
  fader of a bus. The effects of the master channel are missing too. So together they can sound different from
  the mix.

## Add a click

Check **Metronome** or **Count-in** to hear the click in the file. With **One file per track**, the click gets
a file of its own.

## Good to know

- **Speed:** the file has the tempo of the score, even if you practise at another speed.
- **End:** the file goes on for a few seconds after the last bar, so that notes and reverb can fade away.
- **Files with the same name:** Taktloft asks before it replaces them. If you cancel the export, the old files
  stay.
- **Sample rate:** the file has the sample rate of your audio device, usually 44.1 or 48 kHz. You
  [can't choose it yet](https://github.com/taktloft/taktloft/issues/396).
- **Leftover file:** if Taktloft closes during an export, a file named `taktloft-….tmp` can stay in the folder.
  You can delete it.
