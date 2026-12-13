---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: The Edit panel
description: The panel on the left with everything about the note, the bar, the track and the song.
sidebar:
  order: 5
---

The **Edit** panel (**View** menu, or <kbd>F6</kbd>) is on the left of the score. It has
everything you can set: what the selected notes have, the bar's signatures and repeats, the
track's sound and tuning, and the song's information. It used to be two panels, the edit
palette and the inspector; now there is one place for each setting.

## The four tabs

The tabs at the top split the panel by level. They stay in view when you scroll down a long
tab, so you can always see (and switch) what you are editing:

| Tab | What it shows | Key |
|---|---|---|
| **Note** | The note values, voice, strum, dynamic and techniques of the selected notes, and their details | <kbd>Shift</kbd>+<kbd>F1</kbd> |
| **Bar** | Inserting, deleting and duplicating bars, the time and key signature, tempo, section, repeats and jumps | <kbd>Shift</kbd>+<kbd>F2</kbd> |
| **Track** | The chosen track's name, colour, level, sound, effects, notation and tuning | <kbd>Shift</kbd>+<kbd>F3</kbd> |
| **Song** | The song's information, its stylesheet, its tracks, adding a track, the master effects | <kbd>Shift</kbd>+<kbd>F4</kbd> |

These keys show the tab and leave the focus where it is, so you can keep typing in the score.
<kbd>F2</kbd> shows the **Note** tab and puts the focus in it; press it again there to hide the
panel. In the tabs themselves, <kbd>←</kbd> and <kbd>→</kbd> switch.

**The tab follows the cursor.** Click a note and the panel shows the **Note** tab; select whole
bars and it shows the **Bar** tab. As long as the cursor stays on the same level, the tab stays
where you put it: you can keep the **Track** tab open while you move from note to note.

Under the tabs a line says where you are: *Guitar 1 › Bar 3 › Voice 1*, or for a selection
*Bars 3–5 · 18 beats · 40 notes*.

## The Note tab

The Note tab is made of groups of tiles. A tile shows **what the selected notes have** in the
primary colour (its button looks pressed): the note value of the beat, its voice, its dynamic,
every technique it has. When only some of the selected notes have something, its tile has a
**dashed outline** (*mixed*); a click gives it to all of them, a second click takes it from all.
At the end slot of a bar the tab shows the ghost rest there: its note value is the one the next
beat gets ([enter tab](/how-to/enter-tab/#move-the-cursor)).

From top to bottom:

- **Actions:** **+ Beat** and **− Beat** (insert a beat before the cursor, delete the beat),
  copy, cut and paste; **▾** shows the other ways to paste (insert, merge, paste special). Undo
  and redo are in the toolbar.
- **Note values:** whole to 64th, then dot, double dot, triplet, 5 and 7 tuplets, rest and tie.
  **−** and **+** beside the heading make the note shorter or longer.
- **Voice** 1 to 4, and **Strum**: pick stroke, strum (brush) or arpeggio, each down or up,
  drawn in the score ([Strokes](/how-to/enter-tab/#strokes)).
- **Dynamics:** *ppp* to *fff*, drawn in the score where they change, and **Crescendo** and
  **Decrescendo** hairpins over the selected beats
  ([Dynamics](/how-to/enter-tab/#dynamics),
  [Crescendo and decrescendo](/how-to/enter-tab/#crescendo-and-decrescendo)).
- **Technique:** palm mute, let ring, dead note, ghost note, hammer-on or pull-off, slide, bend,
  vibrato, accent, harmonic and tremolo picking. **More…** opens the rest in place: tapping,
  staccato, tenuto, heavy accent, artificial and pinch harmonic, legato slide, pre-bend,
  release, whammy bar dive and dip. **Less…** closes them again; Taktloft remembers which.
- **Pitch:** move the notes a string up or down, a semitone or an octave
  ([Move notes and transpose](/how-to/enter-tab/#move-and-transpose-notes)).
- **Details:** what belongs to a technique the note has, shown only when it matters: the kind of
  a slide (*Shift* or *Legato*), of an accent (*Accent* or *Heavy*) and of a harmonic (*natural*,
  *artificial*, *pinch*), and the bend (below). Then three folded rows, each with its value on the
  right: **Whammy bar**, **Chord** and **Lyrics**. Click one to open it.

Every tile also has a key in the score (hover over a tile to see it), so once you know them you
rarely need the panel.

### Bends and the whammy bar

The **Bend** list sets a bend with one choice: *Bend* (up and held), *Bend and release* (up,
held, back down), *Pre-bend* (struck already bent), *Pre-bend and release* (struck bent, held,
then let down) and *Release* (struck bent and let down at once). A second list, **Bend size
(tones)**, sets how far: ¼, ½, 1, 1½, 2 or 3 tones. The list shows the preset the note has; a
curve that matches none of them, for example one from a Guitar Pro file, reads *Custom*, and
keeps its shape until you choose another preset. *None* removes the bend. The **Bend** tile (and
the <kbd>B</kbd> key) still sets a bend of one whole tone, and leaves a bend that is there alone.
**Edit bend…** (or <kbd>Shift</kbd>+<kbd>B</kbd>) opens the [bend editor](/how-to/edit-bends/),
where you shape the curve point by point.

The folded **Whammy bar** row has the same for the whammy bar, which belongs to the whole beat
and moves all its notes: *Dive* (down and held at the end), *Dip* (down and back up), *Hold*
(held down) and *Release* (from down back to rest), with a size from ½ to 2½ tones. **Edit
whammy bar…** opens the same editor for the beat's whammy bar. Both are drawn in the score and
played ([Techniques you hear](/getting-started/play/#techniques-you-hear)).

### Chord and lyrics

**Chord** chooses the chord written above the beat from the track's chords, names a new one from
the beat's notes, and edits it: name, first fret, a fret per string and whether the diagram is
shown ([Chord diagrams](/how-to/chord-diagrams/)). **Lyrics** has the line (1 to 5), the beat's
syllable on it, and a box to paste a text and spread it over the notes from here
([Lyrics](/how-to/lyrics/)).

## The Bar tab

- **Actions:** **Insert** a bar before the cursor's, **Delete** it, **Dupl.** (duplicate the
  bar or the selected bars).
- The bar's **time signature** (two fields, and **Presets** with the common ones), **key
  signature** and minor, and **A change reaches**: up to the next change of it, or only this bar.
- **Tempo** (× removes a tempo change at the bar) and **Tempo text**, written before the
  [tempo mark](/how-to/automation/#tempo-marks-in-the-score) ("Allegro"); **section** name and
  letter (an empty name and letter remove the section).
- **Repeats and endings**, navigation marks and jumps ([Repeats, endings and
  jumps](/how-to/repeats-and-jumps/)), double bar and **triplet feel**.
- Folded: **Groove**, the swing and groove template of the section the bar belongs to: a box to
  switch it on, the grid (eighths or sixteenths), the swing (a slider and a number, 50 to 75 %),
  the template and its amount. A groove replaces the triplet feel of the section's bars when the
  song plays, and the bar's fields say so ([Swing and grooves](/how-to/swing-and-grooves/)).
- Folded: **Meter of this track**, an own time signature for the track over some bars
  ([Different meters per track](/how-to/polymeter/)).

## The Track tab

The tab is about the chosen track; hover over it to see its name. Choose a track by clicking it
in the **Song** tab's list, its name at the left of the score
([Track names](/getting-started/views/#track-names)) or its name tape in the
[mixer](/getting-started/play/#mix-the-tracks). Without a choice, it shows the track of the
cursor. Its sections fold open or closed (click a section's name, or press <kbd>Enter</kbd> on
it); Taktloft remembers which ones are open.

- **Track:** the track's name, short name and colour, **Change instrument…** (another
  instrument and sound for the track, its notes stay: [Change the instrument of a
  track](/how-to/add-a-track/#change-the-instrument-of-a-track)) and a button to remove the
  track (undo brings it back). The instrument is shown.
- **Level and pan:** a fader, a pan knob, mute and solo for the track, the same controls as on
  its mixer strip.
- **Sound:** what the track plays on: Taktloft DI (guitars and basses), the Taktloft Rock Kit
  (drums), the SoundFont (with its variation or drum kit) or an instrument plugin with its own window ([Choose a sound for a track](/how-to/choose-a-sound/)).
- **Effects (inserts):** the track's plugins.
- **Notation** (not for drums): whether the track shows **Standard notation**, **Tab** or both
  (standard notation above the tab); the last one ticked can't be unticked. Every instrument but
  the drums has strings and tab ([Strings and tab for every
  instrument](/how-to/add-a-track/#strings-and-tab-for-every-instrument)); only a track from a
  file can come without them, and then shows standard notation only. For any instrument but a
  guitar or a bass, also **Staves**: **Single staff** or **Grand staff**. Grand staff adds a
  second, empty staff with a bass clef below the first, on bass strings, joined to it by a brace
  and by the bar lines (move notes between the two with
  <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>↑</kbd> and <kbd>↓</kbd>:
  [Move notes to the other staff](/how-to/enter-tab/#move-notes-to-the-other-staff)); Single
  staff moves the second staff's notes onto the first and removes it; on strings, they keep
  their pitch and get the first staff's strings (moved by octaves where they can't reach). Each
  change is one undo step. Bar by bar, the second staff's notes join the first staff's beats
  when both have the same rhythm, else they get a voice of their own; if a bar has no voice
  left, Taktloft says which bar and changes nothing. Guitar Pro files bring each track's choice.
- **Tuning** (every track with strings; of a grand staff, the upper staff's): the pitch of every string with buttons for a semitone up or
  down, add or remove the highest string, and the capo. Choose whether the notes keep their
  **frets** or their **pitches** (they are fingered again; if a note can't be played on the new
  tuning, nothing changes). Notes on a removed string are deleted.

## The Song tab

- **Information:** the song's title, subtitle, artist, album, copyright and who tabbed it. Edit
  a field and press <kbd>Enter</kbd> or leave it; each change is one undo step. Below them,
  **Humanize** sets how much the players of the guitar and bass tracks on Taktloft DI vary,
  from 100 % (the default) down to 0 % (every note exactly on the beat, every stroke alike); see
  [Choose a sound](/how-to/choose-a-sound/). The song's file keeps it.
- **Stylesheet** (folded): paper, margins, staff size, header and footer, and the notation
  switches, with your own default ([The stylesheet](/how-to/stylesheet/)).
- **Tracks:** the list of tracks. Click a track to show only that track; <kbd>Ctrl</kbd>+click
  and <kbd>Shift</kbd>+click add more. See [Choose which tracks to
  show](/getting-started/first-song/#choose-which-tracks-to-show). The track you click is also
  the one the **Track** tab shows.
- **Add track…:** opens a dialog to add a track of any General MIDI instrument or drum kit,
  with the SoundFont's variation and, for guitars and basses, the amp's preset ([Add a
  track](/how-to/add-a-track/)).
- **Master effects:** the plugins on the master ([Add plugins](/getting-started/play/#add-plugins-effects)).

## With the keyboard

Each group of tiles is one stop for <kbd>Tab</kbd>: <kbd>Tab</kbd> and
<kbd>Shift</kbd>+<kbd>Tab</kbd> go from group to group, the arrow keys (and <kbd>Home</kbd>,
<kbd>End</kbd>) move between the tiles of a group, and <kbd>Enter</kbd> presses one
(<kbd>Space</kbd> plays the song, as everywhere). Screen readers hear a pressed tile as "pressed" and a mixed one as "mixed".
<kbd>Esc</kbd> returns to the score. Like any panel, the Edit panel can be
[moved, tabbed, floated or opened in its own window](/getting-started/panels/).

In the [focus layout](/getting-started/panels/#the-focus-layout) the floating edit bar has the
common tiles; its **More…** opens the Note tab over the score, and <kbd>Esc</kbd> closes it.
