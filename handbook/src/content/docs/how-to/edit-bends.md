---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Edit bends
description: Shape a bend or the whammy bar point by point in the bend editor.
---

The <kbd>B</kbd> key and the **Bend** list in the Edit panel's Note tab give a note one of the common bends. For
any other shape, a bend that goes up, comes back and goes up again, a slow quarter-tone bend at
the end of a long note, use the **bend editor**. It works like Guitar Pro's Bend window.

## Open the editor

Put the cursor on a note, or select several notes, then:

- press <kbd>Shift</kbd>+<kbd>B</kbd>, or
- click **Edit bend…** beside the **Bend** list in the **Details** of the Edit panel's Note tab.

The editor opens with the note's bend; a note without one starts with a plain bend of one
whole tone. If the selected notes have different bends, the editor says so, and **Apply** gives
all of them the one you make.

## The graph

The curve shows how far the string is bent while the note sounds:

- **Across:** the note's length from its start (0) to its end (1), in twelfths. Points snap to
  the twelfths.
- **Up:** the pitch in quarter tones, from 0 (not bent) to 3 tones: ¼, ½, ¾, **full** (a whole
  tone), 1¼, 1½ and so on, the labels the score writes over the bend arrow.

A curve has 2 to 4 points, as in Guitar Pro (a start, up to two points in the middle, an end).
Before its first point the note holds the first point's pitch, after its last point it holds the
last one (the dashed line).

- **Add a point:** click an empty spot in the graph (while there are fewer than 4).
- **Move a point:** drag it. A point stays between its neighbours.
- **Remove a point:** double-click it (a curve keeps at least 2).

The selected point is filled. Below the graph, **Time** and **Pitch** show its values and change
them from a list; **Add point** and **Remove point** do the same as the mouse.

## Presets

The buttons on top replace the curve with a common shape: *Bend*, *Bend and release*, *Bend,
release, bend*, *Pre-bend* (struck already bent), *Pre-bend and bend* (struck bent, then further
up), *Pre-bend and release* and *Release*. **Size of the preset (tones)** sets how far they go,
¼ to 3 tones; changing it also scales the curve you have.

## Apply or cancel

**Apply** writes the curve to the note, or to every selected note, as one step:
<kbd>Ctrl</kbd>+<kbd>Z</kbd> takes it back. **Cancel**, <kbd>Esc</kbd> or a click outside the
editor closes it and changes nothing. **No bend** removes the bend.

The score draws the new bend as arrows with their labels (a curve that goes up, down and up
again gets three arrows), and the song plays it as drawn
([Techniques you hear](/getting-started/play/#techniques-you-hear)).

## With the keyboard

The graph has the focus when the editor opens.

| Key | What it does |
|---|---|
| <kbd>↑</kbd> <kbd>↓</kbd> | Selected point a quarter tone higher or lower |
| <kbd>←</kbd> <kbd>→</kbd> | Selected point a twelfth earlier or later |
| <kbd>Page Up</kbd> <kbd>Page Down</kbd> | Select the point before or after |
| <kbd>+</kbd> or <kbd>Insert</kbd> | Add a point between the selected one and the next |
| <kbd>Delete</kbd> | Remove the selected point |
| <kbd>Enter</kbd> | Apply |
| <kbd>Esc</kbd> | Cancel |
| <kbd>Tab</kbd> | Next button or list (stays in the editor) |

## The whammy bar

The whammy bar belongs to a beat and moves all its notes. **Edit whammy bar…** in the
folded **Whammy bar** row of the Note tab opens the same editor for it. Its graph goes from 3 tones down to
one tone up, and its presets are *Dive*, *Dip*, *Hold* and *Release*.
