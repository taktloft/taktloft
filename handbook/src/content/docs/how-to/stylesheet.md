---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Change how the score looks
description: Set the paper, the header and footer, the spacing, the fonts and what the notation shows.
---

The panel **Page and style** has all settings for the look of a song. To open it, click **View** at the top right, then **Page
and style** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd>).

1. Choose a topic on the left, or type a word into the search box at the top.
2. Change a setting. The score changes right away.

To take a change back, press <kbd>Ctrl</kbd>+<kbd>Z</kbd>.

A dot beside a setting means that you changed it. Click the dot to go back to [your default](#your-default).

Some settings show only on pages. Then click **Show pages** in the panel. The settings are saved in the song, so everybody who
opens it sees the same.

## Page

| Setting | What it does |
|---|---|
| **Size** | The paper, such as A4 or Letter. With **Own size**, each side can have 80 to 600 mm |
| **Orientation** | **Portrait** or **Landscape** |
| **Margins** | The empty space at each side, up to 100 mm |
| **Title block, on page 1** | What you see at the top of page 1. You write the title, the artist and the rest on the **Song** tab of the [**Edit** panel](/getting-started/inspector/#the-song-tab) |
| **Staff height** | The size of the music, from 3 to 12 mm. With a smaller size, more bars fit on a page |

## Header, footer

The header is at the top of each page, the footer at the bottom. Both have a text on the left, in the centre and on the right.

Click into a text and type. To insert something that Taktloft fills in, such as the title or the page number, click a button
below:

| Button | In the text |
|---|---|
| **Title**, **Subtitle** | `%TITLE%`, `%SUBTITLE%` |
| **Artist**, **Album** | `%ARTIST%`, `%ALBUM%` |
| **Words**, **Music** | `%WORDS%`, `%MUSIC%` |
| **Tabbed by**, **Copyright** | `%TABBER%`, `%COPYRIGHT%` |
| **Page**, **Pages** (how many there are) | `%PAGE%`, `%PAGES%` |

Page 1 has the title block instead of the header. To see both, switch on **Header on page 1 too**.

## Spacing

A **system** is one line of the score with all its tracks.

| Setting | What it does |
|---|---|
| **Between systems**, **Between tracks**, **Notation to tab** | The smallest distance. If notes need more room, the distance grows |
| **Stretch the last system** | The last line is as wide as the others |
| **Spread systems over the page** | The lines fill the whole page |
| **Strokes between systems** | Two slanted strokes show where the next line starts |
| **Track names** | At every line, only at the first, or never. The first line has the full names, the others the short ones |

## Text, fonts

Under **All texts**, choose a font for the whole score. Under **Sizes**, make each kind of text smaller or larger, such as lyrics
or chord names.

## Chords

| Setting | What it does |
|---|---|
| **Chord diagrams** | Shows them above the score, in a list on page 1, or both |
| **Size** | Small, medium or large |
| **Diagrams**, **Chord names** | Switch off **Diagrams** to see only the names |
| **Finger numbers**, **Open and muted strings (o, x)** | Shows or hides them in the diagrams |
| **Frets shown** | 4, 5 or 6 frets in a diagram |
| **Repeated chord** | If the same chord comes again, shows the diagram, only the name, or nothing |

To add chords to your song, see [Chord diagrams](/how-to/chord-diagrams/).

## Notation

What you hide here still plays.

| Setting | What it does |
|---|---|
| **Bar numbers** | At every bar, at the start of a system, every 5 bars, or not at all |
| **C for 4/4, cut C for 2/2** | Shows the old signs instead of numbers |
| **Section names in a frame** | Draws a box around names such as *Verse* |
| **Rhythm in tab under standard notation** | Shows stems and rests also in the tab. Without it, the tab has only the frets |
| **Stems in tab alone**, **Rests in tab** | Shows them in tracks that have only tab |
| **Flat beams** | Draws the beams level, and not along the notes |
| **Triplet feel mark** | Shows the sign for [swing](/how-to/swing-and-grooves/#the-marks-in-the-score) |
| **Tempo**, **Dynamics**, **Hairpins**, **Free text**, **Lyrics**, **Pick strokes** | Shows or hides them. Hairpins (the signs for getting louder or softer) need **Dynamics** |
| **H and P over legato** | Shows the letters at hammer-ons and pull-offs |
| **Lines after P.M. and let ring** | Shows how long a palm mute or let ring lasts |
| **Piano pedal** | Shows the [pedal](/how-to/piano/#the-sustain-pedal) as lines, or as *Ped.* and ✱ |
| **Clef changes** | Puts a new [clef](/how-to/clefs-and-octave-signs/#clefs) before or after the bar line |
| **8 at the clef of guitars and basses** | Shows that they sound an octave lower than written |
| **TAB clef** | Shows the word *TAB* at the start of the line |

## Presets

A **preset** keeps all these settings under a name, such as *Large print*. You can use it in every song.

- **Save a preset:** click the button at the bottom left of the panel, then **Save preset…**. Type a name.
- **Use it in another song:** open the song, click the button and choose the name.
- **Change it:** use it, change the settings and save it again under the same name.
- **Delete it:** click the button, then **✕** beside the name.

Songs that use the preset don't change when you change or delete it. In a low panel, the button is **⋯** at the top.

## Your default

To start all new songs with your own look:

1. Change the settings in a song.
2. Click the button at the bottom left of the panel.
3. Click **Save as my default**.

Songs you already have don't change. To use your default in one of them, open the same list and choose **Use my default**.
**Taktloft's defaults** goes back to the original settings.

**Reset all** sets everything in this song back to your default. Your presets and your default stay on this computer.

## What you can't change

If you know the stylesheet of Guitar Pro, you may miss some of its settings. Taktloft always does it like this:

- **Key and time changes** at the start of a line appear only in that line.
- **Bends and harmonics** show the fretted note in the standard notation.
- **Slides** have a line, but no "sl.".
- **Fingerings** are numbers.
- **The tuning** is in the title block.
- **Empty staves** stay in the score.
- **All texts** have the same font.

You can't set line and page breaks yet ([#147](https://github.com/taktloft/taktloft/issues/147)).
