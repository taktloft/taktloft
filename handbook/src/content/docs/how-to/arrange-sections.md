---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Arrange sections
description: Duplicate, move and delete bars and sections.
---

A **section** is a named block of the song (Verse, Chorus, …) that starts at a bar. The
engine can duplicate, move and delete whole sections together with their notes, tempo
changes, [automation](/how-to/automation/) and [polymeter](/how-to/polymeter/); a panel for it follows. For now you work from a selection of bars:

1. Select the bars (for instance with <kbd>Shift</kbd>+<kbd>click</kbd>, or the bars of the
   section by dragging).
2. <kbd>Ctrl</kbd>+<kbd>D</kbd> duplicates them after the last selected bar, in all tracks.
3. <kbd>Ctrl</kbd>+<kbd>Delete</kbd> deletes them; the last bar of a song stays.

Copy and paste of whole bars ([paste modes](/how-to/copy-and-paste/#paste-modes)) moves them
elsewhere. A section's [groove](/how-to/swing-and-grooves/) goes along when you duplicate
or move the section, and so are the automation points of the bars: duplicating a section
copies them, moving it moves them, and deleting bars hides the points in them (undo brings
them back). Every step can be undone with <kbd>Ctrl</kbd>+<kbd>Z</kbd>.
