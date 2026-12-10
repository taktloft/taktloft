---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
issue: 468
added: 2026-12-10T10:00
area: editing
---

**<kbd>Delete</kbd> on a rest deletes the beat.** <kbd>Delete</kbd> (or <kbd>Backspace</kbd>)
on a note turns the beat into a rest, and a second press removes the beat, as
<kbd>Shift</kbd>+<kbd>Delete</kbd> does; each press is one undo step. On a chord it still removes
only the note on the cursor's string, and with a selection it only clears the selected notes.
