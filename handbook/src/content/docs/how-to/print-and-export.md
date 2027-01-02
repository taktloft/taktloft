---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Print and export
description: Print a song, or save it as PDF, MusicXML, Guitar Pro or MIDI.
---

To print a song or to use it in another program, click the button with the arrow that points up (<kbd>Ctrl</kbd>+<kbd>P</kbd>).
Then choose a format on the left:

| Format | Use it to |
|---|---|
| **Print** | Print the score |
| **PDF** | Send the score to somebody, or read it on a tablet |
| **MusicXML** | Open the notes in another notation program, such as MuseScore or Dorico |
| **Guitar Pro** (experimental) | Open the song in Guitar Pro 7 or 8 |
| **MIDI** | Use the notes in a music production program (DAW) |
| **Audio** | Get a recording of the song. See [Export audio](/how-to/export-audio/) |

## Print

To print the whole song right away, press <kbd>Ctrl</kbd>+<kbd>P</kbd> and then <kbd>Enter</kbd>. To choose what you print:

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd>.
2. Under **Tracks**, check the tracks you want.
3. Under **Prints**, choose [the score, the parts or both](#score-and-parts).
4. Optional: under **Pages**, type the pages you want, such as `1-3, 5`.
5. Click **Print…**. The print window of your computer opens.
6. Choose the printer and print.

On the right, you see the pages before you print. If the print window asks for a size, choose 100 % and no margins. The
pages already have margins.

To change the paper, the margins or what the pages show, click [**Page and style…**](/how-to/stylesheet/). Pages are always
black on white.

## Save as PDF

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd> and choose **PDF**.
2. Under **Tracks**, check the tracks you want.
3. Under **Files**, choose [the score, the parts or both](#score-and-parts).
4. Click **Save PDF…** and choose a name. For several files, choose a folder.

If a file is there already, Taktloft asks before it replaces it.

## Score and parts

The **score** shows all tracks below each other. A **part** shows one track, for one player. The name of the track is on its
first page.

| For print | For files | What you get |
|---|---|---|
| **The score with all of them** | **One file with all of them** | The score |
| **Every track on its own** | **One file per track** | A part for each player |
| **Both** | **Both: the full score and every part** | The score and all parts |

The tracks you check here don't have to be the ones you see in the score.

## Save as MusicXML

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd> and choose **MusicXML**.
2. Choose the tracks and the files.
3. Under **Staves of guitar and bass**, choose standard notation, tab or what the song shows.
4. Click **Save MusicXML…**.

**Compressed (.mxl)** makes a smaller file. Most programs can open it.

The file contains the notes with their frets, and also the techniques, chords, lyrics, repeats and the tempo. Effects, plugins,
mute, solo and the page style are not in it. If something in your song can't be saved, the window tells you before you save:

| In your song | In the file |
|---|---|
| [A different meter for one track](/how-to/polymeter/) | The notes are split at the bar lines of the song |
| Pinch, tapped and other artificial harmonics | Artificial harmonics |
| Trills wider than a whole tone | Trills of a whole tone |
| Gradual tempo changes | The tempo at the start and at the end |
| Notes after the end of a full bar | Not in the file |
| Grooves, ring breaks, the length of strums, curves for volume and pan | Not in the file |
| Octave signs of a track that shows only tab | Not in the file |

## Save as Guitar Pro

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd> and choose **Guitar Pro**.
2. Choose the tracks and the files.
3. Click **Save Guitar Pro…**.

This makes a `.gp` file for Guitar Pro 7 and 8. It is **experimental**. Check the file in Guitar Pro, and also keep your song as
a Taktloft file.

The file contains the notes, techniques, chords, lyrics, repeats, the tempo, the sounds and the mixer. If you opened the song
from a Guitar Pro 7 or 8 file, the music stays the same. If something in your song can't be saved, the window tells you before you save:

| In your song | In the file |
|---|---|
| [A different meter for one track](/how-to/polymeter/) | The notes are split at the bar lines of the song |
| Notes of one beat with different dynamics | All as loud as the loudest |
| Bends and whammy bar moves with two heights in the middle | One height in the middle |
| Curved changes of volume and pan | Straight lines |
| Volumes above the highest in Guitar Pro | The highest in Guitar Pro |
| Some chord diagrams | Another first fret or fingering |
| Plugins, sounds you chose and the master volume | Not in the file |
| Grooves, ring breaks, piano pedal and piano fingering | Not in the file |
| Notes after the end of a full bar, or without a string or a drum | Not in the file |

The page style, **Humanize** and your order of the drum lanes are never in the file. A track without strings, such as a piano, gets a
tuning, because Guitar Pro needs one.

## Save as MIDI

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd> and choose **MIDI**.
2. Choose the tracks and the files.
3. Click **Save MIDI…**.

A MIDI file contains what you hear, not what is written:

- **Repeats** are played out, so the file is as long as the song.
- **Bends, slides and vibrato** change the pitch of the notes.
- **Strums, grace notes and trills** are single notes. Palm-muted notes are short, ghost notes and dead notes are soft.
- **Drums** are on channel 10.
- **Muted tracks** are in the file too.

Tempo, time signatures, keys, section names and lyrics are in the file. Frets, chord names, effects and plugins are not.

## Open what was written

After saving, click **Open file** or **Open folder**. If you use Taktloft in a browser, the files are in your downloads.

## Good to know

- Taktloft remembers the format, the tracks and the options for each song.
- If a `?` appears on the pages, the fonts don't have that
  [letter or sign](/how-to/text-and-free-time/#letters-and-signs).
- You can't save pages as pictures yet ([#153](https://github.com/taktloft/taktloft/issues/153)).
