---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Hold a note with a fermata
description: Let the whole band wait on a note.
---

A **fermata** makes a note last longer, and all tracks wait for it. The fastest way is
<kbd>Shift</kbd>+<kbd>H</kbd>.

1. Put the cursor on the beat where the music waits.
2. On the **Note** tab of the **Edit** panel (<kbd>F2</kbd>), under **Marks**, click the fermata
   (<kbd>Shift</kbd>+<kbd>H</kbd>).

To remove it, click the button again. The short and the long fermata are under **▾**:

| Sign | How long the note lasts |
|---|---|
| **Short fermata** (a triangle) | One and a half times as long |
| **Fermata** (round) | Twice as long |
| **Long fermata** (a square) | Three times as long |

## All tracks wait together

All tracks show the fermata, and all of them wait, the metronome too. If you repeat the part, they wait each time.

The music goes on with the next beat of any track. If one track has a half note and another one plays eighths below it,
only one eighth gets longer. So put the fermata on the last beat before the pause.

## Other programs

Taktloft reads fermatas from Guitar Pro 7 and 8, MuseScore and MusicXML files, and writes them to Guitar Pro and
MusicXML files. In MusicXML, a fermata needs a note or a rest that starts there. In a MIDI file, the tempo gets slower
instead.
