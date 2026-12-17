---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Edit bends
description: Give a note a bend or the beat a whammy bar, from a preset or shaped point by point.
---

Press <kbd>B</kbd> to bend the note under the cursor (or every selected note) by a whole tone.
For any other bend, choose a preset in the Edit panel or shape the curve in the bend editor.

## Choose a preset

In the Edit panel's Note tab (<kbd>F2</kbd>), the **Bend** list in the **Details** sets a bend
with one choice:

- *Bend:* up and held.
- *Bend and release:* up, held, back down.
- *Pre-bend:* struck already bent.
- *Pre-bend and release:* struck bent, held, then let down.
- *Release:* struck bent and let down at once.
- *None* removes the bend.

**Bend size (tones)** sets how far: ¼, ½, 1, 1½, 2 or 3 tones. A curve that matches no preset
(from a Guitar Pro file, say) reads *Custom* and keeps its shape until you choose a preset.
<kbd>B</kbd> leaves a bend that is there alone.

## Shape it in the bend editor

Press <kbd>Shift</kbd>+<kbd>B</kbd>, or click **Edit bend…** beside the **Bend** list. The
editor shows the note's bend as a curve (a note without one starts with a whole-tone bend):

- **Across:** the note's length, from its start to its end, in twelfths; points snap to them.
- **Up:** the pitch in quarter tones, from 0 to 3 tones, labelled as the score writes them (¼,
  ½, **full**, 1½ …).

A curve has 2 to 4 points; before the first and after the last the note holds their pitch.

- **Add a point:** click an empty spot.
- **Move a point:** drag it; it stays between its neighbours.
- **Remove a point:** double-click it.

**Time** and **Pitch** below the graph show and change the selected point. The preset buttons on
top replace the curve with a common shape (also *Bend, release, bend* and *Pre-bend and bend*);
**Size of the preset (tones)** scales them and the curve you have.

**Apply** writes the curve to the note, or every selected note, as one undo step. **Cancel**,
<kbd>Esc</kbd> or a click outside changes nothing; **No bend** removes the bend. If the selected
notes have different bends, the editor says so, and **Apply** gives all of them the new one.

The score draws the bend as arrows with their labels, and the song plays it as drawn.

### With the keyboard

| Key | What it does |
|---|---|
| <kbd>↑</kbd> <kbd>↓</kbd> | Selected point a quarter tone higher or lower |
| <kbd>←</kbd> <kbd>→</kbd> | Selected point a twelfth earlier or later |
| <kbd>Page Up</kbd> <kbd>Page Down</kbd> | Select the point before or after |
| <kbd>+</kbd> or <kbd>Insert</kbd> | Add a point after the selected one |
| <kbd>Delete</kbd> | Remove the selected point |
| <kbd>Enter</kbd> | Apply |
| <kbd>Esc</kbd> | Cancel |

## The whammy bar

The whammy bar belongs to the beat and moves all its notes. Open the folded **Whammy bar** row
in the Note tab's details: *Dive* (down and held), *Dip* (down and back up), *Hold* (held down)
and *Release* (from down back to rest), with a size from ½ to 2½ tones. **Edit whammy bar…**
opens the same editor, with a graph from 3 tones down to one tone up.
