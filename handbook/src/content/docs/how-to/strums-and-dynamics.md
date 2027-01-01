---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Strums and dynamics
description: Set pick strokes, strums and arpeggios, and how loud the notes play.
---

Put the cursor on a chord and click a sign in the **Strum** or **Dynamics** group of the
[Edit panel](/getting-started/inspector/#the-note-tab). Click it again to remove a strum. To change
several beats at once, select them first.

## Strokes

| Sign | What it does |
|---|---|
| Down-stroke (<kbd>D</kbd>), up-stroke (<kbd>U</kbd>) | Shows the direction of the pick |
| Strum down, up | Plays the strings of the chord quickly one after another |
| Arpeggio down, up | Rolls the chord slowly |

In the score, the arrow of a down strum points up, because it goes from the low to the high strings.

### Change the speed of a strum

1. Put the cursor on a strum.
2. In the **Note** tab, scroll down and open **Strum**.
3. Drag **Strum length** to make the strum faster or slower. **Natural length** brings back the speed of
   a hand.
4. Optional: Drag **Strum position** to the left to start the strum before the beat.

Double-click a slider to reset it.

## Dynamics

Dynamics set how loud a beat plays, from *ppp*, very soft, to *fff*, very loud. A new
song starts at *mf*, medium loud.

A dynamic changes only the beats you have selected. To make a whole verse soft, select the verse first.
The score shows a sign only where the dynamic changes.

- **Set a dynamic:** click it in the **Dynamics** group.
- **Go one step louder or softer:** press <kbd>Alt</kbd>+<kbd>Page up</kbd> or
  <kbd>Alt</kbd>+<kbd>Page down</kbd>.

## Crescendo and decrescendo

A crescendo gets louder over several beats, a decrescendo gets softer.

1. Set a dynamic on the first beat, such as *p*.
2. Select the notes after the passage and set their dynamic, such as *f*.
3. Select the beats of the passage.
4. Click the crescendo or the decrescendo sign in the **Marks** group. The volume now moves from the
   first dynamic to the second.

If you don't set a second dynamic, the volume changes by one step. Click the sign again to remove it.

On drums, each hit is louder or softer than the one before. An
[instrument plugin](/how-to/choose-a-sound/#instrument-plugins) swells long notes only if it supports
MIDI expression.

To hide the signs in the score, see [Page and style](/how-to/stylesheet/#notation). They still play.
