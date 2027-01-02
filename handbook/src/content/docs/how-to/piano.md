---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Write piano pedal and fingering
description: Write when to press the sustain pedal and which finger plays a note.
---

Both are on the **Note** tab of the **Edit** panel (<kbd>F2</kbd>), for all tracks except guitars, basses and drums.

## The sustain pedal

1. Put the cursor on the beat where the pedal goes down.
2. Under **Pedal**, click **Press the pedal** (<kbd>Shift</kbd>+<kbd>P</kbd>). A line starts under the staff.
3. Put the cursor on the beat where the pedal goes up and click **Lift the pedal**.

To lift the pedal for a moment when the chord changes, click **Renew the pedal** on that beat.

Notes ring on while the pedal is down. You hear this with all sounds, also with plugins (instruments you install
yourself).

### Pedal for several bars

Select the bars and press <kbd>Shift</kbd>+<kbd>P</kbd>. The pedal stays down and is renewed at each bar. To remove
all of it, press the keys again.

### With the key only

<kbd>Shift</kbd>+<kbd>P</kbd> sets the mark that fits. If the pedal is up, it presses it. If the pedal is down, it
first renews it, then lifts it. The next press removes the mark.

### Show *Ped.* instead of lines

Open [Page and style](/how-to/stylesheet/#notation) and change **Piano pedal** to **Ped. and ✱**.

## Fingering

1. Put the cursor on a note.
2. Press <kbd>Alt</kbd>+<kbd>1</kbd> for the thumb, up to <kbd>Alt</kbd>+<kbd>5</kbd> for the little finger. The
   buttons are under **Fingering**.

To remove the number, press the same keys again.

For a chord, type the fingers from the lowest note to the highest. For a triad with the right hand, press
<kbd>Alt</kbd>+<kbd>1</kbd>, <kbd>Alt</kbd>+<kbd>3</kbd> and <kbd>Alt</kbd>+<kbd>5</kbd>.

## Files from other programs

| Format | Pedal | Fingering |
|---|---|---|
| MusicXML | Opened and saved | Opened and saved |
| MIDI | Opened and saved | Not in MIDI files |
| MuseScore | Opened | Opened |
| Guitar Pro | Not saved | Not saved |

If something is left out, a message tells you.
