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

- **Information:** the song's title, subtitle, artist, album, copyright and who tabbed it. Edit
  a field and press <kbd>Enter</kbd> or leave it; each change is one undo step.
- **Tracks:** the list of tracks. Click a track to show only that track; <kbd>Ctrl</kbd>+click
  and <kbd>Shift</kbd>+click add more. See [Choose which tracks to
  show](/getting-started/first-song/#choose-which-tracks-to-show). The track you click is also
  the one the group below shows.
- **Master effects:** the plugins on the master ([Add plugins](/getting-started/play/#add-plugins-effects)).

## Track

The group is named after the chosen track. Choose a track by clicking it in the list, or by
clicking its name tape in the [mixer](/getting-started/play/#mix-the-tracks). Without a choice,
it shows the first track.

- **Track:** the track's name, short name and colour, and a button to remove the track (undo
  brings it back). The instrument is shown.
- **Level and pan:** a fader, a pan knob, mute and solo for the track, the same controls as on
  its mixer strip.
- **Sound:** what the track plays on: Automatic, a built-in sound or an instrument plugin
  with its own window ([Choose a sound for a track](/how-to/choose-a-sound/)).
- **Effects (inserts):** the track's plugins.
- **Tuning** (guitars and basses): the pitch of every string with buttons for a semitone up or
  down, add or remove the highest string, and the capo. Choose whether the notes keep their
  **frets** or their **pitches** (they are fingered again; if a note can't be played on the new
  tuning, nothing changes). Notes on a removed string are deleted.

## Selection

With the cursor in the score, a third group shows the details of the cursor or the selection:

- **Beats:** note value, dots, tuplet, dynamic and rest. Over a selection, a value that differs
  shows as *mixed*; choosing one sets it for all selected beats. At the end of the section,
  **Chord** chooses the chord written above the beat from the track's chords, names a new one
  from the beat's notes, and edits it: name, first fret, a fret per string and whether the
  diagram is shown ([Chord diagrams](/how-to/chord-diagrams/)). **Lyrics** has the line (1 to 5),
  the beat's syllable on it, and a box to paste a text and spread it over the notes from here
  ([Lyrics](/how-to/lyrics/)).
- **Notes:** the effects (palm mute, let ring, dead, ghost, vibrato, hammer-on or pull-off,
  tapped, tied, staccato, tenuto, bend, accent, slide, harmonic), each as a checkbox that can be
  *mixed*.
- **Bar:** at the top **Meter of this track** (an own time signature for the track over some
  bars, [Different meters per track](/how-to/polymeter/)), then time signature, key signature, tempo, section name and letter, repeats and endings,
  navigation marks and jumps ([Repeats, endings and jumps](/how-to/repeats-and-jumps/)), double
  bar and triplet feel of the cursor's bar. A new time or key signature reaches the bars up to the
  next change of it, or only this bar if you choose so. The edit palette has the time and key
  signature and a section button for the same bar.
- **Groove:** the swing and groove template of the section the cursor's bar belongs to: a box to
  switch the groove on, the grid (eighths or sixteenths), the swing (a slider and a number, 50 to
  75 %), the template and its amount. A groove replaces the triplet feel of the section's bars
  when the song plays, and the **Bar** group says so ([Swing and grooves](/how-to/swing-and-grooves/)).

Playing style for a track will appear in the Track group later.

### Bends and the whammy bar

The **Notes** section's **Bend** list sets a bend with one choice: *Bend* (up and held),
*Bend and release* (up, held, back down), *Pre-bend* (struck already bent), *Pre-bend and
release* (struck bent, held, then let down) and *Release* (struck bent and let down at once).
A second list, **Bend size (tones)**, sets how far: ¼, ½, 1, 1½, 2 or 3 tones. The list shows
the preset the note has; a curve that matches none of them, for example one from a Guitar Pro
file, reads *Custom*, and keeps its shape until you choose another preset. *None* removes the
bend. The **Full bend** checkbox (and the <kbd>B</kbd> key in the [palette](/how-to/enter-tab/#the-edit-palette))
still sets a bend of one whole tone, and leaves a bend that is there alone. **Edit bend…**
(or <kbd>Shift</kbd>+<kbd>B</kbd>) opens the [bend editor](/how-to/edit-bends/), where you shape
the curve point by point.

The **Beats** section has the same for the whammy bar, which belongs to the whole beat and
moves all its notes: *Dive* (down and held at the end), *Dip* (down and back up), *Hold* (held
down) and *Release* (from down back to rest), with a size from ½ to 2½ tones. Dives and dips go
down. **Edit whammy bar…** opens the same editor for the beat's whammy bar. Both are drawn in
the score and played ([Techniques you hear](/getting-started/play/#techniques-you-hear)).

<kbd>Esc</kbd> returns to the score. Like any panel, the inspector can be
[moved, tabbed, floated or opened in its own window](/getting-started/panels/).
