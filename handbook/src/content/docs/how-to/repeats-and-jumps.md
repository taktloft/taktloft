---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Write repeats, endings and jumps
description: Repeat bars, write first and second endings, and jump to the Coda or back to the start.
---

## Repeat some bars

1. Put the cursor in the first bar of the part.
2. On the **Bar** tab of the **Edit** panel (<kbd>Shift</kbd>+<kbd>F2</kbd>), under **Repeats**, click
   **Repeat start**, the first button.
3. Put the cursor in the last bar of the part and click **Repeat end**, the second button.
4. Optional: to play the part more than twice, change **Played (times)**. The score then shows the number,
   such as ×3.

## Write first and second endings

An **ending** is a bar that is played only on some of the passes. For a part that ends differently the second
time:

1. Put the cursor in the bar with the first ending, the one with the repeat end, and click **1.** under
   **Repeats**.
2. Put the cursor in the bar after it and click **2.**.

An ending can be several bars long. To use the same ending for more than one pass, click several numbers. The
passes 4 to 8 are under **▾**.

## Jump to another place

The signs are under **Signs and jumps** on the **Bar** tab. **Segno**, **Coda** and **Fine** mark a place, and the
others jump there. More signs are under **▾**.

| Sign | What it does |
|---|---|
| **D.C.** | Jumps back to the start |
| **D.S.** | Jumps back to the **Segno** |
| … **al Fine** | After the jump, the song stops at **Fine** |
| … **al Coda** | After the jump, the song goes on from **To Coda** to the **Coda** |

For a second pair there are **Segno Segno** and **Double Coda**. **D.S.S.** jumps back to the **Segno Segno**. Jumps with
… **al Double Coda** go on from **To Double Coda** to the **Double Coda**.

Each bar can have one jump.

### Example

Put a Segno in bar 2, **To Coda** in bar 4, **D.S. al Coda** in bar 6 and the Coda in bar 8. Taktloft plays bars
1 to 6, then 2 to 4, and then from bar 8 to the end.

## How it is played

[Playback](/getting-started/play/) follows the signs:

- Each jump is taken once.
- After a jump, each repeat is played only once, with its last ending.
- **To Coda** counts only after a jump **al Coda**.

## Simile signs

A **simile sign** (𝄎) stands in a bar instead of notes and means: play the bar before again. To write one:

1. Put the cursor in the bar, or select several bars.
2. On the **Bar** tab, under **Repeats**, click the simile sign. The button beside it repeats the two bars before (𝄏), and
   its sign stands between two bars.

The sign replaces the notes of the bar in this staff. To get the notes back, press <kbd>Ctrl</kbd>+<kbd>Z</kbd> right
after you set the sign.

To remove a sign later, click the button again. The bar is then empty. If you type a note into the bar, the sign goes
away too.

If you change the bar that is repeated, the signs after it play the new notes. If you copy a bar with a sign, you copy
the notes it plays.

A bar with [its own meter](/how-to/polymeter/) can't have a simile sign.

### Simile signs in other programs

Taktloft reads the signs from Guitar Pro 7 and 8, MuseScore and MusicXML files. It writes them to Guitar Pro and
MusicXML files. In a MIDI file, the notes are written out.
