---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Add techniques
description: Add palm mutes, slides, hammer-ons, bends, harmonics, fades and other techniques to notes.
---

Put the cursor on a note and press the key of the technique. Press it again to remove it. To change
several notes at once, select them first.

## Effects

| Key | Technique | Key | Technique |
|---|---|---|---|
| <kbd>P</kbd> | Palm mute | <kbd>H</kbd> | Hammer-on or pull-off |
| <kbd>I</kbd> | Let ring | <kbd>S</kbd> | Slide |
| <kbd>X</kbd> | Dead note | <kbd>B</kbd> | [Bend](/how-to/edit-bends/) |
| <kbd>G</kbd> | Ghost note | – | Accent |
| <kbd>W</kbd> | Vibrato | <kbd>O</kbd> | Harmonic |
| <kbd>K</kbd> | Tremolo picking | <kbd>Shift</kbd>+<kbd>G</kbd> | [Grace note](/how-to/grace-notes/) |

Tremolo picking and grace notes change the whole beat.

In the [Edit panel](/getting-started/inspector/#the-note-tab) they are in the **Technique** group. The accent
is under **Marks**. Its key <kbd>A</kbd> [doesn't work at the
moment](https://github.com/taktloft/taktloft/issues/962), because it opens the
[automation](/how-to/automation/).

In the **Technique** group, click **▾** for the
[rarer techniques](/how-to/guitar-techniques/), such as rasgueado.

To find out what each one does to the sound, see [How techniques sound](/reference/techniques/).

## Fades

A fade works like the volume knob of a guitar. Put the cursor on a beat and click one of these in the
**Technique** group:

- **Fade in:** the beat starts silent and gets louder.
- **Fade out:** the beat gets softer until it is silent.
- **Volume swell:** the beat gets louder and softer again.

To get louder over several beats, use a
[crescendo](/how-to/strums-and-dynamics/#crescendo-and-decrescendo) instead.

## Stop a let ring: ring break

A let ring note sounds until the next note on the same string. At a chord change, strings that the new
chord doesn't use ring on. A **ring break** stops them.

1. Put the cursor on the first beat of the new chord.
2. In the **Technique** group, click **▾** and choose **Ring break** (<kbd>Shift</kbd>+<kbd>I</kbd>). The
   notes from before stop when this beat starts.

Choose it again to remove it. A ring break also works on a rest.
