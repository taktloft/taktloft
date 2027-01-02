---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Paste special
description: Paste only the rhythm or the effects, repeat a copy, paste into several tracks, and keep the pitch on another instrument.
---

**Paste special** gives you more choice than <kbd>Ctrl</kbd>+<kbd>V</kbd>.

1. [Copy](/how-to/copy-and-paste/) some notes and put the cursor where they should go.
2. On the **Note** tab of the **Edit** panel (<kbd>F2</kbd>), click **▾** beside the paste buttons and choose
   **Paste special…** (<kbd>Ctrl</kbd>+<kbd>B</kbd>).
3. Make your choices and click **Paste** (<kbd>Enter</kbd>).

The window keeps your choices until you close Taktloft. **Mode** is one of the three
[paste modes](/how-to/copy-and-paste/#paste-modes).

## Paste only a part of the notes

Under **What to paste**, choose what the copy gives to the notes that are there:

| Option | What changes | What stays |
|---|---|---|
| **Rhythm only** | Note values and rests | Your notes, in their order |
| **Pitches and frets only** | The notes | Your rhythm, effects and dynamics |
| **Effects and articulations only** | Palm mutes, bends, slides, strokes and so on | Your notes, rhythm and dynamics |
| **Dynamics only** | How loud the notes are | Everything else |

The change reaches as far as the copy is long. For a longer passage, [repeat the copy](#repeat-the-copy).

- **Different number of notes:** with **Rhythm only**, your notes start again from the first if the copy has
  more notes. With **Pitches and frets only**, the copied notes start again if your passage
  has more notes.
- **Different rhythm:** effects and dynamics reach only the notes that start at the same moment as a copied
  note.

**Mode** works only with **Everything**.

## Repeat the copy

- **Paste it this many times** puts copies one after the other.
- **Or fill this many bars** repeats the copy until the bars are full. The last copy is cut off if it
  doesn't fit.

## Paste into several tracks

Check the tracks under **Paste into these tracks**. If you copied one track, every checked track gets the
copy. If you copied several, they go to the checked tracks in order.

## Choose the drums

If you copied drums, the window lists the **Drum pieces** in the copy.

- To leave a drum out, uncheck it. With **Overwrite**, the track keeps its own notes for that drum.
- To turn a drum into another one, choose it beside the arrow. You can turn a closed hi-hat into a ride,
  for example.

## Keep the pitch on another instrument

Under **Between different tunings and instruments**, choose what stays the same:

- **Keep the frets:** the numbers stay, so the notes sound different in another tuning.
- **Keep the pitch:** the notes sound the same, and Taktloft finds frets for them. A note that the
  instrument can't play moves by an octave or more.

With **Move by octaves** you can put a guitar riff one octave lower on a bass, for example. It works with
**Keep the pitch**.
