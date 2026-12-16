---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Settings
description: Choose the language, the theme and the accent colour, the sizes, playback defaults and your own keyboard shortcuts.
sidebar:
  order: 5
---

Click the gear button at the right end of the title bar, or press <kbd>Ctrl</kbd>+<kbd>,</kbd>,
to open the settings. They open as a window floating over Taktloft. The gear closes them again,
as does the **×** on their tab; <kbd>Ctrl</kbd>+<kbd>,</kbd> moves the focus into them if they
are open, and closes them if the focus is already there (as the panel keys do).
The settings are a panel like the mixer or the Edit panel: drag their tab to an edge of the
score to dock them there, or use **View** → **Move to** ([Move a panel](/getting-started/panels/#move-a-panel)).
On the start page, where no panels are shown, they open as a dialog instead.

Use <kbd>Tab</kbd> and the arrow keys to move between the settings. Every change applies at
once, and Taktloft remembers it for the next time.

The settings come in six groups: **General**, **Appearance**, **Playback**, **Free
instruments** and **Updates** (both on Windows and Linux, in the installed app), and **Keyboard
shortcuts**.

## Language

Taktloft speaks English and German. **System default** follows the language your computer is
set to (English if it is neither); choose **English** or **Deutsch** to use that language
whatever the computer says.

Switching the language reloads the interface: choose the language, then click **Switch now**.
Your open songs, their unsaved changes and their undo history stay as they are; only the window
is drawn again.

## Theme

**Like the system** (the default) follows your system's light or dark setting; **Light** and
**Dark** keep that theme. **Dark, light score** has a dark interface around a score that stays
light, like a printed page. The button in the title bar cycles through the three (Light, Dark,
Dark with a light score) and shows the one it switches to next; the settings show what it chose.

## Accent colour

The colour of the play button, of what is switched on or selected, and of the section names
and the cursor in the score. Choose **red** (the default), **green**, **blue** or **purple**,
or click the rainbow swatch to pick any colour. Taktloft builds all its colours from this one:
the greys get a trace of it, so the window looks of one piece, in the light and the dark theme.
The logo in the title bar and on the start page, and the tab's icon when Taktloft runs in a
browser, take the colour too. The installed app's icon (taskbar, shortcuts, the file in Explorer) is always red, whatever you choose.

Any colour works. Taktloft keeps its hue and strength and sets the brightness itself, so that
text on it and next to it stays readable (it checks the contrast the accessibility guidelines,
WCAG 2.2 AA, ask for). A very light pick such as yellow comes out darker, with dark text on it;
grey gives a graphite look. Red for errors and mute, amber for solo and the playhead, and green
for OK keep their meaning whatever you choose.

## Interface size

Scales the title bar, the transport, the rail, the panels (such as the Edit panel and the mixer), the messages and the status bar, from
80 % to 200 %. 100 %, the default, is a little smaller than versions before it showed as 100 %
(they showed this as 90 %); sizes you chose before are converted, so nothing changes size
on its own. Choose a larger size on a 4K screen or if you sit far from the screen. The
score is not affected; it has its own size (below). **View** → **Save layout as my default**
keeps the size you have now for new songs ([your own default](/getting-started/panels/#your-own-default-and-a-layout-for-each-song)).

At a large size in a small window, the panels beside the score start narrower than usual, so
the score keeps at least two fifths of the room across and down. They don't get narrower than
they need to stay usable: if the score is still cramped, close a panel or switch to the focus
layout (<kbd>F7</kbd>). A menu too long for the window scrolls.

## Score size when a song opens

The zoom a song has when it opens, from 50 % to 400 % (100 % is a little smaller than before:
what older versions showed as 80 %; a size you chose then is converted). **Save layout as my
default** in the View menu sets it to the zoom of the song in front. You can still zoom a song
with <kbd>Ctrl</kbd>+<kbd>+</kbd>, <kbd>Ctrl</kbd>+<kbd>-</kbd> or <kbd>Ctrl</kbd> and the
mouse wheel; <kbd>Ctrl</kbd>+<kbd>0</kbd> returns to the size chosen here. Both the
horizontal view and the page view use it. Changing the setting zooms the open song at once.

Taktloft draws the score sharply on screens with a high pixel density, and follows the scale
factor of your operating system on its own.

## Track names beside the score

Shows the column with the track names at the left of the score
([Track names](/getting-started/views/#track-names)). On by default; the **View** menu has the
same switch.

## Playback

- **Metronome volume**: the same slider as the small one next to the metronome in the
  transport; both move together. Double-click it for 0 dB.
- **Count-in when playback starts**: whether the **Count-in** box in the transport is ticked
  when Taktloft starts.
- **Speed when Taktloft starts**: the speed the transport starts with, from 25 % to 150 %.

Count-in and speed in the transport are for the moment: change them there while you practise,
and Taktloft starts with the values from the settings again next time.

## Free instruments

Whether Surge XT, the free synthesizer Taktloft can download into your plugin folder, is
installed (and which version), with **Download** (with a progress bar and **Cancel**) or
**Remove**, which removes only what Taktloft installed. If another Surge XT is on the computer,
a note says where, because its version may differ ([Install free
instruments](/how-to/install-free-instruments/)).

## Updates

How Taktloft updates itself ([Update Taktloft](/getting-started/install/#update-taktloft)):

- **Check for updates automatically** (on): Taktloft looks for a new version when it starts and
  every few hours, and only tells you with a button in the title bar. Nothing is installed
  until you click **Update and restart**.
- **Also offer pre-releases** (off): versions such as `1.2.0-rc.1`, with new features early and
  maybe rough edges, count as updates too. Switching it on or off looks again at once.

Below the switches, the panel says which version you run, and whether an update is available,
downloading or ready. **Check for updates** looks now. The section only exists in an installed
Taktloft, not in a build from source and not in a browser.

## Keyboard shortcuts

Every keyboard shortcut of Taktloft is listed here, grouped by where it works (in the score,
for the panels, in the track list, the mixer, the Edit panel's tiles and the drum grid), each with
its keys. Type in the search field to find a command by its name or by its key, such as
`loop` or `ctrl+s`.

- **Change a key**: click it, then press the new keys, for example <kbd>Shift</kbd>+<kbd>J</kbd>.
  <kbd>Esc</kbd> cancels; <kbd>Backspace</kbd> or <kbd>Delete</kbd> removes the key.
- **Add a key**: click the **+** after a command's keys and press the keys. A command can have
  several keys; every one of them works.
- **Reset**: a command whose keys you changed is marked *changed* and has a **Reset** button
  that gives it its default keys back. **Reset all shortcuts** does that for every command.

If the keys you press already belong to another command (in the score and for the panels, which
work at the same time), Taktloft says which one. Choose **Use it here instead** to take the
keys from the other command, or **Cancel** to leave both as they are.

Shortcuts follow the same rules as Taktloft's own (see
[Keyboard shortcuts](/reference/keyboard-shortcuts/)): they are matched on the character a key
types, so a shortcut on <kbd>Z</kbd> is the key labelled Z on any keyboard layout. Some keys
can't be shortcuts, and Taktloft tells you why when you press them:

- <kbd>Ctrl</kbd>+<kbd>Alt</kbd> with a letter, digit or sign: on many keyboards that is
  <kbd>AltGr</kbd>, which types characters such as @ and €. <kbd>Ctrl</kbd>+<kbd>Alt</kbd>
  with <kbd>Insert</kbd>, the arrows and similar keys works.
- <kbd>Alt</kbd> with a letter, digit or sign (it types characters on a Mac and on some
  layouts). <kbd>Alt</kbd> with the arrows, <kbd>Page up</kbd> and similar keys works.
- <kbd>Tab</kbd> without <kbd>Ctrl</kbd>, which moves between controls.
- The digits <kbd>0</kbd> … <kbd>9</kbd>, which type fret numbers.

The keys that move inside a list, the mixer, the Edit panel's tiles or the drum grid (the arrows,
<kbd>Enter</kbd>, <kbd>Esc</kbd>, <kbd>Tab</kbd>) are shown for reference and can't be
changed: they work as in every other app, and screen readers rely on them.

Everything that names a key shows yours: the tooltips, the Edit panel, the **View** menu, the
hint in the status bar and the start page. The
[keyboard shortcut reference](/reference/keyboard-shortcuts/) in this handbook lists the
default keys.

**Export …** saves your keys to a file, and **Import …** reads such a file, for example to take
your shortcuts to another computer. Importing replaces the keys you changed with those of the
file; keys in it that break the rules above are left out.
