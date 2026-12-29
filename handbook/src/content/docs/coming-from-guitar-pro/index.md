---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Coming from Guitar Pro
description: Open your Guitar Pro files in Taktloft, and what works differently.
sidebar:
  order: 1
---

Taktloft opens your Guitar Pro files, and most keys are the ones you know. It is a program of
its own, not a version of Guitar Pro.

## Your files

- **Opens** the files of Guitar Pro 3 to 8 (`.gp3`, `.gp4`, `.gp5`, `.gpx`, `.gp`); all
  formats Taktloft opens: [File formats](/reference/file-formats/).
- **Never changes them.** Saving a Guitar Pro song writes a Taktloft song (`.tlft`) next to it
  ([Save and restore](/how-to/save-and-restore/)).
- **Volume and pan changes during the song** (automation in Guitar Pro 7 and 8, mix table
  changes in 3 to 5) become [automation lanes](/how-to/automation/) you can see, edit and play.

What Guitar Pro has and Taktloft doesn't yet, and how to vote for it:
[Guitar Pro parity](/coming-from-guitar-pro/parity/).

## Where things are

| In Guitar Pro | In Taktloft |
|---|---|
| Edit palette and inspector | One **Edit** panel on the left: <kbd>F6</kbd>, <kbd>F2</kbd> for its Note tab ([The Edit panel](/getting-started/inspector/)) |
| Global view (mixer) | **Mixer**, <kbd>F8</kbd>, tabbed with the track overview (<kbd>F9</kbd>) at the bottom ([Mix the tracks](/getting-started/mixer/)) |
| Stylesheet (<kbd>F7</kbd>) | The panel **Page and style**, in the view dropdown at the right end of the transport ([Page and style](/how-to/stylesheet/)) |
| Page modes and screen modes | The view dropdown: horizontal line, continuous scroll, and three arrangements of pages ([The views](/getting-started/views/)) |
| Sidebars on <kbd>F5</kbd> and <kbd>F6</kbd> | <kbd>F6</kbd> and the other function keys ([Arrange the panels](/getting-started/panels/)); <kbd>F5</kbd> is left to the browser's reload |

Every panel can be moved, tabbed or opened in its own window, and a key pressed twice hides it.

## Keys that work differently

- **Shortcuts follow the letter on the key,** on every keyboard layout: <kbd>Ctrl</kbd>+<kbd>Z</kbd>
  is the key labelled Z on English, German and French keyboards alike. Keys pressed with
  <kbd>AltGr</kbd> always type characters (@, €) and are never shortcuts.
- **The same as in Guitar Pro:** <kbd>Insert</kbd> inserts a rest before the cursor,
  <kbd>Ctrl</kbd>+<kbd>Insert</kbd> an empty bar before the cursor's bar;
  <kbd>Ctrl</kbd>+<kbd>←</kbd> <kbd>→</kbd> move by a bar (also while the music plays),
  <kbd>Ctrl</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> to the previous and next track.
- **Different:** a tie is <kbd>T</kbd>, looping is <kbd>L</kbd>, voices are
  <kbd>Ctrl</kbd>+<kbd>1</kbd> to <kbd>Ctrl</kbd>+<kbd>4</kbd>.
- **Added:** <kbd>Alt</kbd>+<kbd>Insert</kbd> and <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Insert</kbd>
  insert the rest and the bar *after* the cursor. Pasting has three modes, overwrite, insert and
  merge ([Paste modes](/how-to/copy-and-paste/#paste-modes)).
- **The end slot:** typing after the last beat of a bar that isn't full adds a beat; a ghost rest
  shows it, and <kbd>Enter</kbd> keeps it as a rest ([Enter tab](/how-to/enter-tab/#move-the-cursor)).

Every shortcut can be changed ([Settings](/getting-started/settings/#keyboard-shortcuts)); all
of them are in the [shortcut reference](/reference/keyboard-shortcuts/).
