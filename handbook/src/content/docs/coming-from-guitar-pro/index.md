---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Coming from Guitar Pro
description: Opening Guitar Pro files in Taktloft, and what works differently.
---

Taktloft is a new program, not a version of Guitar Pro. It opens Guitar Pro files, so you can
bring your songs along.

## Your files

Taktloft opens the files of Guitar Pro 5, 6, 7 and 8 (`.gp5`, `.gpx` and `.gp`); Guitar Pro 3
and 4 follow later. It saves songs in its own format, `.tlft`. The [file format reference](/reference/file-formats/) always lists exactly what works,
and what Taktloft can't read from a file yet. Taktloft
never changes a Guitar Pro file: **Save** asks for a `.tlft` name and writes a new file
next to it ([save and restore](/how-to/save-and-restore/)). Volume and pan changes that a
Guitar Pro file makes during the song (automation in 7 and 8, mix table changes in 5) are
imported as [automation lanes](/how-to/automation/): you can see, edit and play them.

## What works differently

- **Shortcuts follow the letter on the key, on every keyboard layout.** <kbd>Ctrl</kbd>+<kbd>Z</kbd>
  is the key labelled Z, on English, German and French keyboards alike. Keys you press with
  <kbd>AltGr</kbd> always type characters (such as @ or € on a German keyboard) and are never
  shortcuts.
- **The panels sit where Guitar Pro's do, with similar keys.** Guitar Pro's edit palette
  and inspector are one **Edit** panel on the left, as in Guitar Pro: <kbd>F2</kbd> opens its Note tab, as in
  Guitar Pro, and <kbd>F6</kbd> the panel (Guitar Pro uses
  <kbd>F5</kbd> and <kbd>F6</kbd> for its sidebars, but <kbd>F5</kbd> reloads a page in a browser,
  so Taktloft doesn't use it) and the track overview with the mixer behind it at the bottom (<kbd>F9</kbd> and <kbd>F8</kbd>; the mixer is Guitar Pro's global
  view). Drag any of them elsewhere, or press a key twice to hide it
  ([panels](/getting-started/panels/)).
- **Some editing keys differ.** A tie is <kbd>T</kbd>, looping is <kbd>L</kbd>, voices are
  <kbd>Ctrl</kbd>+<kbd>1</kbd> to <kbd>Ctrl</kbd>+<kbd>4</kbd>, and pasting has three modes:
  overwrite, insert and merge ([copy and paste](/how-to/copy-and-paste/#paste-modes)). Typing
  at the **end slot** after the last beat of a bar adds a beat; a ghost rest shows it, and
  <kbd>Enter</kbd> keeps it as a rest ([enter tab](/how-to/enter-tab/)).
- **The keys for beats, bars and tracks are Guitar Pro's.** <kbd>Insert</kbd> inserts a rest
  before the cursor and <kbd>Ctrl</kbd>+<kbd>Insert</kbd> an empty bar before the cursor's
  bar; <kbd>Ctrl</kbd>+<kbd>←</kbd> and <kbd>Ctrl</kbd>+<kbd>→</kbd> move the cursor by a bar,
  also while the music plays, and <kbd>Ctrl</kbd>+<kbd>↑</kbd> and <kbd>Ctrl</kbd>+<kbd>↓</kbd>
  go to the previous and next track. Taktloft adds <kbd>Alt</kbd>+<kbd>Insert</kbd> and
  <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Insert</kbd>, which insert the rest and the bar *after*
  the cursor. Every shortcut can be changed ([settings](/getting-started/settings/)).
- **The stylesheet is part of the Edit panel**, not a window of its own (Guitar Pro's
  File → Stylesheet, <kbd>F7</kbd>): the folded **Stylesheet** section of the Song tab. It has
  the page, header and footer and the switches used most so far ([the
  stylesheet](/how-to/stylesheet/)).
- **One long line.** For now the song is shown as one horizontal line; a page view follows.
