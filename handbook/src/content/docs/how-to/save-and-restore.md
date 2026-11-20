---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Save and restore
description: Save songs, what Taktloft keeps while you work, and what comes back after a crash.
---

## Save a song

Press <kbd>Ctrl</kbd>+<kbd>S</kbd> or click **Save** (the disk button in the transport). A song that has a Taktloft file is saved
into it. A song without one (a Guitar Pro file you opened, a new song or the demo) asks for a
name first; the file gets the extension `.tlft`. <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>
or **Save as…** (the button with two disks) saves under a new name.

A Taktloft file holds everything: the notes with their history, the mixer, the plugins with
their settings and the sound of each track. Saving never stops you from typing.

**A Guitar Pro file is never changed.** Saving a song you opened from one creates a `.tlft`
file; the original stays as it is. Plugins and the mixer you set up for a Guitar Pro song
before this version are taken over once when you open it again.

A song with unsaved changes has a dot after its name in the title bar, on its tab and in the window
title.

## Closing with unsaved changes

When you close a song's tab or the window while a song has unsaved changes, Taktloft asks:
**Save**, **Discard changes** or **Cancel** (keep working). Closing the window asks about each
such song in turn. Opening another song never asks: it gets a tab of its own ([work on several
songs](/how-to/several-songs/)).

## After a crash or a restart

While you work, Taktloft writes your changes to a journal in its own folder, a moment after
you make them. If Taktloft or the computer stops unexpectedly, the next start brings back every
song that was open, each in its tab and with its unsaved changes, and the view as you left it:
page or horizontal view, zoom, scroll position, cursor and shown tracks. A message names the
songs whose changes came back. Save to keep the changes; the files on disk stay as they were
until you do.

When you close Taktloft yourself, the next start opens the same songs again from their files,
in the same tabs; a new song that you never changed comes back empty. The
journal and the session are kept in the folder for the app's data: on Windows
`%APPDATA%\de.strassan.taktloft\session`, on Linux `~/.local/share/de.strassan.taktloft/session`,
on macOS `~/Library/Application Support/de.strassan.taktloft/session`. If a song's file has
gone and there are no changes to bring back, a message names it. A song given on the command
line opens in one more tab.

## Files from newer versions

A song saved by a newer version of Taktloft can use things this version doesn't know. Taktloft
then says so and doesn't open it, rather than risk losing something. Update Taktloft to open
it.

Related: [file formats](/reference/file-formats/), [shortcuts](/reference/keyboard-shortcuts/).
