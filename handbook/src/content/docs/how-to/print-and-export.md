---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Print and export
description: Print a song or save it as PDF, MusicXML, Guitar Pro or MIDI, as a score, as parts or both.
---

Press <kbd>Ctrl</kbd>+<kbd>P</kbd>, then <kbd>Enter</kbd>: that prints the whole song.

Everything that leaves Taktloft goes through this one window, **Print and export**. It is also
behind the button with the arrow pointing up, next to **Save as…**. Choose what you want on the
left:

| Format | |
|---|---|
| **Print** | Pages for your printer |
| **PDF** | The same pages as files |
| **MusicXML** | The notes for other notation programs, such as MuseScore or Dorico |
| **Guitar Pro** (experimental) | The song for Guitar Pro 7 and 8 |
| **MIDI** | The notes for a DAW |
| **Audio** | WAV, FLAC, MP3 or Ogg Vorbis: [Export audio](/how-to/export-audio/) |

For print and PDF, the pages are on the right as they will come out; the arrows below go through them. When
you print only some pages, only those are there. A small
window has no room for the pages, and a very small one shows the formats as a list at the top.

If a text has characters that Taktloft's fonts don't have, the pages show `?` for them and the
window names them ([which ones there are](/how-to/text-and-free-time/#letters-and-signs)).

Pages as pictures are on the roadmap
([#153](https://github.com/taktloft/taktloft/issues/153)).

## Score and parts

Tick the **Tracks** you want; all of them are ticked for a new song. It doesn't matter which
tracks the score shows at the moment. Then choose what to make of them:

- **One file with all of them** (for print, **The score with all of them**): the tracks below each
  other.
- **One file per track** (**Every track on its own**): a part for each player, with line and page
  breaks of its own and the track's name at the top left of the first page.
- **Both**: the score, then every part.

## Print

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd>.
2. Choose the tracks, and under **Pages** all of them or some, such as `1-3, 5`. The count goes
   through everything that is printed, the score first and then the parts.
3. Click **Print…**. The system's print window opens: choose the printer and the copies there.

The pages have their margins in them. If the print window has a setting for scaling or margins,
leave it at the actual size (100 %) and no margins.

## Save as PDF

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd> and choose **PDF**.
2. Choose the tracks and the files.
3. Click **Save PDF…** and choose the file. For several files you choose a folder: the score gets
   the song's name, the parts the track's name as well (`Song - Bass.pdf`). Taktloft asks before
   it replaces files that are there, whatever the format.

The notes stay sharp at every size, and title, lyrics and chord names can be searched and copied.
**Cancel** or <kbd>Esc</kbd> stops a long export; then no file is written or changed.

## Save as MusicXML

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd> and choose **MusicXML**.
2. Choose the tracks and the files, as for PDF.
3. Under **Staves of guitar and bass**, choose what the other program should get: the staves the
   song shows, only standard notation or only the tab.
4. Click **Save MusicXML…**.

**Compressed (.mxl)** makes a much smaller file; most programs open both.

The file has the notes with strings and frets, techniques, chords with their diagrams, lyrics,
dynamics, texts, sections, repeats, jumps and tempo. When MusicXML can't hold something of your
song, the window says so above the button before you save:

| In the song | In the file |
|---|---|
| [Bars of single tracks](/how-to/polymeter/) | Cut at the song's bar lines, with ties |
| Pinch, tapped and other artificial harmonics | Artificial harmonics |
| Trills wider than a whole tone | Trills of a whole tone |
| Gradual tempo changes | The tempo at the start and at the end |
| Notes behind the end of their bar, the grooves of sections, how long a strum takes, ring breaks, volume and pan curves, octave signs where only tab is written | Left out |

Effects, plugins, mute, solo and the page style are never in it.

## Save as Guitar Pro

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd> and choose **Guitar Pro**.
2. Choose the tracks and the files, and click **Save Guitar Pro…**.

This makes a `.gp` file for Guitar Pro 7 and 8. It is **experimental**: look at the file in Guitar
Pro before you rely on it, and keep the song as a Taktloft file.

The file has the notes with strings and frets, techniques, chords with their diagrams, lyrics,
sections, repeats, jumps, tempo, the tracks' sounds (electric guitars with their pickup) and the
mixer. A song you opened from a Guitar Pro 7 or 8 file has the same music when you save it as one
again. When the format can't hold something of your song, the window says so above the button before
you save:

| In the song | In the file |
|---|---|
| [Bars of single tracks](/how-to/polymeter/) | Cut at the song's bar lines, with ties |
| Notes of one beat that are not equally loud | All as loud as the loudest |
| Bends and whammy bar moves with two heights in the middle | One height in the middle |
| Curved volume and pan changes | Straight lines |
| Volumes above Guitar Pro's highest | Guitar Pro's highest |
| Some chord diagrams | Another first fret or fingering |
| The master volume, plugins and sounds you chose, the grooves of sections, ring breaks, the [pedal and fingering](/how-to/piano/) of a piano, notes behind the end of their bar or without a string or drum | Left out |

What only Taktloft has is never in it: the page style, humanizing and how the drum lanes are set
up. A track without strings, such as a piano, gets a tuning in the file, because Guitar Pro needs
one; its notes stay the same.

## Save as MIDI

1. Press <kbd>Ctrl</kbd>+<kbd>P</kbd> and choose **MIDI**.
2. Choose the tracks and the files, and click **Save MIDI…**.

A MIDI file holds what is played, not what is written:

- Repeats and jumps are written out, so the file is as long as the song sounds.
- Strums, grace notes, trills and tremolo picking are single notes; bends, slides, vibrato and the
  whammy bar are pitch bends; palm mutes are short, ghost notes and dead notes soft.
- The sustain pedal is controller 64.
- Every staff is a track with its instrument, volume and pan. Drums are on channel 10.
- Tempo, time and key signatures, section names and lyrics are in it. Strings and frets, chord
  names, dynamics as marks, fingering, golpes, effects and plugins are not. Muted tracks are.

When you open a MIDI file, Taktloft works out note values, voices, strings and frets. On guitars and
basses, notes that ring into each other become one voice with *let ring*. There is a second voice only
where notes start together and end apart, such as a melody over a held bass; the higher notes are in the
first voice.

## Open what was written

When the files are written, the window says so and offers **Open file**, with the program your
computer uses for such files, and **Open folder**. For several files there is only **Open folder**.
In a browser the files are among your downloads instead.

## Paper, margins and what is on the page

The pages follow the song's own settings: paper size, margins, header and footer, sizes and what
the notation shows. **Page and style…** in the window opens them
([Page and style](/how-to/stylesheet/)). Print and PDF are always black on white, whatever theme
Taktloft has.

## Taktloft remembers your choices

The format, the tracks, the files and the options are remembered for each song, for you: they are
not part of the song's file, and changing them doesn't mark the song as changed. A track you add
later is ticked.
