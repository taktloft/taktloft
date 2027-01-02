---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Work on several songs
description: Open songs side by side in tabs, switch between them, and reopen a song you have closed.
---

Each song you open gets its own tab above the score. You see, edit and play the song whose tab is in front.

## Start a new song

Click **+** beside the tabs, or **New** at the top left (<kbd>Ctrl</kbd>+<kbd>N</kbd> or
<kbd>Ctrl</kbd>+<kbd>T</kbd>). The new song has one guitar in standard tuning and 16 empty bars. Type a fret to
start.

The tab says **Untitled** until you save the song or give it a title on the **Song** tab of the
[Edit panel](/getting-started/inspector/#the-song-tab).

## Open songs in tabs

[Open a song](/how-to/open-a-song/) as usual (<kbd>Ctrl</kbd>+<kbd>O</kbd>). It gets a new tab, and your other
songs stay open. This also works if you double-click a song file while Taktloft is open.

If the song is open already, its tab comes to the front. If the tab in front is a new song or the demo and you haven't
changed it, the song you open takes its place.

## Switch between songs

Click a tab. With the keyboard, go to the next one with <kbd>Ctrl</kbd>+<kbd>Tab</kbd> and to the one before with
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Tab</kbd>. <kbd>Ctrl</kbd>+<kbd>Page down</kbd> and
<kbd>Ctrl</kbd>+<kbd>Page up</kbd> do the same.

Playback stops when you switch. Each song keeps its own view, cursor, mixer, sounds and undo steps. It can also have
its own [panel layout](/getting-started/panels/#your-default-and-a-layout-for-each-song). If a song uses plugins
(instruments and effects from other companies), they load again, which can take a moment.

To take notes from one song to another, copy them, switch to the other song and paste.

## Move and close tabs

- **Move:** drag the tab to another place.
- **Close:** click **×** on the tab, or press <kbd>Ctrl</kbd>+<kbd>W</kbd> for the song in front.
  <kbd>Ctrl</kbd>+<kbd>F4</kbd> and a click with the middle mouse button work too.

A dot after the name means that the song has unsaved changes. If you close it, Taktloft asks whether to **Save** or
to **Discard changes**.

## Reopen a closed tab

Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd>. The song you closed last comes back. Press the keys again for
the one before.

The song comes back as you last saved it. A song you never saved can't come back this way. Taktloft remembers the
last 20 songs until you close the program.

## When you close Taktloft

Taktloft asks about each song with unsaved changes. At the next start, click **Restore last session** to open all
your tabs again. After a crash, this also brings back unsaved changes
([save and restore](/how-to/save-and-restore/)).
