---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Change the clef or write 8va
description: Choose another clef, and write very high or low notes an octave away.
---

A clef or an octave sign changes only how the notes are written. The song sounds the same, and the tab stays as it is.

## Clefs

1. Put the cursor in the bar where the new clef starts.
2. On the **Bar** tab of the **Edit** panel (<kbd>Shift</kbd>+<kbd>F2</kbd>), click the clef.
3. Under **A change reaches**, choose if the clef is for this bar only, or up to the next change.
4. Click the new clef.

To change several bars, or several tracks, select them first. Drums and tracks that show only tab have no clef to
choose.

### Clefs with an 8 or a 15

With an 8 below the clef, the notes sound an octave lower than written. With an 8 above, they sound an octave
higher. A 15 means two octaves.

Guitars and basses sound an octave lower than written, and most scores don't show this. To see the 8 at their clef,
open [Page and style](/how-to/stylesheet/#notation) and switch on **8 at the clef of guitars and basses**.

## Octave signs

If notes are far above or below the staff, an octave sign makes them easier to read.

1. Select the notes.
2. On the **Note** tab of the **Edit** panel (<kbd>F2</kbd>), under **Marks**, click **8va**. The other signs are
   under **▾**.

| Sign | The notes are written |
|---|---|
| **8va** | One octave lower than they sound |
| **8vb** | One octave higher than they sound |
| **15ma** | Two octaves lower |
| **15mb** | Two octaves higher |

To remove the sign, click the button again.

## Other programs

Taktloft reads clefs and octave signs from Guitar Pro, MuseScore and MusicXML files, and writes them to Guitar Pro
and MusicXML files. In MusicXML, a track that shows only tab loses its octave signs.
