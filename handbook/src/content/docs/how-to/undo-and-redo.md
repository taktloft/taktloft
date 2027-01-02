---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Undo and redo
description: Take back the last change, or only an older one, and see where it was.
---

To take back the last change, click the undo arrow in the bar at the top (<kbd>Ctrl</kbd>+<kbd>Z</kbd>). To make it
again, click the redo arrow (<kbd>Ctrl</kbd>+<kbd>Y</kbd> or
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd>).

Taktloft goes to the place of the change, so you can see what happened. A new change empties the list for
redo.

## Undo only an older change

You can take back one change and keep everything you did after it.

1. Hold the undo arrow, or right-click it. A list shows the last 20 changes, the latest first.
2. Click the change.

Some changes build on others. If you changed the same note twice, for example, undoing the first change also takes
back the second. The list tells you before you click: **Also undoes 1 later change**. One
<kbd>Ctrl</kbd>+<kbd>Y</kbd> brings them all back.

The redo arrow has the same list. With the keyboard, press <kbd>↓</kbd> while the arrow has the focus.

## See what was undone

- **In the score,** the notes of the change are selected, so you can go on with them. If the track was hidden, it
  is shown again.
- **In a panel,** a ring marks the control. If you had closed the panel, it opens again.

To read what has changed, open **Settings → General** and switch on **Say what was undone**. A small message then
names the change, with the value before and after. After an undo, its button
**Redo** brings the change back.

## What is one step

- A command or a typed number is one step, for all notes it changed.
- Dragging a fader or a knob is one step, however far you move it.
- Pressing the arrow keys several times on a fader is one step too. On the knobs of the amp, each press is a step.
- In the mixer, every change is a step, such as adding an effect or removing a bus (a channel that several
  tracks share). What you removed comes back
  with all its settings.

Mute and solo aren't steps, so undo leaves them as they are.

Each song has its own steps. They are gone when you close the song.

### Plugins

A **plugin** is a program that runs inside Taktloft, such as a synthesizer. If you turn a knob in its window, undo sets it back. This works only if the plugin tells Taktloft
about the change. Many plugins don't do that when you choose a preset from their own menu.
