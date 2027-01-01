---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: "Automation: volume, pan and tempo over time"
description: "Fade a track in, swing the pan, slow down at the end: draw volume, pan and tempo as curves along the song."
---

**Automation** changes a setting while the song plays: a guitar that fades in over four bars,
a keyboard that sweeps from left to right, a ritardando at the end. You draw it as a curve in
the **Automation panel**, a lane per setting. Guitar Pro files that already contain such
changes bring them along as lanes ([coming from Guitar Pro](/coming-from-guitar-pro/)).

## Open the panel

Press <kbd>F4</kbd> or <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>A</kbd>, or choose **Automation** in the **View** menu. It is tabbed with the mixer
along the bottom ([the panels](/getting-started/panels/)). Along the top of it the bars of the
song are numbered, with the section names above; the bar with the cursor is outlined and,
while the song plays, a line marks the bar that sounds. The panel has its own timeline and its
own zoom: use the **+** and **−** buttons or <kbd>Ctrl</kbd>+mouse wheel. It scrolls to follow the
cursor. The mouse wheel scrolls it sideways over the bars and up and down over the lane names
(<kbd>Shift</kbd> inverts it). (Its bars are not lined up with the columns of the score.)

## Draw over the score

Press <kbd>Shift</kbd>+<kbd>A</kbd> in the score to dim the notes and show automation over the bars.
Choose volume or pan from the track menu. To add a VST3 parameter, open the parameter
chooser, expand an insert, select its parameter and add it to the track menu.

Choose a grid and turn on snapping to place points on subdivisions of the beat.
Draw a ramp, an S-curve or a repeating wave. Right-click a point to enter its value.
Pan is centred on the middle line. Volume runs from silence to +10 dB, with a guide
at 0 dB. A switch such as a low cut jumps between 0 and 1.

Press <kbd>Shift</kbd>+<kbd>A</kbd> again to return to the notes. The separate Automation panel below
has its own zoom and timeline.

## The lanes

The panel shows a lane only when it has something to show:

- **Tempo**, when the song has a tempo.
- **Master volume**, the volume of the whole song.
- **Volume** and **Pan** of each track.

Choose **Lane** → **Add lane…** and pick a lane to show it; it appears empty. The lane is only
stored with the song once it has a point. The **×** at the left end of a lane removes it with
its points (and undo brings it back).

A volume lane is in decibels (−60 is silent, +6 is the most) and is **added** to the track's
fader in the mixer: 0 dB in the lane means "as the fader says", so the fader stays your overall
trim. A pan lane (−100 left … 100 right) **replaces** the fader's pan while the song plays. Before
a lane's first point and after its last the value holds.

## Draw points

- **Click empty space** in a lane to add a point. It snaps to the grid you chose under **Snap
  to** (bar, beat, 1/8, 1/16, or off); hold <kbd>Shift</kbd> to place it freely.
- **Drag** a point to move it in time and in value. The value and bar show while you drag; the
  change is written when you let go, so it is one undo step. Hold <kbd>Ctrl</kbd> or <kbd>Alt</kbd>
  for fine steps in value; hold <kbd>Shift</kbd> to ignore the grid. Select several points with
  <kbd>Ctrl</kbd>+click or <kbd>Shift</kbd>+click and they move together.
- <kbd>Delete</kbd> or <kbd>Backspace</kbd> removes the selected points.
- To type numbers instead, select a point: its value, bar and beat appear in the toolbar.
  Double-click a point to jump to the value field.

Every change is one undo step: <kbd>Ctrl</kbd>+<kbd>Z</kbd> works in the panel too.

## The curve between points

Each point has a **shape**: the curve **from this point to the next**. Select a point and
choose the shape in the toolbar, or right-click the point:

| Shape | What it does |
|---|---|
| **Step** | Holds the value, then jumps at the next point. |
| **Linear** | A straight line. For volume this is an even fade: the same number of decibels per second. |
| **Exponential** | Slow at first, fast at the end. |
| **S-curve** | Smooth at both ends. |

The last point's shape does nothing. If two points sit at the same place, the value jumps there.

## The tempo lane

The tempo lane shows the song's tempo changes and uses only **Step** (the tempo changes at the
next point) and **Linear** (a gradual change, **accelerando** or **ritardando**, up to the next
point). Click to add a tempo change; the BPM field is the tempo in beats per minute. The first
tempo change, at the start of the song, can change its value but not its place. Tempo points can be
selected and edited together like those of the other lanes (see below). It is the same tempo you can type in the [Edit panel's Bar tab](/getting-started/inspector/#the-bar-tab)
for a bar, which only reaches the start of a bar; the lane also reaches into a bar.

## Tempo marks in the score

Every tempo change is written above the system at its bar or beat: the beat
as a note and how many per minute (♩ = 120, ♩. = 80 for dotted quarters), after the tempo's
text if it has one ("Moderate ♩ = 120"). A gradual change says **accel.** when the next tempo
is faster and **rit.** when it is slower.

The text is the second field after **Tempo** in the [Edit panel's Bar tab](/getting-started/inspector/#the-bar-tab):
it belongs to the tempo change at the start of the cursor's bar, and typing a text at a bar
without one starts a tempo change there, at the tempo in force. Guitar Pro files bring their
tempo texts along (Guitar Pro 5 to 8). **Tempo** in
[Page and style](/how-to/stylesheet/#notation) hides the marks.

## Select several points

In every lane, including the tempo lane, <kbd>Shift</kbd>+click or <kbd>Ctrl</kbd>+click adds a
point to the selection or takes it out. Dragging one of the selected points moves them all, in
time and value; the arrow keys and the shape buttons work on all of them and <kbd>Delete</kbd>
removes them all. A move or a delete of several points is one undo step. In the tempo lane the
first tempo change stays at the start of the song when the selection moves, and the song keeps at
least one tempo change.

## With the keyboard

Press <kbd>Tab</kbd> to move from point to point, and from lane to lane. On a point,
<kbd>←</kbd> and <kbd>→</kbd> move it by one grid step, <kbd>↑</kbd> and <kbd>↓</kbd> change the value
by a step (with <kbd>Ctrl</kbd> by a fine step), <kbd>Delete</kbd> removes it. On a lane (not on a
point), <kbd>Enter</kbd> adds a point at the cursor's bar. <kbd>Esc</kbd> returns to the score.

## Copy, paste and arrange

Automation travels with the music. Copying **whole bars** takes the points inside them along:
those of the copied tracks and of the master volume. Pasting writes them into the lanes of the
tracks you paste into: **overwrite** replaces the points in the pasted bars (only in the lanes
the copy has points for), **insert** adds them and moves the points after them along with their
bars, **merge** keeps what is there and adds. Copying part of a bar takes none, nor does a paste
special. [Duplicating a section](/how-to/arrange-sections/) copies its points too, and moving
one moves them. Deleting bars hides the points in them; undo brings them back.

## Good to know

- While the song plays, the volume and pan change about every 20 milliseconds, which sounds
  smooth; a step takes about 10 milliseconds. It is not sample-accurate, which a fader does not
  need.
- The faders and pan knobs in the [mixer](/getting-started/mixer/) follow the
  lanes (marked **A**). A bar that plays twice (a repeat) shows the lane's value at its place,
  which differs from what you hear only in the stretch where a fade runs from one pass into the
  next.
- You can move such a fader or knob at any time, also while the song plays. While you hold the
  fader it shows your trim; when you let go, it shows the lane added to the new trim again. The
  pan knob sets the track's own pan, which counts again once the pan lane is removed. The lane
  itself stays as it is.
- Automating plugin parameters is on the roadmap
  ([#243](https://github.com/taktloft/taktloft/issues/243)).
