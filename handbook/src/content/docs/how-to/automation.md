---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Automation
description: Fade a track in, move it from left to right, or slow the song down, with curves over the bars.
---

**Automation** moves a control for you while the song plays. You draw a curve, and the volume follows it, for
example. A guitar can fade in over four bars that way.

There are two places to draw:

- **Over the score** you see the notes and the curve together. Use it for volume, pan and the settings of
  **plugins** (extra instruments and effects you install yourself).
- **In the Automation panel** you can also change the tempo and the volume of the whole song, and type exact
  values.

## Fade a track in

1. Press <kbd>Shift</kbd>+<kbd>A</kbd>. The notes turn grey, and each track shows its volume over the bars.
2. At the top, choose **Line** instead of **Pencil**.
3. On the track, drag from the bottom of the first bar up to the dashed line, a few bars later.
4. Press <kbd>Shift</kbd>+<kbd>A</kbd> again to go back to the notes.
5. Press <kbd>Space</kbd> to listen.

The dashed line is 0 dB, and the bottom is silence. To take the curve back, press
<kbd>Ctrl</kbd>+<kbd>Z</kbd>.

## Draw over the score

- **Tools:** the **Pencil** draws freely. **Line**, **Step**, **Exp**, **Log** and **S-Curve** connect two points. **Sine**,
  **Saw**, **Triangle** and **Square** make waves, and **Erase** removes points.
- **Grid:** while **Snap** is on, points go to the grid. Choose the grid in the list beside it.
- **Exact value:** right-click a point and type the value.

Under the name of the track, choose what the curve changes: **Volume fader** or **Pan**. For pan, the
middle line is the centre.

### Change a plugin's setting

1. Open the list under the name of the track and choose **+ Add new …**.
2. Open the plugin and choose the setting.
3. Click **← Add**, then **Done**.

This works with instruments and effects in the VST3 format. If the setting is a switch, the curve jumps between off and
on.

## Use the Automation panel

In the **View** menu, choose **Automation** (<kbd>F4</kbd> or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>A</kbd>). Each
volume, pan or tempo that changes has a **lane**, a row with its curve. The curves of plugins are only over the
score.

1. To add a lane, open **Add lane…** and choose the track and **Volume** or **Pan**. For the whole song, choose
   **Master volume**.
2. Click in the lane to add a point. Drag it to move it.
3. Click a point to select it. You can now type its value, bar and beat at the top of the panel.

The lane for the tempo is always the first. To remove another lane with all its points, click **×**.

| To | Do this |
|---|---|
| Place a point between the grid lines | Hold <kbd>Shift</kbd>, or set **Snap to** to **Off** |
| Change the value in fine steps | Hold <kbd>Alt</kbd> and drag |
| Select several points | <kbd>Ctrl</kbd>+click them |
| Remove the selected points | <kbd>Delete</kbd> |
| Zoom | **+** and **−**, or <kbd>Ctrl</kbd> and the mouse wheel |

With the keyboard, <kbd>Tab</kbd> goes from point to point, and the arrow keys move the point.
<kbd>Enter</kbd> on a lane adds a point at the cursor's bar. <kbd>Esc</kbd> goes back to the score.

### Choose the curve

Right-click a point to choose how the value gets to the next point:

| Curve | What it does |
|---|---|
| **Step** | Stays the same, then jumps |
| **Linear** | Changes evenly. This is the usual fade |
| **Exponential** | Starts slowly and ends fast |
| **S-curve** | Starts and ends gently |

## Change the tempo

1. In the **Tempo** lane, click where the tempo should change.
2. At the top of the panel, type the new tempo under **BPM** (beats per minute).

Then choose how the tempo changes:

- **Jump to the new tempo:** choose **Step** for the point.
- **Slow down or speed up bit by bit:** choose **Linear**. The tempo then moves to the next point.

You can also set the tempo of a bar on the [Bar tab](/getting-started/inspector/#the-bar-tab) of the
**Edit** panel.

### Tempo marks in the score

The score shows each tempo change as a note and a number, such as ♩ = 120. A change bit by bit shows
*accel.* if it gets faster and *rit.* if it gets slower.

To add a word such as *Moderate*, type it beside **Tempo** on the
[Bar tab](/getting-started/inspector/#the-bar-tab). To hide the marks, see
[Page and style](/how-to/stylesheet/#notation).

## Automation and the mixer

A control with a curve has an **A** in the [mixer](/getting-started/mixer/) and moves while the song plays.

- **Volume:** the curve is added to the fader. So you can still make the whole track louder or softer with the
  fader.
- **Pan:** the curve replaces the pan knob. The knob works again when you remove the curve.

## Copy, paste and arrange

When you copy whole bars, their curves come along. This is also true when you move or duplicate a
[section](/how-to/arrange-sections/). If you copy only a part of a bar, or use
[Paste special](/how-to/paste-special/), you get the notes without the curves.

The curves of plugins don't move with the bars. Draw them again at the new place.
