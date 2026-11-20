---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Save and restore
description: Save songs, what Taktloft keeps while you work, and what comes back after a crash.
---

## Save a song

Press <kbd>Ctrl</kbd>+<kbd>S</kbd> or click **Save**. A song that has a Taktloft file is saved
into it. A song without one (a Guitar Pro file you opened, or the demo) asks for a name first;
the file gets the extension `.taktloft`. <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd> or
**Save as…** saves under a new name.

A Taktloft file holds everything: the notes with their history, the mixer, the plugins with
their settings and the sound of each track. Saving never stops you from typing.

**A Guitar Pro file is never changed.** Saving a song you opened from one creates a `.taktloft`
file; the original stays as it is. Plugins and the mixer you set up for a Guitar Pro song
before this version are taken over once when you open it again.

A song with unsaved changes has a dot after its name in the toolbar and the window title.

## Opening and closing with unsaved changes

When you open another song or close the window while the song has unsaved changes, Taktloft
asks: **Save**, **Discard changes** or **Cancel** (keep working).

## After a crash or a restart

While you work, Taktloft writes your changes to a journal in its own folder, a moment after
you make them. If Taktloft or the computer stops unexpectedly, the next start brings back the
song with its unsaved changes, and the view as you left it: page or horizontal view, zoom,
scroll position, cursor and shown tracks. A message tells you. Save to keep the changes; the
file on disk stays as it was until you do.

When you close Taktloft yourself, the next start opens the same song again from its file. The
journal and the session are kept in the folder for the app's data: on Windows
`%APPDATA%\de.strassan.taktloft\session`, on Linux `~/.local/share/de.strassan.taktloft/session`,
on macOS `~/Library/Application Support/de.strassan.taktloft/session`. If a song's file has
gone and there are no changes to bring back, a message names it.

## Files from newer versions

A song saved by a newer version of Taktloft can use things this version doesn't know. Taktloft
then says so and doesn't open it, rather than risk losing something. Update Taktloft to open
it.

Related: [file formats](/reference/file-formats/), [shortcuts](/reference/keyboard-shortcuts/).
