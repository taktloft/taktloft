---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Repeats, endings and jumps
description: Repeat signs, first and second endings, simile signs, Segno, Coda, Fine, D.C. and D.S.
---

The form of a song is set per bar, in the [Edit panel's **Bar** tab](/getting-started/inspector/#the-bar-tab).
Put the cursor in the bar, then:

- **Repeat start** and **Repeat end** draw the repeat signs. With **Repeat end** on,
  **Played (times)** says how often the range is played in total: 2 for a plain repeat, up
  to 32. From 3 on, the score shows it (×3) above the bar.
- **Ending, on pass** marks the bar as an ending: press the numbers of the passes it is
  played on. Press **1** and **2** in the bar before the repeat sign and **3** in the bar after
  it, and the score shows the brackets *1., 2.* and *3.*; an ending can span several bars.
- **Repeat the bars before** puts a [simile sign](#simile-signs) in the bar.
- **Marks** puts a navigation mark on the bar: **Segno**, **Segno Segno**, **Coda**,
  **Double Coda** (drawn at the start of the bar) or **Fine** (at its end).
- **Jump at the bar's end** chooses what happens after the bar: *D.C.* (back to the start),
  *D.S.* (back to the Segno), *D.S.S.* (back to the Segno Segno), each also *al Fine* (stop at
  the Fine) and *al Coda* or *al Double Coda*; and **To Coda** or **To Double Coda**, the place
  where the music leaves for the Coda.

Each change is one undo step.

## How it is played

Taktloft plays the song as written ([Play a song](/getting-started/play/)):

- A repeat is played as many times as **Played (times)** says; on each pass the endings for
  that pass are played and the others skipped.
- *D.C.* and *D.S.* jump back once. After the jump, repeats are played once, with their last
  ending.
- **To Coda** is only taken after a jump *al Coda*; the first time through it is ignored.
- *al Fine* stops at the bar with **Fine**.

For example, a song with a Segno in bar 2, **To Coda** after bar 4, *D.S. al Coda* after bar 6
and the Coda in bar 8 plays bars 1–6, then 2–4, then from bar 8 to the end.

## Simile signs

A simile sign (𝄎, 𝄏) stands in a bar instead of notes and says: play what came before again.
Under **Repeat the bars before** in the **Bar** tab, press

- the **single sign** to repeat the bar before, or
- the **double sign** to repeat the two bars before. It stands on the bar line between two bars:
  the cursor's and the next one.

The sign takes the place of the notes in the bar, in the staff the cursor is in; the other staves
keep theirs. With bars selected, all of them get it. Press the button again to take the sign away:
the bar is then empty (**Undo** brings the notes back). Notes typed into the bar also end the sign.

Several signs in a row all play the last bar that is written out. Change that bar, and they
change with it. Copying a bar with a sign copies the notes it plays.

A bar in which the track has [its own meter](/how-to/polymeter/) can't have a sign.

Signs come along from Guitar Pro 7 and 8, MuseScore and MusicXML files, and go to Guitar Pro and
MusicXML files. MIDI files get the notes. MuseScore's sign for four bars is written out as notes.
