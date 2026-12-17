---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Arrange the panels
description: Show, hide, move and tear off the panels around the score.
sidebar:
  order: 4
---

Taktloft's window has two layouts: the **Desk**, with every panel around the score for writing
and editing, and **Focus**, with only the score (see [the focus layout](#the-focus-layout)
below). A third button, **Studio**, is already in the title bar but dimmed: that name is kept
for recording your own playing onto the tracks, which comes later. In the Desk:

- The **title bar** at the top holds the tabs of your open songs, the song's name (also the
  [search field](/getting-started/search/), <kbd>Ctrl</kbd>+<kbd>K</kbd>), the
  **Focus | Desk | Studio** switch, the theme button (sun or moon) and the settings (gear).
- The **transport** below it: open and save, undo and redo, the round **Play** button, a
  display with the bar, the time in the song and its length, and the tempo, time signature and
  key at the cursor, **Loop**, **Metronome**,
  **Count-in** and the speed, and on the right the **View** menu, **Page view** and the zoom. In a
  window narrower than 1400 pixels the **View** and **Page view** buttons show only their icons
  (their names appear when you hover them), to keep the transport on one row.
- The **rail** along the left edge has a button for each panel: it is lit while the panel is
  shown. Click it to show the panel (or bring its tab to the front), click a lit one to hide
  it. In a narrow window the rail makes room for the score; the View menu and the keys below
  still reach every panel.
- The score is in the middle, with the **panels** around it. By default:

- The **Edit** panel is on the left (<kbd>F6</kbd>, or <kbd>F2</kbd> for its Note tab): what the
  selected notes have, the bar, the chosen track and the song, in four tabs
  ([the Edit panel](/getting-started/inspector/)), including the track list. The track names are
  at the left of the score ([Track names](/getting-started/views/#track-names)).
- The **Track overview** is along the bottom (<kbd>F9</kbd>), see below, with the
  [**Mixer**](/getting-started/play/#mix-the-tracks) as its second tab (<kbd>F8</kbd>).
- The **Drum grid** and the **Automation** panel (<kbd>F4</kbd>) are not shown at first; open
  them with their keys or the View menu and they are tabbed with the mixer too
  ([enter drums](/how-to/enter-drums/#the-drum-grid), [automation](/how-to/automation/)).

The score is always in the middle and always in the main window. Everything else you can
arrange to suit you; Taktloft remembers the arrangement, and [keeps one for each
song](#your-own-default-and-a-layout-for-each-song).

## The track overview

The **Track overview** lists every track in a row, with a
grid of the song's bars: a bar is a tile in the track's colour where the track plays, and a
plain grey tile where it rests. Every bar has the same size, whatever the song's length or the panel's width: a long song scrolls sideways: with the mouse wheel over the bars, while the wheel over the track names scrolls up and down (<kbd>Shift</kbd> inverts it). The sections
(Intro, Verse, …) are named above it, with the bar numbers. The cursor is an outline around
one tile: its track's bar. While the song plays an amber line marks the bar that sounds.

Click a bar to put the cursor there, on that track: the score scrolls to that bar and that
track's staff. Click a track's name to go to that track in the bar the cursor is in, and to open
the Edit panel's **Track** tab for it. Either click moves the cursor completely: the tab's title
and all its fields are on that track at once. If the track is hidden in the score, it is shown again. While
the song plays, a click on a bar goes on playing from there
([Jump while it plays](/getting-started/play/#jump-while-it-plays)).

To select bars, double-click a bar to select it on its track, drag over bars, across tracks too,
or click a bar and then <kbd>Shift</kbd>+click another. The selection is the one the score uses
(it is drawn there as well), so <kbd>L</kbd> loops it, <kbd>Ctrl</kbd>+<kbd>C</kbd> copies it and
so on. A click without <kbd>Shift</kbd> clears it. Copy and cut take every track you dragged
over, hidden ones too, and a paste puts them back track for track
([Copy all tracks](/how-to/copy-and-paste/#copy-all-tracks)).

The eye at the left of each row shows or hides the track in the score, like the track list in
the Edit panel. At least one track stays visible. Hidden tracks are dimmed in the overview.

Each row also has a small mixer: **M** (mute), **S** (solo), a volume slider (a double-click
sets it to 0 dB), a pan knob (drag it up or down, or use the arrow keys; a double-click centres
it) and, while the song plays, a level meter (green, amber at loud levels, red near clipping).
They are the same settings as in the [mixer](/getting-started/play/#mix-the-tracks).

To set the volume or the pan exactly, right-click the slider or the knob (or focus it and press
the context-menu key or <kbd>Shift</kbd>+<kbd>F10</kbd>). A small window opens with the current
value: type a level in dB (`-6.5`, `-inf` for silence; −60 to +6) or a pan position (`30 L`,
`45 R`, `0` or `centre`), then press <kbd>Enter</kbd> to apply it or <kbd>Esc</kbd> to leave
it as it was. A text that isn't a value is marked and nothing changes.
A double-click on the slider or the knob sets it back to 0 dB or to the centre. The mixer's
fader and pan knob and the Edit panel's Track tab work the same way.

The column left of the grid, with the track names and these controls, is wide enough to read
a track's name. To give it more room or less, drag its right edge (the pointer turns into a
double arrow); a double-click on the edge brings back the standard width. With the keyboard,
<kbd>Tab</kbd> to the edge and press <kbd>←</kbd> or <kbd>→</kbd> (with <kbd>Shift</kbd> in
smaller steps). Taktloft remembers the width for every song.

Rest the pointer on a bar to see its number (*Bar 12*).

**Add a track:** the **+ Add track** button in the corner above the track names opens the
[Add track](/how-to/add-a-track/) dialog; the new track goes to the end of the song.

**The menu of a track:** right-click a track's name (or focus it and press the context-menu key
or <kbd>Shift</kbd>+<kbd>F10</kbd>) to open a menu for that track:

- **Add track below this track** and **Add track above this track** open the Add track dialog;
  the new track goes where you said.
- **Move track up** and **Move track down** move the track one place. They are dimmed for the
  first and the last track.
- **Change instrument…** opens the dialog that gives the track another instrument and keeps its
  notes.
- **Remove track** takes the track out of the song. It is dimmed while only one track is left;
  undo brings the track back.

<kbd>↑</kbd> and <kbd>↓</kbd> choose an entry, <kbd>Enter</kbd> does it and <kbd>Esc</kbd> closes
the menu. More in [Add, move and remove tracks](/how-to/add-a-track/#add-above-or-below-move-and-remove).

## Show and hide

Click a panel's button on the rail, or open the **View** menu in the transport. Each panel has a checkmark; choose it to show or hide
the panel. Panels also have a key (function keys, so they work on every keyboard layout):

| Panel | Key |
|---|---|
| Edit | <kbd>F6</kbd>; <kbd>F2</kbd> shows its Note tab |
| Mixer | <kbd>F8</kbd> |
| Track overview | <kbd>F9</kbd> |
| Automation | <kbd>F4</kbd> |
| Settings | <kbd>Ctrl</kbd>+<kbd>,</kbd> |

Press a key to show the panel and move the focus into it. If the panel is shown but the
focus is elsewhere, the key moves the focus there. Press it once more, while the focus is in
the panel, to hide it again; the focus returns to the score. In a panel, <kbd>Esc</kbd> also
returns to the score. <kbd>Ctrl</kbd>+<kbd>F6</kbd> moves the focus on from the score to each
panel that is shown, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>F6</kbd> goes back. You can give the
panels other keys in the [settings](/getting-started/settings/#keyboard-shortcuts).

## Move a panel

With the mouse, drag a panel's tab. A coloured area shows where it will go; where nothing is
shown, the panel can't go and nothing happens when you let go.

- **At the score:** drop it near the left, right, top or bottom edge of the score to dock it on
  that side. If panels are there already, it joins them as a tab.
- **As a tab:** drop it on another panel's tab strip, next to its title, or on its middle: the
  two share the space as tabs (for example the Edit panel and the track overview in one place).
- **Split a panel:** drop it near an edge of another panel to give each half of the space. The
  sides of the score hold at most two panels, one **above** the other; the top and bottom hold
  at most two, **side by side**. A third panel goes in as a tab.
- **Into a window of its own:** drag the tab out of Taktloft's window and let go there: the panel
  opens in a separate window at that place, on its own (the panels it was tabbed with stay).
  Dragging the empty part of a tab strip takes all its tabs along.

The score itself can't be moved, and nothing can be dropped onto its middle.

**Resize:** drag the line between two areas. Where two lines meet (a T or a cross), a small
square lights up under the pointer and the pointer becomes a four-way arrow: drag it to change
the sizes in both directions at once. When a panel moves, the others keep their size and the
score takes the room that is left.

With the keyboard, use the **View** menu. Below the panel list, **Move *panel* to** applies to
the panel you used last:

- **Left**, **Right**, **Bottom**, **Top** dock it at that edge of the score.
- **Floating in the window** lifts it above the score as a small window you can drag and resize.
- **Separate window** opens it in a window of its own (see below).
- **Window with *panels***, one for each separate window that is open, moves it into that
  window as a tab.

Right-click a panel's tab, or the empty part of its tab strip, for the same choices, **Use whole
width** or **Use whole height** (see below) and **Hide**.

## Where the areas meet

The four areas around the score (left, right, top and bottom) fit together the same way
whichever panels are open and in whatever order you opened or closed them. By default:

- the **bottom** area runs across the whole width of the window,
- the **left** and **right** areas take the rest of the height, above it,
- the **top** area counts least: it sits above the score, between the left and the right area.

Each area can take the whole room in its direction instead. Right-click a panel's tab (or the empty part of its tab strip) in that
area and choose **Use whole height** (left and right areas) or **Use whole width** (top and
bottom areas): the area then runs past the others to the edge of the window. For example, with
**Use whole height** on the Edit panel at the left, it reaches down to the bottom of the window
and the track overview starts beside it. A check mark shows that it is on (the bottom area has
it by default); choose it again to go back to the default. When two areas ask for the same
corner of the window, the one you chose last gets it.

With the keyboard, **View** → **Use whole width** / **Use whole height** below **Move *panel* to**
does the same for the area of the panel you used last. The choice is part of the layout:
Taktloft remembers it, [keeps one for each song](#your-own-default-and-a-layout-for-each-song) and
saves it in your default layout.

## Separate windows

A separate window can hold several panels: drag another panel's tab from the main window into
it and drop it on a panel's title or middle (a tab) or near one of its edges (a split), up to
two by two panels. To bring a panel back, use **Move *panel* to** (**Left**, **Right**, ...) or close the window. With the
keyboard, **View** → **Move *panel* to** → **Window with *panels*** does the same.

A panel in a separate window stays part of Taktloft: it works as before, follows the light or
dark theme and the interface size, and the function keys work in it. Close the window and the
panel returns to where it came from. If a window can't be opened (a pop-up blocker, say), the
panel floats in the main window instead and a message says so.

When you start Taktloft again, panels that were in separate windows come back to where they
were docked before, as if you had closed their windows; open them in their windows again if you
want them there. Closing the main window closes the panel windows too.

Separate windows work in the browser and in the desktop app on Windows and Linux, dragging
panels in and out of them included. If the system can't create the window, the panel floats in
the main window instead, as described above.

## The focus layout

For practising and quick edits, switch to **Focus**: the **Focus | Desk | Studio** switch in the title
bar, **View** → **Focus layout**, or <kbd>F7</kbd>. The score fills the window and the
transport keeps what practising needs: play, the display, **Loop**, **Metronome**,
**Count-in**, the speed, undo, the view and the zoom. The
[track names](/getting-started/views/#track-names) stay beside the score, with each track's
mute, solo, volume and pan. Two small bars float over the score:

- **Tracks**, at the top right: click a track to see only it, or **All tracks**.
- At the bottom, the common note values (half to sixteenth), dot, triplet, rest and tie, and
  palm mute, let ring, hammer-on/pull-off, slide, bend and vibrato. They work like the
  [Edit panel's Note tab](/getting-started/inspector/#the-note-tab), highlight what the note has,
  and the keys keep working in the score. **More…** opens the whole Note tab over the score;
  <kbd>Esc</kbd> closes it.

The panels keep their places. Press <kbd>F7</kbd> or choose **Desk** to bring them back.
Showing a panel (its key, such as <kbd>F8</kbd> for the mixer, or the View menu) goes back to
the Desk by itself. Taktloft remembers the layout for the next time.

## Your own default, and a layout for each song

A layout is the arrangement of the panels, the [interface size](/getting-started/settings/#interface-size)
and the zoom of the score. Taktloft keeps these in three places:

- **Taktloft's own default** is what a new profile starts with: the Edit panel on the left, the
  track overview and the mixer along the bottom, the interface and the score at 100 %.
- **Your default.** Arrange the panels, set the size and the zoom, then choose **View** →
  **Save layout as my default**. Every song that has no layout of its own yet (a new song, a
  file you open for the first time) starts like this. **View** → **Forget my default layout**
  (shown while you have one) takes it back and returns to Taktloft's own default.
- **Each song's own layout.** Taktloft remembers the layout a song was in when you left it
  (switched to another song, closed its tab or closed Taktloft) and brings it back when you
  switch back to the song or open the same file again. It is kept for you on this computer, by
  the file's name, and is not part of the song: sharing a file shares no layout. Only songs
  with a file are remembered across restarts; a new song keeps its layout while its tab is
  open. Switching between open songs rebuilds the panels only if they are arranged differently,
  and leaves the focus layout and separate windows alone (the panels of the song come back when
  the focus layout ends); a song's panel sizes come back when you open it.

## Reset

**View** → **Reset layout** puts the panels, the interface size and the zoom back to your default,
or to Taktloft's own if you have not saved one. Taktloft also does this by itself once if a new
version changes the default layout so much that your saved arrangement no longer fits.
