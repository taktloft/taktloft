---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Print and export
description: Print a song or save it as PDF, as a score, as parts or both, and see the pages first.
---

Press <kbd>Ctrl</kbd>+<kbd>P</kbd>, then <kbd>Enter</kbd>: that prints the whole song.

Everything that leaves Taktloft goes through this one window, **Print and export**. It is also
behind the button with the arrow pointing up, next to **Save as…**. Choose what you want on the
left:

| Format | |
|---|---|
| **Print** | Pages for your printer |
| **PDF** | The same pages as files |
| **Audio** | WAV, FLAC, MP3 or Ogg Vorbis: [Export audio](/how-to/export-audio/) |

On the right are the pages as they will come out; the arrows below go through them. A small
window has no room for the pages, and a very small one shows the formats as a list at the top.

MIDI, MusicXML and Guitar Pro files are on the roadmap
([#154](https://github.com/taktloft/taktloft/issues/154),
[#155](https://github.com/taktloft/taktloft/issues/155),
[#161](https://github.com/taktloft/taktloft/issues/161)), and so are pages as pictures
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
   it replaces files that are there.

The notes stay sharp at every size, and title, lyrics and chord names can be searched and copied.
**Cancel** or <kbd>Esc</kbd> stops a long export; then no file is written or changed.

## Paper, margins and what is on the page

The pages follow the song's own settings: paper size, margins, header and footer, sizes and what
the notation shows. **Page and style…** in the window opens them
([Page and style](/how-to/stylesheet/)). Print and PDF are always black on white, whatever theme
Taktloft has.

## Taktloft remembers your choices

The format, the tracks, the files and the options are remembered for each song, for you: they are
not part of the song's file, and changing them doesn't mark the song as changed. A track you add
later is ticked.
