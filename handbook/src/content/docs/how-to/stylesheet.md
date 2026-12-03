---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The stylesheet
description: Paper, margins, staff size, header and footer, and which notation the score shows; saved with the song, with your own default.
---

Every song has a **stylesheet**, like Guitar Pro's (File → Stylesheet there): how the song
looks on paper and which notation the score shows. It is saved with the song, so everyone who
opens it sees the same score. A new song starts with Taktloft's defaults, or with
[your own](#your-default).

## Open it

Open the [Edit panel](/getting-started/inspector/) (<kbd>F2</kbd>), go to the **Song** tab
(<kbd>Shift</kbd>+<kbd>F4</kbd>) and open the folded **Stylesheet** section. Every change is
one undo step (<kbd>Ctrl</kbd>+<kbd>Z</kbd>).

## Page

| Setting | Default | |
|---|---|---|
| **Paper** | A4 | A4, A3, A5, Letter, Legal or Tabloid |
| **Landscape** | off | Turns the paper sideways |
| **Margins** (top, bottom, left, right) | 15 mm | 0 to 100 mm |
| **Staff size** | 7 mm | The height of a five-line staff on paper, 3 to 12 mm: smaller staves fit more bars on a line |

The page settings are used once the page view shows real paper pages and the song can be
printed ([#143](https://github.com/strassan/taktloft/issues/143),
[#151](https://github.com/strassan/taktloft/issues/151)). Until then the page view fills the
width of the window, whatever the paper.

## Header and footer

Each page has a header and a footer with a text on the left, in the centre and on the right.
A text can hold fields that are filled in for each page, written as in Guitar Pro:

| Field | Becomes |
|---|---|
| `%TITLE%`, `%SUBTITLE%`, `%ARTIST%`, `%ALBUM%` | The song's information (Song tab, **Information**) |
| `%WORDS%`, `%MUSIC%`, `%TABBER%`, `%COPYRIGHT%` | Who wrote the words and the music, who tabbed it, the copyright |
| `%PAGE%`, `%PAGES%` | The page's number and how many pages there are |

By default the footer shows the copyright on the left and "page/pages" in the centre; the
header is empty. Like the page settings, header and footer show on paper pages and in print.

## Notation

| Switch | Default | |
|---|---|---|
| **Hide rhythm in tab under standard notation** | off | A tab staff below a five-line staff shows only the frets: no stems, beams, flags, dots or rests (they are in the notation above). A track shown as tab only keeps its rhythm. |
| **Hide chord diagrams** | off | [Chords](/how-to/chord-diagrams/) show their name only. |
| **Hide dynamics** | off | No *ppp* … *fff* and no hairpins under the staves. The [dynamics](/how-to/enter-tab/#dynamics) still play. |
| **Hide tempo** | off | No [tempo marks](/how-to/automation/#tempo-marks-in-the-score) (♩ = 120) above the system. The tempo still plays. |
| **Show bar numbers** | on | The number above every bar. |

The switches change the score at once, in both views.

The rest of Guitar Pro's stylesheet
(systems and staff spacing, fonts, the other switches) follows in
[#146](https://github.com/strassan/taktloft/issues/146).

## Your default

- **Save as my default** keeps the song's stylesheet as yours. Every new song
  (<kbd>Ctrl</kbd>+<kbd>N</kbd>) starts with it. Songs you open keep their own stylesheet.
- **Use my default** puts your default into the song in front (one undo step).
- **Taktloft's defaults** puts the song back to Taktloft's stylesheet.

Your default is kept on this computer, with your other settings.
