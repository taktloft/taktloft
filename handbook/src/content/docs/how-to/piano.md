---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Piano pedal and fingering
description: Write when the sustain pedal goes down and up, and which finger plays a note.
---

Put the cursor on a beat and press <kbd>Shift</kbd>+<kbd>P</kbd> to press the sustain pedal there.
<kbd>Alt</kbd>+<kbd>1</kbd> to <kbd>Alt</kbd>+<kbd>5</kbd> write the finger of a note. The Edit
panel's **Note** tab has both under **Pedal** and **Fingering**.

Every track has them except guitars, basses and drums.

## The sustain pedal

A track has one pedal for all its staves. You can write a mark at a beat of either hand; it stands
under the lowest staff.

| On the Note tab | What it means | On the score |
|---|---|---|
| **Press the pedal** | Down from this beat on | The line begins |
| **Renew the pedal** | Up and down again, for a new harmony | A notch in the line |
| **Lift the pedal** | Up from this beat on | The line ends |

<kbd>Shift</kbd>+<kbd>P</kbd> goes through what makes sense at the beat: where the pedal is up, it
presses it; where it is down, it renews it, then lifts it. Once more takes the mark away.

**For several bars at once**, select them and press <kbd>Shift</kbd>+<kbd>P</kbd>: the pedal is held
from the first beat to the end of the selection and renewed at every bar. Press it again to take
all of that away. Inside a longer pedal, what follows the selection stays held. Where the harmony changes inside a bar, add **Renew the pedal** there.

What you play while the pedal is down rings on until it is renewed or lifted. You hear it with
every sound of the track, plugins too: they get it as MIDI controller 64. The pedal also stays down
over repeats and jumps, unless the bar the music goes to is written without it.

**Lines or *Ped.* and ✱:** choose **Piano pedal** under **Techniques** in
[Page and style](/how-to/stylesheet/#notation). It changes how the song looks, not how it sounds.

## Fingering

<kbd>Alt</kbd>+<kbd>1</kbd> is the thumb, <kbd>Alt</kbd>+<kbd>5</kbd> the little finger. The same
key again removes the number.

In a chord, type the fingers from the lowest note to the highest: <kbd>Alt</kbd>+<kbd>1</kbd>,
<kbd>Alt</kbd>+<kbd>3</kbd>, <kbd>Alt</kbd>+<kbd>5</kbd> for a triad of the right hand. Each number
goes to the lowest note that has none. When every note has one, the next number starts at the lowest
note again.

The numbers stand above the notes, and below them in the lowest staff of a track with several. Two
voices in a staff have theirs on the outside. Fingering changes nothing you hear.

## In files of other programs

| | Pedal | Fingering |
|---|---|---|
| MusicXML | Opened and saved | Opened and saved |
| MIDI | Opened and saved (controller 64) | A MIDI file has none |
| MuseScore | Opened | Opened |
| Guitar Pro | Left out when you save | Left out when you save |

Taktloft puts the marks of a file on the nearest beat. A pedal that comes up again before another
beat is nearer leaves no mark. A message tells you when something had to be left out.
