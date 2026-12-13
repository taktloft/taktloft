---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Search
description: Find a bar, a section, a lyric, a command or a setting by typing its name.
sidebar:
  order: 6
---

The song's title at the top of the window is also a search field. Click it, or press
<kbd>Ctrl</kbd>+<kbd>K</kbd>, and type. The search finds:

- **Go to:** a bar by its number (`17`, or `bar 17`) and a section by its letter or name
  (`B`, `chorus`). Enter puts the cursor on the first beat there and scrolls the score to it.
- **Lyrics:** the bars whose words match (`stairs`); Enter goes there.
- **Commands,** with their keys: `loop` finds **Loop** and shows <kbd>L</kbd>. Enter runs the
  command, as its key would.
  The track commands are here too, without a key of their own: **Add track below** and
  **above the track at the cursor**, **Move the track at the cursor up** and **down**, and
  **Remove the track at the cursor**
  ([Add above or below, move and remove](/how-to/add-a-track/#add-above-or-below-move-and-remove)).
- **Settings** of the [Edit panel](/getting-started/inspector/), with where they are
  (*Edit › Bar*): Enter shows that tab, opens the group the setting is in, puts the focus on it
  and highlights it for a moment.
- **Preferences** from the [settings](/getting-started/settings/): Enter opens the settings
  at it.
- **Panels,** with their keys, and **tracks:** Enter shows the panel, or puts the cursor on the
  track.

Words of a different name find a setting too: `swing` finds **Groove**, `bpm` finds
**Tempo**, `volta` finds the endings. That works in English and in German.

## Narrow it

A sign at the start searches only one kind; the buttons under the field put it there for you:

| Sign | Searches |
|---|---|
| `>` | Commands |
| `@` | Settings and preferences |
| `:` | Bars, sections and lyrics |
| `#` | Tracks |

<kbd>Backspace</kbd> at the start of the field takes the sign away again.

## With the keyboard

<kbd>↑</kbd> and <kbd>↓</kbd> choose a result, <kbd>Tab</kbd> and
<kbd>Shift</kbd>+<kbd>Tab</kbd> jump to the next or previous group, <kbd>Enter</kbd> does it,
and <kbd>Esc</kbd> closes the search and gives the focus back to where it was. Opened empty, the
search shows what you chose lately and the panels.

:::note
The handbook's pages are not in the search yet: they will be once the handbook is published.
:::
