---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The inspector
description: The panel on the right with the song, the chosen track and its settings.
sidebar:
  order: 5
---

The **Inspector** (**View** menu, or <kbd>F6</kbd>) is a panel on the right, made of
**sections** you can fold open or closed (click a section's name, or press <kbd>Enter</kbd> or
<kbd>Space</kbd> on it). Taktloft remembers which ones are open. The sections are in groups:

## Song

- **Information:** the song's title and file name.
- **Tracks:** the list of tracks. Click a track to show only that track; <kbd>Ctrl</kbd>+click
  and <kbd>Shift</kbd>+click add more. See [Choose which tracks to
  show](/getting-started/first-song/#choose-which-tracks-to-show). The track you click is also
  the one the group below shows.
- **Master effects:** the plugins on the master ([Add plugins](/getting-started/play/#add-plugins-effects)).

## Track

The group is named after the chosen track. Choose a track by clicking it in the list, or by
clicking its name tape in the [mixer](/getting-started/play/#mix-the-tracks). Without a choice,
it shows the first track.

- **Track:** the track's name and instrument. Read-only for now.
- **Level and pan:** a fader, a pan knob, mute and solo for the track, the same controls as on
  its mixer strip.
- **Sound:** what the track plays on: Automatic, a built-in sound or an instrument plugin
  with its own window ([Choose a sound for a track](/how-to/choose-a-sound/)).
- **Effects (inserts):** the track's plugins.

## Selection

When you select something in the score, a third group with the details of the selection will
appear here once editing arrives. Tuning and playing style for a track will appear in the Track
group then, too.

<kbd>Esc</kbd> returns to the score. Like any panel, the inspector can be
[moved, tabbed, floated or opened in its own window](/getting-started/panels/).
