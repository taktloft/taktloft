---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Play a song
description: Start and stop a song, jump to another place, follow the music and repeat a passage.
sidebar:
  order: 3
---

Press <kbd>Space</kbd> to play from the cursor, and press it again to pause. An amber line follows
the music, and the view scrolls along.

## Start and stop

| To | Press | Or click |
| --- | --- | --- |
| Play from the cursor | <kbd>Space</kbd> | **Play** |
| Pause, and go on from there later | <kbd>Space</kbd> | **Pause** |
| Stop, and go back to where you started | <kbd>Ctrl</kbd>+<kbd>Space</kbd> | **Stop** |
| Play from the start of the song | <kbd>Ctrl</kbd>+<kbd>Space</kbd> while stopped | |
| Go to the start of the song | | **Back to the start** |

If you have selected something, Taktloft plays from the first selected beat.

Taktloft plays [repeats, endings and jumps](/how-to/repeats-and-jumps/#how-it-is-played) and tempo
changes as you wrote them. If you edit the song while it plays, you hear the change at once.

## Loop a passage

1. Click the first note of the passage.
2. Hold <kbd>Shift</kbd> and click the last note.
3. Click **Loop** (<kbd>L</kbd>). The selection turns amber.
4. Press <kbd>Space</kbd>. Taktloft repeats the passage until you stop.

Click **Loop** again to play on normally. Without a selection, **Loop** repeats the whole song.

- To change the loop, [drag the handles](/how-to/edit-with-the-mouse/#change-a-selection-with-its-edges)
  at its ends.
- If you click somewhere else, the selection ends and the whole song repeats.
- If you start before the loop, the song plays up to it and then repeats it.

To play slower, count in or use the metronome, see [Practise a passage](/how-to/practise/).

If a long note already rings where you start, you hear the rest of it, quieter the longer it has
been ringing.

## Jump while it plays

Click a note, or a bar in the [track overview](/getting-started/panels/#the-track-overview). The
music goes on from there. **Stop** then takes you back to that place.

To jump to the next bar, press <kbd>Ctrl</kbd>+<kbd>→</kbd>. To go back, press
<kbd>Ctrl</kbd>+<kbd>←</kbd>: once for the start of the bar, again for the bar before.

## Switch track while it plays

Click the name of a track, for example in the mixer. The cursor moves to that track, and the music
plays on. This lets you change the sound of a track while you listen.

## Scroll while it plays

You can look at another place while the song plays. If you scroll away from the amber line, the
view stops following it. Click **Follow playback** at the bottom right of the score
(<kbd>F</kbd>) to go back to the music.

## The time display

The display next to **Play** shows the bar and the time, such as `0:28 / 1:09`. The second number
is the length of the whole song, with all repeats. If the song is stopped, you see the place of the
cursor.

Next: [mix the tracks](/getting-started/mixer/).
