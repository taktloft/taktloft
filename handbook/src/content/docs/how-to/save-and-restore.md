---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Save and restore
description: Save songs, what Taktloft keeps while you work, and what comes back after a crash.
---

## Save a song

Press <kbd>Ctrl</kbd>+<kbd>S</kbd> or click **Save** (the disk button in the transport). A song that has a Taktloft file is saved
into it. A song without one (a Guitar Pro file you opened, a new song or the demo) asks for a
name first; the file gets the extension `.tlft`
if you leave it out. <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>
or **Save as…** (the button with two disks) saves under a new name.

If another song has that name already, Taktloft asks before it replaces it: **Other name…**,
**Replace** or **Cancel**. A file that isn't a Taktloft song is never replaced.

A Taktloft file holds everything: the notes with their history, the mixer, the plugins with
their settings and the sound of each track. Saving never stops you from typing.

**A Guitar Pro file is never changed.** Saving a song you opened from one creates a `.tlft`
file; the original stays as it is.

A song with unsaved changes has a dot after its name in the title bar, on its tab and in the window
title.

## Closing with unsaved changes

When you close a song's tab or the window while a song has unsaved changes, Taktloft asks:
**Save**, **Discard changes** or **Cancel** (keep working). Closing the window asks about each
such song in turn. Opening another song never asks: it gets a tab of its own ([work on several
songs](/how-to/several-songs/)).

## After a crash or a restart

While you work, Taktloft writes your changes to a journal in its own folder, a moment after
you make them. The next start, after you closed Taktloft or after it or the computer stopped
unexpectedly, shows the [start page](/getting-started/first-song/#the-start-page). Its
**Restore last session** button names the songs that were open (and which of them have unsaved
changes) and brings every one of them back, each in its tab and with its unsaved changes, and
the view as you left it: horizontal line, continuous scroll or pages, zoom, scroll position, cursor and shown
tracks (the panels come back in the layout of each song,
[more](/getting-started/panels/#your-default-and-a-layout-for-each-song)). A message names the songs whose changes came back. Save to keep the changes; the files
on disk stay as they were until you do.

The session is exactly the songs that were open when Taktloft ended: close it with two tabs
open and the next start offers those two, however many times you started it before. If you
close the tabs yourself first, so that the start page is showing when Taktloft ends, the next
start has nothing to restore and shows no **Restore last session** button. If Taktloft stopped
unexpectedly, it is the tabs that were open at that moment.

Songs without unsaved changes come back from their files; a new song that you never changed
comes back empty. The offer stays until you open a song of your own (a new song, a file, the
demo) or end Taktloft; after that the songs of the old session without unsaved changes are no
longer offered. Songs with unsaved changes that a crash left are never thrown away because you
didn't restore them: they stay on offer until you restore them. A journal is deleted as soon
as nobody wants it any more: when you close the song's tab, when you quit, and when you open
a song of your own or quit without restoring the songs on offer (those without unsaved
changes). The
journal and the session are kept in the folder for the app's data: on Windows
`%APPDATA%\de.strassan.taktloft\session`, on Linux `~/.local/share/de.strassan.taktloft/session`,
on macOS `~/Library/Application Support/de.strassan.taktloft/session`. If a song's file has
gone and there are no changes to bring back, a message names it when you restore. A song given
on the command line (or opened from the file manager) opens straight away, without the start
page; the last session waits on the start page for later.

## After an update

After [updating Taktloft](/getting-started/install/#update-taktloft), the new version opens by
itself with the songs that were open, in the same tabs and the same song in front, with their
unsaved changes and the view as you left it. There is nothing to click and no question about
unsaved changes: they were kept in the journal and come back as they were. A message names the
songs whose changes came back. Save to keep the changes.

A normal start, after you closed Taktloft yourself, shows the start page and offers the session
as described above.

The start page's list of recent songs is kept in the app's settings folder (`recent.json`):
on Windows `%APPDATA%\de.strassan.taktloft`, on Linux `~/.config/de.strassan.taktloft`, on macOS
`~/Library/Application Support/de.strassan.taktloft`. It holds the last twelve songs you opened
or saved.

## Songs from a newer Taktloft

A song saved by a newer version of Taktloft can hold things your version doesn't know. Taktloft
then says so and doesn't open it, rather than lose them:
[update Taktloft](/getting-started/install/#update-taktloft) to open it.

Related: [file formats](/reference/file-formats/), [shortcuts](/reference/keyboard-shortcuts/).
