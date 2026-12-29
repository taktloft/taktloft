---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Swing and grooves
description: Give a section a swing amount and a groove template, so it plays with the feel you want.
---

Written eighth notes are all the same length, but a band hardly plays them that way. A
**groove** makes a section play with a feel: **swing** that moves the off-beat notes, and an
optional **template** that shifts and accents the notes the way a style does. It changes how the
song *sounds*, not how it is written: the notes stay where you put them.

A groove belongs to a **section** (a named block of the song that starts at a bar and lasts
until the next section) and plays in all tracks, guitars and drums alike. The metronome clicks
stay straight.

## Give a section a groove

1. Make sure the bar is in a section: put the cursor on the first bar of the block and type a
   name into **Section name** in the Edit panel's **Bar** tab. Bars before the first section have
   none.
2. Put the cursor anywhere in the section. In the Edit panel's **Bar** tab, open the folded
   **Groove** row.
3. Tick **Give the section a groove**. The controls below appear.
4. Choose the **grid** (*Swing on*): **Eighths** moves the second eighth of every quarter
   note, **Sixteenths** the second sixteenth of every eighth note.
5. Set the **swing** with the slider or type a number between 50 and 75 %.
6. Optionally choose a **template** and how strongly it applies with **Template amount**.

Every change is one undo step. To take the groove away, untick the box.

## Swing

Swing is defined like the swing knob of a drum machine. Two notes of the grid make a pair; the
swing says *where the second note of the pair falls within the pair*:

| Swing | Feel | Long and short note |
| --- | --- | --- |
| 50 % | Straight: both notes equally long | 1 : 1 |
| 58 % | A light hip-hop swing | about 1.4 : 1 |
| 66.7 % | Triplet feel: the classic shuffle or jazz swing | 2 : 1 |
| 75 % | Dotted: a hard, skipping feel | 3 : 1 |

Only the notes that fall between the beats move; notes on the beat stay. The note before the
moved one gets longer, the one after it shorter, so a pair of eighths becomes a long and a short
note and nothing overlaps. Notes shorter than the grid (sixteenths inside a swung eighth) move
along in proportion.

## Templates

A template is a small table for one beat or one bar: for every step of its grid it says how
much earlier or later that note is played and how loud. Taktloft has eight, made for it:

| Template | What it does |
| --- | --- |
| Laid back | Everything a little late, the off-beat sixteenths later still, and softer. |
| Pushed (ahead) | Everything a little early, the off-beat sixteenths most. |
| Funk sixteenths | The first and third sixteenth of each beat are accented, the second and fourth ghosted, with a slight swing. |
| Hip-hop | Sixteenth swing at about 58 % with a soft off-beat, like a drum machine. |
| Shuffle | The off-beat eighths a third of an eighth late (a triplet shuffle) and softer. |
| Bossa nova | A gentle eighth pulse over the bar, the off-beats slightly late. |
| Reggae (one drop) | The third beat leans, the off-beat chops are strong and a little late. |
| Rock backbeat | Accents on beats 2 and 4 of a 4/4 bar. |

**Template amount** (0 to 100 %) scales both the timing and the loudness: at 0 % the template
does nothing, at 50 % it moves and accents half as much. The template is added after the swing,
so you can combine them, for example a hip-hop template on a section with 58 % swing.

A template changes the velocity of the notes that start exactly on one of its steps (eighth
notes for the eighth templates, sixteenth notes for the sixteenth ones); other notes keep their
loudness but are moved with their neighbours. The bar and beat templates start again at every
bar line; the bar templates are made for 4/4.

## The triplet feel of a bar

Single bars can have a fixed feel too: **Triplet feel** in the Edit panel's **Bar** tab offers
triplet, dotted and Scottish eighths or sixteenths, as in Guitar Pro, and shows the mark the score
will have. **A groove replaces the triplet feel of the bars of its section** when the song plays;
the Bar tab says so under **Triplet feel**.

Guitar Pro files have no swing amount, so imported songs come in without grooves; give a
section one and set the bars' triplet feel back to *None* if you like.

## The marks in the score

Where the feel changes, the score says so above the first bar, beside the tempo:

- **Two notes = how they are played,** for a triplet feel and for a groove that swings the same
  way (66.7 % is a triplet, 75 % a dotted note).
- **The notes with "Swing 62 %",** and the template with its amount, for any other groove.
- **Two notes = the same two notes** where the song is straight again.

## Copying and moving sections

A groove is part of its section: when you duplicate or move a section, the groove goes along.
Taking a section away (emptying **Section name** at its first bar) takes its groove with it;
the bars then belong to the section before.

See also: [Arrange sections](/how-to/arrange-sections/).
