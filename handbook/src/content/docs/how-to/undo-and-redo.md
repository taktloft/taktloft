---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Undo and redo
description: Take changes back, also an older one alone, see where they were, and turn off the message that says what was undone.
---

<kbd>Ctrl</kbd>+<kbd>Z</kbd> takes back the last change, <kbd>Ctrl</kbd>+<kbd>Y</kbd> (or
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd>) makes it again; the arrows in the transport do the
same. Taktloft goes to the place of the change, so you see what happened. **To take back an older
change and keep the later ones, hold the undo button** and pick it from the list.

## Undo one change from the list

Hold the undo or the redo button (or right-click it; with the keyboard: <kbd>↓</kbd> on the button).
A menu lists the last 20 changes with their track and bar, the latest first. Click one, and only that
one is undone or made again, in any order you like.

Some changes build on others: you set a note's fret, and then set it again. Undoing the first takes
the second along. The menu says so before you click, for example **Also undoes 2 later changes**.
Changes that went together come back together with one <kbd>Ctrl</kbd>+<kbd>Y</kbd>.

A new change empties the redo list.

## Where it takes you

- **A change in the score:** the score scrolls to it, if it isn't in view, and the notes are
  selected, as if you had selected them: you can go on with them at once. If the notes
  are gone, the cursor goes to where they were. A hidden track is shown again.
- **A setting:** the panel you changed it in comes up, also if you closed it, with that control in
  focus. A volume or pan is shown on the control you used: beside the track's name, in the track
  overview, in the mixer or in the Edit panel. An effect, or a knob of a plugin, is shown in its channel's list. The Edit
  panel's fields, such as the title or the capo, work alike. What you had selected in the score
  stays selected.

A ring marks the control, and a message beside it says what was undone, with the old and the new
value where there is one. Its button takes you back. The message goes with your next key or click,
or after a few seconds.

**To turn the message off,** switch off **Say what was undone** in **Settings → General**. The ring
and the selection stay.

## What is one step

- Each command and each typed number is one step, for all the notes it changed.
- A drag of a fader or a knob is one step, however far you moved it. So are arrow keys pressed
  one after another; only on the amp's knobs each press is a step.
- Every other change in the mixer is one step: an effect you add, remove, move or bypass, a track's
  sound, a send, an output, a bus. **What you removed comes back as it was:** a plugin at its old
  place with its settings, a bus with its sends and effects.
- A knob you turn in a plugin's own window is one step when you let it go, and the list names it.
  Undo sets it back in the plugin, and the plugin's other knobs stay. Changes the plugin doesn't
  report to Taktloft aren't steps: in many plugins that is a preset chosen from the plugin's own menu.
- Each song has a history of its own. It goes when you close the song; the place of a change in a
  panel is known until you close the window.

Mute and solo aren't steps: undo leaves them as they are.
