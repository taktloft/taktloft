---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Page and style
description: Paper, margins, title, header and footer, spacing, fonts, chord diagrams and which notation the score shows; saved with the song, with your own presets and default.
---

**Page and style** is a panel with everything about how a song looks. Open it with
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd>, from the view dropdown in the transport (**Page and style…**), the **View** menu, or the button in the Edit
panel's **Song** tab. Change something, and the score beside it changes at once; every change is
one undo step (<kbd>Ctrl</kbd>+<kbd>Z</kbd>).

- **Six subjects** on the left: Page; Header, footer; Spacing; Text, fonts; Chords; Notation. In
  a narrow panel they are a list at the top.
- **The search** at the top finds a setting in any of them. <kbd>Ctrl</kbd>+<kbd>K</kbd> finds
  them too, without the panel open.
- **A dot** beside a setting says that it isn't [your default](#your-default). Click the dot to
  put that setting back.

The settings are saved with the song, so everyone who opens it sees the same score. Some of them
only show on pages: the panel says so, with a button that switches to the
[pages](/getting-started/views/).

## Page

| Setting | Default | |
|---|---|---|
| **Size** | A4 | A4, Letter, A3, A5, Legal, Tabloid, or **Own size** with a width and height from 80 to 600 mm |
| **Orientation** | Portrait | Landscape turns the paper sideways |
| **Margins** | 15 mm | 0 to 100 mm on each side |
| **Title and subtitle**, **Artist**, **Words and music**, **Tuning and capo** | shown | The title block at the top of page 1, from the song's information (Edit panel, **Song** tab) and the tracks |
| **Album** | off | The album below the artist |
| **Staff height** | 7 mm | The height of a five-line staff, 3 to 12 mm: smaller staves fit more bars on a line and more lines on a page |

## Header, footer

Each page has a header and a footer with a text on the left, in the centre and on the right.
The buttons below them insert what is filled in for each page:

| Button | In the text | Becomes |
|---|---|---|
| **Title**, **Subtitle**, **Artist**, **Album** | `%TITLE%`, `%SUBTITLE%`, `%ARTIST%`, `%ALBUM%` | The song's information |
| **Words**, **Music**, **Tabbed by**, **Copyright** | `%WORDS%`, `%MUSIC%`, `%TABBER%`, `%COPYRIGHT%` | Who wrote the words and the music, who tabbed it, the copyright |
| **Page**, **Pages** | `%PAGE%`, `%PAGES%` | The page's number and how many pages there are |

By default the footer shows the copyright on the left and "page/pages" in the centre; the header
is empty. Page 1 has the title block instead of the header, unless you switch on **Header on
page 1 too**.

## Spacing

- **Between systems**, **Between tracks** and **Notation to tab** are the least distances:
  staves move further apart where notes or marks need the room.
- **Stretch the last system** lets the last line end at the right edge like the others.
- **Spread systems over the page** moves the lines apart until they fill the page.
- **Strokes between systems** puts two slanted strokes at the left between the lines of a page, so
  that you see at once where the next one begins. The lines keep enough distance for them. Off by
  default.
- **Track names** stand before every line, before the first line only, or not at all. The first line
  has the full names, the others the short ones.

## Text, fonts

**All texts** chooses between Noto Sans and Noto Serif. Below it, each kind of text has a size of
its own, from 50 to 200 %: title, credits, section names, tempo, free text, lyrics, chord names,
bar numbers, track names, header and footer.

## Chords

[Chord diagrams](/how-to/chord-diagrams/) stand **above the score** where the chord is played, in
a **list on page 1** under the title, or **both**.

| Setting | Default | |
|---|---|---|
| **Size** | M | Small, medium or large, separately above the score and in the list |
| **Diagrams**, **Chord names** | shown | Without diagrams only the names stand above the score |
| **Finger numbers**, **Open and muted strings (o, x)** | shown | |
| **Frets shown** | 5 | 4, 5 or 6 frets per diagram |
| **Repeated chord** | Every time | When the same chord comes again right after itself: the diagram every time, its name only, or nothing |

## Notation

| Setting | Default | |
|---|---|---|
| **Bar numbers** | Every bar | Every bar, the start of a system, every 5 bars, or none |
| **C for 4/4, cut C for 2/2** | off | The old signs instead of the numbers |
| **Section names in a frame** | off | |
| **Rhythm in tab under standard notation** | shown | Off: a tab staff below a five-line staff shows only the frets, no stems, beams, flags, dots or rests (they are in the notation above) |
| **Stems in tab alone** | shown | Stems, beams, flags and dots of a track shown as tab only |
| **Rests in tab** | shown | |
| **Flat beams** | off | Beams are level instead of following the notes |
| **Triplet feel mark** | shown | |
| **Tempo**, **Dynamics**, **Hairpins**, **Free text**, **Lyrics**, **Pick strokes** | shown | What is hidden still plays. Without dynamics there are no hairpins either. |
| **H and P over legato** | shown | The letters over hammer-ons and pull-offs; the slurs stay |
| **Lines after P.M. and let ring** | shown | The dashed line to the last note |
| **Piano pedal** | Lines | The [sustain pedal](/how-to/piano/#the-sustain-pedal) as a line under the staves, or as *Ped.* and ✱ |
| **Clef changes** | Before the bar line | Where the small [clef](/how-to/clefs-and-octave-signs/#clefs) stands when it changes: before or after the bar line |
| **8 at the clef of guitars and basses** | off | An 8 below their clef says that they sound an octave lower than written |
| **TAB clef** | shown | |

## Presets

Keep a whole page and style under a name, for example *Large print* and *Handout A5*, and use it in
any song. The button at the bottom left of the panel (**⋯** at the top in a low panel) has them:

- **Save preset…** asks for a name and keeps the song's page and style. If the name exists, it asks
  before it replaces that preset: this is also how you change one.
- **A preset's name** sets the song in front to it, in one undo step.
- **✕** beside it deletes the preset (<kbd>Delete</kbd> does the same on the keyboard). Songs keep
  how they look, and **Undo** in the message brings the preset back.

The button says which one the song has: a preset, **My default** or **Taktloft's defaults**, with
*(changed)* after you changed a setting, or **Own style** if it is none of them. A song doesn't
follow a preset: if you change a preset, choose it again in the songs that shall have it.

To print a song in two styles, choose the first preset, [print or export](/how-to/print-and-export/), then
choose the second. Presets are kept on this computer, with your other settings.

## Your default

The same menu has three entries for the page and style new songs start with:

- **Save as my default** keeps the song's page and style as yours. Every new song
  (<kbd>Ctrl</kbd>+<kbd>N</kbd>) starts with it. Songs you open keep their own.
- **Use my default** puts your default into the song in front.
- **Taktloft's defaults** puts the song back to the defaults in the tables above.

**Reset all** takes away all dots: it puts everything back to your default, or to Taktloft's if
you haven't saved one. Your default is kept on this computer, with your other settings.

## Not offered

These switches of Guitar Pro's stylesheet have no counterpart in Taktloft, because it always does
one of the two, or doesn't have what they are about:

- **Courtesy signatures and accidentals:** a change of key or time at the start of a line stands
  in that line only, and accidentals are written where they are needed.
- **Beams over rests**, and which rests a beam includes.
- **"sl." over slides:** a slide is its line.
- **Real pitch of bends and harmonics:** the staff shows the fretted note.
- **Kinds of fingering letters** (T 1 2 3 4, p i m a c): fingers are numbers, in chord diagrams and on
  a [piano](/how-to/piano/#fingering).
- **Notes held over a bar in brackets**, and ghost notes without them.
- **The tuning before the first line:** it is in the title block.
- **Leaving out staves that are empty** in a line.
- **A font, bold or italic for each kind of text:** one font for all, a size for each.
- **Other names for the header's fields**, and a header of its own for page 1.

How many bars a line has, and line and page breaks of your own, are on the roadmap
([#147](https://github.com/taktloft/taktloft/issues/147)).
