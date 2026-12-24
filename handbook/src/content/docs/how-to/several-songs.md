---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Work on several songs
description: Open songs side by side in tabs, start a new song, switch, move, close and reopen tabs.
---

Every song you open gets a tab of its own, in the row of tabs above the score. The song whose tab
is in front is the one you see, edit, play and mix; the others wait as you left them.

## Start a new song

Press <kbd>Ctrl</kbd>+<kbd>N</kbd> (or <kbd>Ctrl</kbd>+<kbd>T</kbd>), click **New** (the button with the page and the plus at the
left of the transport, next to the folder button), **New song** on the start page or **+** at
the end of the tabs: all four do the same. The new song has one
guitar track in standard tuning, 16 empty bars of 4/4 at 120 beats per minute and no title; its
tab says **Untitled** until you give it a title in the [Edit panel's Song tab](/getting-started/inspector/#the-song-tab)
or save it. The cursor waits on the top string of the first bar: type a fret to start.

## Open songs in tabs

[Opening a song](/getting-started/first-song/) (<kbd>Ctrl</kbd>+<kbd>O</kbd>, the folder button, a
recent file or a file dropped on the window) puts it in a new tab next to the one in front, and
brings it to the front. So does a double click on a song in the file manager while Taktloft is
open: the song opens in a new tab of the window that is open, which comes to the front, instead
of in a second window. Nothing is closed, so nothing asks about unsaved changes. A song that is
open already just comes to the front. A new song or the demo that you haven't changed gives its
tab to the song you open.

## Switch between songs

Click a tab, or press <kbd>Ctrl</kbd>+<kbd>Tab</kbd> (or <kbd>Ctrl</kbd>+<kbd>Page down</kbd>)
for the next tab and <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Tab</kbd> (or
<kbd>Ctrl</kbd>+<kbd>Page up</kbd>) for the previous one. When a tab has the focus, the arrow
keys move to its neighbours.

While a song is still coming to the front (opening, switching, restoring the last session), what
you ask for next (another tab, <kbd>Ctrl</kbd>+<kbd>N</kbd>, a file to open) waits its turn and
then happens, in the order you asked.

Switching stops playback. Each song keeps its own view (horizontal line, continuous scroll or pages, zoom, scroll
position, cursor, shown tracks), its own panel layout ([a layout for each
song](/getting-started/panels/#your-default-and-a-layout-for-each-song)), its undo history, its mixer, plugins and sounds. Plugins of
the song that comes to the front load again with their settings, which can take a moment.

Taktloft keeps the drawn score of the songs you switched away from, so going back to one shows
it at once, however long it is. With many long songs open, the one you left longest ago is drawn
again when it comes back, as is a song whose view changed in the meantime (in the
continuous scroll, after you made the window narrower, say).

What you copy in one song can be pasted into another: copy, switch, paste.

## Move and close tabs

Drag a tab to put it somewhere else in the row.

Close a song with the **×** on its tab, a middle click on the tab, or
<kbd>Ctrl</kbd>+<kbd>W</kbd> (or <kbd>Ctrl</kbd>+<kbd>F4</kbd>) for the song in front. If the song
has unsaved changes, it comes to the front and Taktloft asks: **Save**, **Discard changes** or
**Cancel**. When the song in front closes, the tab to its right comes to the front, else the one
to its left. When you close the last song, the [start page](/getting-started/first-song/#the-start-page)
comes back.

The dot after a song's name on its tab shows unsaved changes, as in the title bar.

## Reopen a closed tab

Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>T</kbd> to bring back the song you closed last, in
the place its tab had. Press it again for the one closed before, and so on, newest first. It
works from the start page too.

A song comes back from its file as last saved, so a song that was never saved isn't offered, and
changes you discarded when closing are gone. If the file has moved or can't be read, Taktloft
says so and the next press tries the song before it. A song that is open again just comes to
the front. Taktloft remembers the last 20 closed songs until you quit.

## When you close Taktloft

Taktloft asks about every song with unsaved changes, one after the other. The next start shows
the start page; **Restore last session** there opens all tabs again, in the same order and with
the same song in front; after a crash, the unsaved changes of every song come back too ([save
and restore](/how-to/save-and-restore/)).

Related: [shortcuts](/reference/keyboard-shortcuts/).
