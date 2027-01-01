---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Save and restore
description: Save a song, and get your work back after a crash or a restart.
---

Save a song to keep it in a file. If Taktloft closes before you save, you can still get your changes back.

## Save a song

1. Click **Save** (<kbd>Ctrl</kbd>+<kbd>S</kbd>).
2. The first time, choose a folder and a name. The file ends in `.tlft`.

The file holds the notes, the mix, the sounds and the settings of your [plugins](/how-to/effect-plugins/) (effects and
instruments that you install). To save a copy under another
name, click **Save as…** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>).

A dot after the song's name means that it has changes you haven't saved.

If you opened a Guitar Pro file, Taktloft saves a new file. The Guitar Pro file stays as it is.

## Close a song

If a song has unsaved changes, Taktloft asks what to do when you close it:

- **Save** keeps the changes.
- **Discard changes** closes the song without them.
- **Cancel** goes back to the song.

## Get your work back

Taktloft keeps your changes while you work, even before you save. After a crash or a power cut, you can go on
where you stopped.

1. Start Taktloft.
2. On the [start page](/how-to/open-a-song/#the-start-page), click **Restore last session**. All songs that were
   open come back, with their unsaved changes.
3. Save the songs to keep the changes. Until then, your files are as they were.

This also works after you close Taktloft normally, as long as songs were open.

Once you open another song, the button offers only the songs with unsaved changes. You can open the others from
their files.

After an [update](/getting-started/install/#update-taktloft), your songs open again by themselves, with their
unsaved changes.

## If a song doesn't open

If a song was saved with a newer version of Taktloft, a message says so.
[Update Taktloft](/getting-started/install/#update-taktloft) to open it.

## Where Taktloft keeps its data

You don't need these folders for your work. They can help you if you make a backup or look for a problem.

| System | Changes that aren't saved yet | List of recent songs |
|---|---|---|
| Windows | `%APPDATA%\de.strassan.taktloft\session` | `%APPDATA%\de.strassan.taktloft\recent.json` |
| Linux | `~/.local/share/de.strassan.taktloft/session` | `~/.config/de.strassan.taktloft/recent.json` |

See also [file formats](/reference/file-formats/).
