---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Settings
description: Find a setting; choose the language, the theme and the accent colour, the sizes, the audio device, playback defaults, the checks of the notation and your own keyboard shortcuts.
sidebar:
  order: 9
---

Press <kbd>Ctrl</kbd>+<kbd>,</kbd> or click the gear at the right end of the title bar. Choose
a topic at the left, or type what you look for into **Search settings**: it looks through every
topic and the keyboard shortcuts, and <kbd>Esc</kbd> clears it. Every change applies at once
and is remembered on this computer. The [settings reference](/reference/settings/) lists every
setting with its default.

The settings are a panel that floats over the score. Drag an edge or a corner to resize it; it
opens at that size again. You can also dock it like any panel
([Move a panel](/getting-started/panels/#move-a-panel)); where it is narrow, the topics are a
list at the top. The gear or <kbd>Ctrl</kbd>+<kbd>,</kbd> in the settings closes them.

With the keyboard, <kbd>↑</kbd> and <kbd>↓</kbd> go through the topics and <kbd>Enter</kbd>
opens one. <kbd>Ctrl</kbd>+<kbd>K</kbd> finds a setting by its name and opens it.

## Language

**System default** follows your computer's language (English if it is neither English nor
German); **English** and **Deutsch** keep that language. Click **Switch now** to reload the
interface in the new language: your songs, unsaved changes and undo history stay.

## Theme

**Like the system** (the default), **Light**, **Dark**, or **Dark, light score**: a dark
interface around a score that stays light like a printed page. The theme button in the title
bar cycles through the three and shows the one it switches to next.

## Accent colour

The colour of the play button, of what is switched on or selected, and of the section names
and the cursor. Choose **red** (the default), **green**, **blue** or **purple**, or click the
rainbow swatch for any colour. The greys take a trace of it, and the logo takes it too; the
installed app's icon stays red.

Taktloft keeps the colour's hue and sets its brightness so that text stays readable (WCAG 2.2
AA): a very light pick such as yellow comes out darker, grey gives a graphite look. Red for
errors and mute, amber for solo and the playhead, and green for OK keep their meaning.

## Interface size

Scales everything but the score, from 80 % to 200 %: the title bar, the transport, the rail,
the panels, the messages and the status bar. Choose a larger size on a 4K screen or if you sit
far from it. In a small window, the panels beside the score start narrower, so the score keeps
at least two fifths of the room; if it is still cramped, close a panel or use the
[focus layout](/getting-started/panels/#the-focus-layout). A window too small for the size you
chose shows the [compact layout](/getting-started/panels/#the-compact-layout).

## Score size when a song opens

The zoom of a song when it opens, from 50 % to 400 %, in both views. <kbd>Ctrl</kbd>+<kbd>0</kbd>
returns to it; <kbd>Ctrl</kbd>+<kbd>+</kbd>, <kbd>Ctrl</kbd>+<kbd>-</kbd> and
<kbd>Ctrl</kbd>+wheel zoom the song in front. Taktloft follows your system's scale factor and
draws sharply on high-density screens.

**View** → **Save layout as my default** keeps both sizes for new songs
([Your default](/getting-started/panels/#your-default-and-a-layout-for-each-song)).

## Track names beside the score

Shows the column with the track names at the left of the score
([Track names](/getting-started/views/#track-names)). On by default.

## Audio

Where Taktloft plays, kept for this computer. **Play a test sound** plays a few notes there. You
can change all of it while the music plays: it goes on from the same place.

- **Device:** **System default** follows the computer's output; a device you choose stays chosen.
  If it isn't connected, Taktloft says so and plays on the default until it is back.
- **Buffer size:** leave it on **Automatic** unless you hear crackling (choose a larger one) or
  notes sound late after you press a key (choose a smaller one).
- **Driver**, on Windows: **WASAPI, shared** plays next to other programs. **WASAPI, exclusive**
  reacts faster, but no other program can play on that device while Taktloft uses it. If another
  program holds the device, Taktloft says so and shares it.
- **Input**, **Concert pitch** and **One string at a time** are the tuner's: [Tune your instrument](/how-to/tune/).

In a browser, these are the devices of the computer Taktloft runs on.

## Notation checks

The topic **Notation** switches the red marks in the score on and off. They only point
something out: Taktloft never changes the notes, and print and export leave the marks out.

- **Bars that are too full or too short:** the bar line after the bar is red if a voice goes beyond
  the time signature, or if no voice fills it. A [pickup bar](/how-to/pickup-bars/), a bar in free
  time and a bar with nothing but rests may be short.
- **Notes the instrument can't play:** a fret above the 24th on a guitar, a bass or a banjo, or a
  pitch outside the range of an acoustic instrument, such as a violin's note below its lowest
  string. Synthesizers and voices have no limit.

## Status bar

Whether the tips show, and which fields show at the bottom right
([The status bar](/getting-started/status-bar/)).

## Playback

- **Metronome** and **Count-in:** the same settings as in the transport and its
  speed button ([Practise a passage](/how-to/practise/)); changed there, they change here.
- **Hear notes as you edit:** a beat you change plays once
  ([Hear your edits](/how-to/enter-tab/#hear-your-edits)). The speaker button in the transport is
  the same switch.
- **Speed of a song without its own:** Taktloft remembers the speed with each song. This one, 10 %
  to 300 %, is for songs where you haven't set a speed.

## Free instruments

Whether Surge XT, the free synthesizer Taktloft can download for you, is installed (and which
version), with **Download** or **Remove**
([Install free instruments](/how-to/install-free-instruments/)).

## Updates

The version you run, **Check for updates**, and the switches **Check for updates
automatically** and **Also offer pre-releases**
([Update Taktloft](/getting-started/install/#update-taktloft)).

## Keyboard shortcuts

The topic **Shortcuts** has every shortcut, grouped by where it works. Search for a command by
its name or its key, such as `loop` or `ctrl+s`.

- **Change a key:** click it and press the new keys. <kbd>Esc</kbd> cancels;
  <kbd>Backspace</kbd> or <kbd>Delete</kbd> removes the key.
- **Add a key:** click **+** after a command's keys. Every key of a command works.
- **Reset:** a changed command has **Reset**; **Reset all shortcuts** resets every command.
- **Export …** and **Import …** take your keys to another computer.

If the keys belong to another command that works at the same time, Taktloft says which:
**Use it here instead** moves them, **Cancel** leaves both.

Shortcuts match the character a key types, so <kbd>Z</kbd> is the key labelled Z on any layout.
These can't be shortcuts, and Taktloft says why when you press them:

- <kbd>Ctrl</kbd>+<kbd>Alt</kbd> with a letter, digit or sign, and <kbd>Alt</kbd> with a letter or
  sign: they type characters on many layouts (<kbd>AltGr</kbd>, a Mac's <kbd>Option</kbd>). With
  <kbd>Insert</kbd>, the arrows and similar keys they work.
- <kbd>Tab</kbd> without <kbd>Ctrl</kbd>, and the digits, which type fret numbers.

The keys that move inside a list, the mixer, the Edit panel or the drum grid (arrows,
<kbd>Enter</kbd>, <kbd>Esc</kbd>, <kbd>Tab</kbd>) are shown but fixed: screen readers rely on
them. Everything in Taktloft that names a key shows yours; the
[shortcut reference](/reference/keyboard-shortcuts/) lists the defaults.
