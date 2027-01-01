---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Copy and paste
description: Copy, move and repeat notes and bars, on one track or for the whole band.
---

1. Double-click a beat to select its bar.
2. Press <kbd>Ctrl</kbd>+<kbd>C</kbd> to copy it.
3. Click the beat where the copy should start.
4. Press <kbd>Ctrl</kbd>+<kbd>V</kbd>. The copy replaces the notes that are there.

The same commands are buttons on the **Note** tab of the **Edit** panel (<kbd>F6</kbd>).
To take a paste back, press <kbd>Ctrl</kbd>+<kbd>Z</kbd>.

## Select

With the mouse:

- **One bar:** double-click a beat.
- **More beats or tracks:** drag over them, or click the first and <kbd>Shift</kbd>+click the last.
- **Single notes:** hold <kbd>Alt</kbd> and drag over them
  ([Select single notes](/how-to/edit-with-the-mouse/#select-single-notes)).

With the keyboard:

| Keys | What they select |
|---|---|
| <kbd>Shift</kbd>+<kbd>←</kbd> <kbd>→</kbd> | One more beat |
| <kbd>Shift</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> | The staff above or below as well |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>→</kbd> | Up to the end of the bar, then one more bar each time |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>←</kbd> | Back to the start of the bar, then one more bar each time |
| <kbd>Ctrl</kbd>+<kbd>A</kbd> | The whole song |
| <kbd>Esc</kbd> | Nothing |

## Copy, cut and paste

| Keys | What they do |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>C</kbd> | Copy the selection |
| <kbd>Ctrl</kbd>+<kbd>X</kbd> | Cut the selection. Rests take its place |
| <kbd>Ctrl</kbd>+<kbd>V</kbd> | Paste at the cursor |

- **Several tracks:** the first copied track goes to the track with the cursor, the others to the tracks
  below it.
- **Another tuning:** the frets stay the same, so the notes may sound different. To keep the pitch, use
  [Paste special](/how-to/paste-special/#keep-the-pitch-on-another-instrument).
- **Fewer strings:** notes on a string that the track doesn't have are left out. A message tells you how
  many.
- **Drums:** you can paste drums only onto drums.
- **End of the song:** if the copy is longer than the rest of the song, Taktloft adds bars.

### Copy all tracks

To copy a part of the song for the whole band, select the bars on any track and press
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>C</kbd>. Hidden tracks are copied too. Before you paste, put the
cursor on the first track.

You can also drag over the bars of several tracks in the
[track overview](/getting-started/panels/#the-track-overview) and press <kbd>Ctrl</kbd>+<kbd>C</kbd>.

## Duplicate

To repeat bars right after themselves, select them and press <kbd>Ctrl</kbd>+<kbd>D</kbd>. This copies all
tracks, with tempo changes, section names and [automation](/how-to/automation/). Without a selection, it
repeats the bar with the cursor.

## Paste modes

There are three ways to paste. The last two are good for adding to what you have:

| Mode | Keys | What happens to the notes that are there |
|---|---|---|
| **Overwrite** | <kbd>Ctrl</kbd>+<kbd>V</kbd> | The copy replaces them |
| **Insert** | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd> | They move to the right |
| **Merge** | <kbd>Ctrl</kbd>+<kbd>M</kbd> | They stay, and the copy is added |

- **Insert** with whole bars puts new bars before the bar with the cursor, in all tracks.
- **Merge** puts a hi-hat pattern onto a kick and snare groove, for example. If the two rhythms don't fit
  together, the copy goes into another [voice](/how-to/enter-tab/#voices).

To paste only the rhythm, to repeat a copy or to choose the tracks, use
[Paste special](/how-to/paste-special/).

## Other programs

When you copy notes, you can paste them into a text, such as an email, as tab made of plain characters.
To send notes to another notation program,
[save a MusicXML file](/how-to/print-and-export/#save-as-musicxml).

You can also copy the text of a MusicXML file and paste it in Taktloft. Pasting tab from a text is
[not possible yet](https://github.com/taktloft/taktloft/issues/156).
