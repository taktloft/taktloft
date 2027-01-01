---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Enter drums
description: Write a beat by clicking in the drum grid, with letters or with drum numbers.
---

Write drums in the **drum grid**: one **lane** (a row) per drum, one tile per step. Click a
tile and you have a hit.

## Write your first beat

1. If the song has no drums yet, [add a track](/how-to/add-a-track/) and choose *Drums*.
2. Open the **Drum grid** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd>).
3. In the **Kick** lane, click the tiles on beats 1 and 3. Each hit shows as a diamond.
4. In the **Snare** lane, click beats 2 and 4.
5. Click **Paint** (<kbd>P</kbd>) and drag across the **Hi-hat** lane. You get a hit on every line
   you cross.
6. Press <kbd>Space</kbd> to listen.

Click a hit to remove it, or press <kbd>Ctrl</kbd>+<kbd>Z</kbd>.

To repeat the beat in the next bars, see
[Copy and change drum patterns](/how-to/edit-drum-patterns/).

## Choose what the mouse does

| Mode | Click | Drag |
| --- | --- | --- |
| **Select** (<kbd>V</kbd>) | moves the cursor | selects tiles |
| **Single** (<kbd>N</kbd>) | sets or removes a hit | selects tiles |
| **Paint** (<kbd>P</kbd>) | sets or removes a hit | sets many hits, or removes them if you start on a hit |

To use a mode only for a moment, hold its key.

## Accents, ghost notes and loudness

- **Accent:** hold <kbd>Shift</kbd> and click. Do it again for a normal hit.
- **Ghost note** (a very soft hit): hold <kbd>Alt</kbd> and click. If your Linux desktop uses
  <kbd>Alt</kbd>+click itself, press <kbd>Alt</kbd>+<kbd>Enter</kbd>.
- **New hits:** choose their **velocity** (how hard the drum is hit) with the buttons **ppp**, very
  soft, to **fff**, very loud.
- **Existing hits:** in **Single** or **Select**, hold <kbd>Alt</kbd> and drag the hit up or down.

The larger the diamond, the louder the hit.

## Finer steps and triplets

**Resolution** sets how long a step is. **Auto** follows the zoom: zoom in with
<kbd>Ctrl</kbd>+wheel for finer steps. Your notes stay as they are when you change it.

If you are zoomed far out, one tile can hold several hits. A click removes them all, so zoom in first.

### Triplet beats

1. Click the number of a beat at the top of the grid. The beat is selected.
2. Press <kbd>T</kbd>, or click **Triplet** and choose **Eighth triplets (3)**. The beat has three
   tiles.
3. Set a hit in the beat. Without one, the triplet is gone the next time you open the song.

Press <kbd>T</kbd> again to go back. Hits between the beats move to the nearest tile.

- For six tiles in a beat, click **Triplet** and choose **16th triplets (6)**.
- For a whole song in triplets, such as a shuffle, set **Resolution** to **1/8t** or **1/16t**.
- Triplet beats work in bars counted in quarters, such as 4/4, but not in 6/8 or 12/8.

## Enter drums with the keyboard

Move between the tiles with the arrow keys. A letter sets or removes a hit at that place, whatever
lane you are in:

| Key | Drum | Key | Drum |
| --- | --- | --- | --- |
| <kbd>K</kbd> | kick | <kbd>U</kbd> | high tom |
| <kbd>S</kbd> | snare | <kbd>I</kbd> | mid tom |
| <kbd>H</kbd> | closed hi-hat | <kbd>O</kbd> | floor tom |
| <kbd>J</kbd> | open hi-hat | <kbd>C</kbd> | crash |
| <kbd>R</kbd> | ride | | |

- Add <kbd>Shift</kbd> for an accent or <kbd>Alt</kbd> for a ghost note.
- <kbd>Enter</kbd> sets or removes a hit in the lane you are in.
- <kbd>1</kbd> to <kbd>8</kbd> set the velocity, from ppp to fff. <kbd>Page up</kbd> and
  <kbd>Page down</kbd> change it by one level.
- <kbd>Ctrl</kbd>+<kbd>←</kbd> <kbd>→</kbd> move by a bar.
- <kbd>Esc</kbd> goes back to the score.

## Type drum numbers in the score

You can also write drums in the score. Every drum has a number from **General MIDI**, a standard
list of sounds: 36 is the kick, 38 the snare, 42 the closed hi-hat. The grid shows the number beside
each name.

Put the cursor on the drum staff and type both digits quickly: <kbd>3</kbd> <kbd>6</kbd> is a kick.
If the drum kit doesn't have the number, a message says so. All other keys work as in
[tab](/how-to/enter-tab/).

## How the notes look in the score

- A hit lasts until the next one, so the score isn't full of rests.
- Hands and feet are written separately: stems up for the hands, stems down for the feet.
- Notes in quintuplets and other rare tuplets don't show in the grid. The grid tells you how many
  there are. Edit them in the score.

## Choose the sound of the drums

The menu beside the track name at the top left chooses what plays the drums: **Taktloft Rock
Kit**, the **SoundFont** or a [drum plugin](/how-to/choose-a-sound/). The SoundFont is a collection of
sampled instruments that comes with Taktloft.

To set the volume of single drums, see
[Mix single drums](/how-to/buses-and-sends/#mix-single-drums).

If the song has several drum tracks, a second menu chooses the track. The cursor moves there too.

Next: [copy and change drum patterns](/how-to/edit-drum-patterns/) or
[arrange the lanes of the grid](/how-to/drum-grid-lanes/).
