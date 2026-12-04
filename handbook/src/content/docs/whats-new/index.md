---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: What's new
description: Changes in each version of Taktloft.
---

## Not released yet

- **Whammy bars from Guitar Pro 6.** `.gpx` files now bring their whammy bar dives and dips;
  they were skipped before ([Bends and whammy bar](/getting-started/inspector/#bends-and-the-whammy-bar)).
- **Audio export**, as in Guitar Pro: **Export audio** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>)
  saves the song as WAV, FLAC, MP3 or Ogg Vorbis, rendered faster than it plays with the mixer,
  sounds, amps, plugins and automation. Export the whole song, the selected bars or the loop,
  as the mix or one file per track, with or without the metronome and the count-in; a progress
  bar shows how far it is, and **Cancel** stops it ([Export audio](/how-to/export-audio/)).
- **Grand staff with a brace**, as in Guitar Pro: a piano's two staves are joined by a brace at
  the start of every system and by their bar lines.
  <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>↑</kbd> and <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>↓</kbd>
  move notes to the staff above or below; Guitar Pro files keep the staff of every note
  ([Move notes to the other staff](/how-to/enter-tab/#move-notes-to-the-other-staff)).
- **Notation per track**, as in Guitar Pro: a guitar or bass shows standard notation, tab or
  both, and a piano a single or a grand staff. Choose it in the Track tab's **Notation**
  section; Guitar Pro 5–8 files bring each track's choice
  ([The Track tab](/getting-started/inspector/#the-track-tab)).
- **Crescendo and decrescendo**, as in Guitar Pro: hairpins over several beats, drawn under the
  staff next to the dynamics and played as a ramp to the dynamic after them. Set them with the
  Note tab's **Crescendo** and **Decrescendo** tiles; Guitar Pro 6–8 files bring theirs
  ([Crescendo and decrescendo](/how-to/enter-tab/#crescendo-and-decrescendo)).
- **Strokes in the score**, as in Guitar Pro: strums (brushes) and arpeggios are arrows left of
  the chord, on the standard notation and the tab; pick strokes are down-bow and up-bow signs
  above the tab. The Note tab's **Strum** group sets all six
  ([Strokes](/how-to/enter-tab/#strokes)).
- **The amp is an insert.** A guitar or bass plays its plain DI signal into its inserts, and its
  amp, **Taktloft Amp**, is the first of them in the mixer: turn it off or remove it to use your
  own amp plugin such as Neural Amp Modeler, or add it to any track or the master with **+**.
  A click on its name opens its settings beside the rack: the preset, **Gain**, **Volume**,
  **Bass**, **Middle** and **Treble**, heard at once and each change one undo step. The DI | Amp
  switch is gone; songs saved with it open with the same sound
  ([The amp](/getting-started/play/#the-amp)).
- **Surge XT, downloaded for you.** Taktloft can download the free synthesizer Surge XT
  (GPL-3.0, by the Surge Synth Team) from the Surge team's release into its own plugin folder,
  where other music programs don't see it. The Windows installer does it unless you untick
  **Download Surge XT**; on Linux, the first start asks (**Download**, **Not now**, **Don't ask
  again**). The instrument picker lists **Surge XT (not installed)** and downloads it when you
  choose it, a song that uses it offers **Download Surge XT**, and **Settings** → **Free
  instruments** downloads or removes it. Every download shows its progress, can be cancelled,
  is checked against a pinned checksum, and leaves nothing behind when it fails ([Install free
  instruments](/how-to/install-free-instruments/)).
- **Drum grid: triplet beats, and no note hidden by the step.** Select beats (click a beat number
  in the ruler) and press <kbd>T</kbd>, or use **Triplet** in the toolbar or the right-click
  menu, to split a beat into eighth or sixteenth triplets; the ruler marks it with a 3 or 6
  bracket. Hits in a triplet beat are written as a whole triplet group; switching back moves the
  hits to the nearest straight tile, or refuses when two would meet. Triplets in imported songs
  show as triplet beats, and the steps 1/12 and 1/24 show the whole grid in triplets. Changing
  the step no longer hides notes: a tile over several notes shows how many, and clearing it
  removes them all ([Triplet beats](/how-to/enter-drums/#triplet-beats)).
- **Drum grid: groups per drum and cymbal, each in its colour.** The lanes stand in groups
  (Crash, China, Splash, Ride, Hi-hat, Toms, Snare, Kick, Percussion) under a header whose band
  runs across the timeline with the group's name in every bar. Click a header (or press
  <kbd>Enter</kbd> on it) to collapse the group: its band then marks every step where one of its
  sounds has a hit. Drag a header (or <kbd>Alt</kbd>+<kbd>Up</kbd>/<kbd>Down</kbd>) to move the
  group; lanes move only within their group. Two toolbar buttons collapse and expand all groups,
  and **Add lane…** lists the sounds by group. The order and which groups are collapsed are
  saved in the song ([Enter drums](/how-to/enter-drums/#the-drum-grid)).
- **Drum grid: General MIDI numbers, double-click, notes without rests between.** Each lane's
  name is followed by its General MIDI number in a lighter font (`Kick  36`), the number you
  type in the tab; **Add lane…** shows the numbers too, finds a sound by its number and no
  longer offers a number that already has a lane, and no two lanes show the same name and
  number. A quick **double-click** on a tile sets or clears its hit at once. Hits now **last
  until the next hit**: four kicks on the quarters are four quarter notes, not sixteenths with
  rests between ([Enter drums](/how-to/enter-drums/)).
- **Tempo marks in the score**, as in Guitar Pro: every tempo change is written above the
  system at its bar or beat (♩ = 120), with its text ("Moderate") and **accel.** or **rit.** for
  gradual changes. The text is imported from Guitar Pro 5 to 8 files and edited in the Bar tab;
  the stylesheet's **Hide tempo** hides the marks
  ([Tempo marks in the score](/how-to/automation/#tempo-marks-in-the-score)).
- **Dynamics in the score**, as in Guitar Pro: *ppp* to *fff* under the standard notation (or
  the tab, or the drum staff) wherever the dynamic changes. <kbd>Alt</kbd>+<kbd>Page up</kbd>
  and <kbd>Alt</kbd>+<kbd>Page down</kbd> make the beats one step louder or softer; the
  stylesheet's **Hide dynamics** hides them ([Dynamics](/how-to/enter-tab/#dynamics)).
- **A stylesheet per song**, as in Guitar Pro: paper, margins, staff size, header and footer
  with fields like `%TITLE%` and `%PAGE%`, and notation switches: hide the rhythm in tab under
  standard notation, hide chord diagrams, show bar numbers. It is saved with the song; **Save
  as my default** gives it to every new song. It is in the Edit panel's Song tab
  ([The stylesheet](/how-to/stylesheet/)).
- **A layout closer to Guitar Pro.** The Edit panel is on the left, the track overview along
  the bottom with the mixer as its second tab. The interface and the score start a little
  smaller: what was 90 % is now the interface's 100 % and what was 80 % is now the score's
  100 %; sizes you had chosen are converted and look as before. Save your own arrangement, size
  and zoom with **View** → **Save layout as my default** for new songs, and every song comes
  back in the layout you left it in, kept for you and not in the file. A profile that already
  has a saved layout keeps it: **View** → **Reset layout** shows the new default
  ([Your own default](/getting-started/panels/#your-own-default-and-a-layout-for-each-song)).
- **A ghost rest at the end slot**, as in Guitar Pro: after the last beat of a bar that isn't
  full, and in an empty bar, a faint rest of the next beat's note value shows in the notation
  and the tab. Type a fret to make it a note, or press <kbd>Enter</kbd> to keep it as a rest.
  The Edit panel's Note tab shows it, and an open song always has a cursor, so the tab never
  says to click a note first ([Enter tab](/how-to/enter-tab/#move-the-cursor)).
- **Scrolling while the song plays keeps following the music** as long as the amber line stays
  in view: scroll up and down between instruments, or within a tall line of the page view, and
  the view still moves on with the music. <kbd>F</kbd> follows playback again after you
  scrolled away ([Scroll while it plays](/getting-started/play/#scroll-while-it-plays)).
- **Linux: playback without dropouts.** Taktloft now plays in blocks of 1024 frames and gets
  real-time priority for its audio threads through rtkit, which most desktops run; before, it
  used a block size PipeWire couldn't keep up with and ran at normal priority, so playback
  stuttered ([Sound on Linux](/getting-started/install/#linux)).
- **Linux: the mixer's faders can be dragged again**; before, a click set them to −∞ and they
  didn't follow the mouse ([Mix the tracks](/getting-started/play/#mix-the-tracks)).
- **Linux: <kbd>Shift</kbd>+wheel scrolls the score up and down** in the horizontal view, as on
  Windows ([Scrolling](/getting-started/views/#scrolling)).
- **The score scrolls along when a drag reaches its edge**: selecting with the mouse (also
  with <kbd>Alt</kbd>) or dragging a note goes on into the bars scrolled into view
  ([Select](/how-to/edit-with-the-mouse/#select)).
- **Playback follows your clicks**: a click on a note in the score or on a bar in the track
  overview while the song plays goes on playing from there, and Stop comes back there
  ([Jump while it plays](/getting-started/play/#jump-while-it-plays)).
- **Double-clicking a song while Taktloft is open** opens it in a new tab of that window instead
  of a second window ([Open songs in tabs](/how-to/several-songs/#open-songs-in-tabs)).
- Changing the song's title in the Edit panel shows the new title at once in the title bar (the
  search field), not only after switching tabs.
- **The drum grid shows the whole song**: a timeline you scroll through, with bar and beat
  numbers on top. It shares the cursor with the score: the grid follows where you click or move
  in the score, and a click in the grid puts the score's cursor on that beat. While the song
  plays, the grid shows the playhead. It starts with a standard kit, ordered like a drum set
  (crashes, ride and bell, hi-hat, three toms, snare, kick; plain sounds only); **Add lane…**
  searches any other sound (type *tom*), and a sound the track's kit lacks joins the kit with
  its first hit. Drag the lanes into the order you like and hide the ones you don't need: the
  setup is saved with the song. A first click focuses a tile, a click on the focused tile sets
  or clears its hit. Drag or <kbd>Shift</kbd>+click to select, then copy, cut, paste or delete
  hits (one undo step each). The wheel scrolls as in the score (<kbd>Shift</kbd>: up and down;
  <kbd>Alt</kbd>: a hit's velocity). Redrawn to match the track overview
  ([Enter drums](/how-to/enter-drums/#the-drum-grid)).
- **Switching back to a long song is quick**: the songs in the other tabs keep their drawn
  score, so a song you switch back to shows at once instead of being laid out and drawn again,
  and a song showing only some of its tracks no longer starts its view over on every switch
  ([Work on several songs](/how-to/several-songs/#switch-between-songs)).
- **One Edit panel instead of the edit palette and the inspector**: four tabs, **Note**,
  **Bar**, **Track** and **Song** (<kbd>Shift</kbd>+<kbd>F1</kbd> … <kbd>F4</kbd>), that follow
  the cursor. The Note tab's tiles show what the selected notes have (note value, voice, dynamic,
  techniques) in the primary colour, with a dashed outline when only some of them have it;
  **More…** opens the rarer techniques in place and **Less…** closes them. The kinds of a
  technique, the bend, the whammy bar, the chord and the lyrics follow below; the bar tools are on
  the Bar tab. The score gets the palette's room. In the focus layout, **More…** opens the Note
  tab over the score ([The Edit panel](/getting-started/inspector/)).
- **Search** (<kbd>Ctrl</kbd>+<kbd>K</kbd>, or a click on the song's title): go to a bar, a
  section or the bar of a lyric, run a command, open a setting of the Edit panel or a preference,
  show a panel or a track. `>`, `@`, `:` and `#` narrow it ([Search](/getting-started/search/)).
- **Track names beside the score**: a column at the left of the score names the track of
  every staff, with a stripe and a line in the track's colour. The names stay in view while
  you scroll down or sideways; the View menu or the settings hide them
  ([Track names](/getting-started/views/#track-names)).
- At a large interface size in a small window, the panels beside the score start narrower so
  the score keeps room, and the View menu and the recent files scroll instead of running off
  the window ([Interface size](/getting-started/settings/#interface-size)).
- **Settings** are a panel now: the gear or <kbd>Ctrl</kbd>+<kbd>,</kbd> opens them floating
  over the window, and they dock like any panel. New in them: the **language** (English or
  German, whatever the computer is set to), the theme (light, dark or like the system), and
  playback defaults (metronome volume, count-in, speed) ([Settings](/getting-started/settings/)).
- **Your own keyboard shortcuts**: every command's keys can be changed, more keys added, and
  reset; a key that is taken already is shown with its command, and keys that would clash with
  <kbd>AltGr</kbd> are refused. Tooltips, the palette and the start page show your keys
  ([Keyboard shortcuts](/getting-started/settings/#keyboard-shortcuts)).
- Track overview: a click on a bar or a track's name now also scrolls the score to that track,
  dragging or <kbd>Shift</kbd>+click selects bars across tracks (loop, copy and so on work on it),
  and an eye on each track shows or hides it in the score
  ([The track overview](/getting-started/panels/#the-track-overview)).
- The score has scrollbars: drag them, click beside the handle, or use the keys once one has the
  focus. They show only when the song doesn't fit ([Scrolling](/getting-started/views/#scrolling)).
- You can scroll freely while the song plays; a **Follow playback** button brings the view back
  to the play cursor ([Scroll while it plays](/getting-started/play/#scroll-while-it-plays)).
- Panels move by drag and drop with fixed places: drop a tab at an edge of the score to dock it
  there, on a panel's title to make a tab, or near a panel's edge to split (two panels at most
  at each side of the score, up to two by two in a separate window). Drag a tab out of the
  window to open it in a window of its own, and drag other panels into that window. Where a
  vertical and a horizontal splitter meet, drag the corner to resize in both directions at once
  ([Move a panel](/getting-started/panels/#move-a-panel)).
- Selecting with the mouse: a drag that starts on a note now selects instead of moving the
  note (<kbd>Ctrl</kbd>+drag moves it), and the rectangle covers the whole height of the
  staves it selects. <kbd>Alt</kbd>+drag selects only the notes inside the rectangle, and
  note effects, the inspector and <kbd>Delete</kbd> then change only those notes
  ([Edit with the mouse](/how-to/edit-with-the-mouse/#select-single-notes)).
- A bend editor: shape a bend point by point on a graph of time and pitch (quarter tones up
  to 3 tones), with presets such as bend, release, bend; also for the whammy bar
  ([Edit bends](/how-to/edit-bends/), <kbd>Shift</kbd>+<kbd>B</kbd>).
- **Start page**: Taktloft now starts on a page with **New song**, **Open file…**, **Demo song**,
  **Restore last session** (when there is one, naming its songs) and your recent songs, instead
  of the demo song or the last session. Closing the last song brings it back. The last session's
  songs, with their unsaved changes, stay on offer until you restore them
  ([the start page](/getting-started/first-song/#the-start-page)).
- A **New** button next to the open button starts a new song, like <kbd>Ctrl</kbd>+<kbd>N</kbd>
  and the **+** after the tabs ([several songs](/how-to/several-songs/#start-a-new-song)).
- Moving and transposing notes as in Guitar Pro: <kbd>Alt</kbd>+<kbd>↑</kbd>/<kbd>↓</kbd> move
  a note to the string above or below at the same pitch, <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>↑</kbd>/<kbd>↓</kbd>
  transpose by a semitone and <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>Page up</kbd>/<kbd>Page down</kbd>
  by an octave, for the cursor's note or the selection; also in the palette's new **Pitch**
  group ([enter tab](/how-to/enter-tab/#move-and-transpose-notes)).
- <kbd>+</kbd> and <kbd>-</kbd> are swapped to match Guitar Pro: <kbd>+</kbd> makes the note
  value shorter, <kbd>-</kbd> longer ([note values](/how-to/enter-tab/#note-values-and-dots)).
- The desktop app is no longer a browser: right-clicking the score no longer opens the
  webview's menu (Back, Reload, Print, …), and browser keys such as <kbd>F5</kbd>,
  <kbd>Ctrl</kbd>+<kbd>R</kbd>, <kbd>Ctrl</kbd>+<kbd>P</kbd> and <kbd>Ctrl</kbd>+<kbd>F</kbd> no
  longer reload, print or search the page. Text fields keep their menu for cut, copy and paste.

- Instrument plugins now play bends, slides, vibrato, the whammy bar and fades: CLAP
  instruments that take MIDI get pitch bend and expression, VST3 instruments get them if they
  map them to a parameter ([Techniques you hear](/getting-started/play/#techniques-you-hear)).
- Volume and pan changes during the song from Guitar Pro files (automation in Guitar Pro 7 and
  8, mix table changes in Guitar Pro 5) are imported as automation lanes and played.
- **Automation** (<kbd>F4</kbd>): a new panel with lanes for the tempo, the master volume and
  every track's volume and pan. Click to add points, drag them, choose the curve between them
  (step, linear, exponential, S-curve), type values, and draw accelerando and ritardando as
  ramps. Copying whole bars takes the automation along, and duplicating or moving a section does
  too. See [automation](/how-to/automation/).
- The mixer's faders and pan knobs follow the automation: they move with the lane while the
  song plays and show its value at the cursor when it is stopped, marked **A**; the control
  itself still sets the trim ([mixer](/getting-started/play/#mix-the-tracks)).
- In the Automation panel the tempo lane selects, moves and deletes several points together
  (<kbd>Shift</kbd>/<kbd>Ctrl</kbd>+click), as one undo step.
- Copy and paste v2: **Paste special** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>M</kbd>) pastes
  only the rhythm, the pitches and frets, the effects and articulations, or the dynamics of a
  copy onto what is already there; repeats a copy or fills a number of bars with it; pastes into
  several tracks at once; for drums, leaves pieces out, clears only the pasted pieces when it
  overwrites, and remaps pieces (hi-hat to ride). Between fretted staves of different tunings and
  between strings and keys you can keep the pitch (Taktloft finds strings and frets, and moves
  notes by octaves into range) or the fret shape; notes on strings the target lacks are left out
  with a message instead of landing on strings that don't exist
  ([Paste special](/how-to/copy-and-paste/#paste-special)).
- Polymeter: a track can have its **own meter** for a range of bars, for example a guitar in 7/8
  over drums in 4/4. In the inspector's **Bar** group, **Meter of this track** makes one over the
  selected bars (the track's notes flow over the new bar lines, split with ties), changes the time
  signature of a local bar, takes it back to the shared meter, and mends a region whose bars no
  longer add up (shown in the warning colour). Cursor keys, typing, copy and paste and the drum
  grid work inside local bars; bars can't be inserted into or partly deleted from a track's own
  meter ([Different meters per track](/how-to/polymeter/)).
- Swing and grooves: a section can have a groove that plays in all tracks: a swing amount (50 to
  75 %, defined like a drum machine's: 66.7 % is the triplet feel) on eighths or sixteenths, and
  one of eight groove templates (laid back, pushed, funk sixteenths, hip-hop, shuffle, bossa nova,
  reggae, rock backbeat) with an amount. Set it in the inspector's new **Groove** group; it goes
  along when a section is duplicated or moved and replaces the bars' triplet feel while playing
  ([Swing and grooves](/how-to/swing-and-grooves/)). Older versions can't open a song with a groove.
- Lyrics: one syllable per note, up to five lines, written under the staff with hyphens
  between the syllables of a word. Type them (<kbd>Shift</kbd>+<kbd>L</kbd>) or paste a whole text
  and spread it over the notes; lyrics of Guitar Pro files are imported and go along with copy and
  paste ([Lyrics](/how-to/lyrics/)). Songs with lyrics are saved in a newer file level.
- Chord diagrams: a beat can show a chord name above the staff, with a small fretboard diagram
  (dots, x and o, first fret, barre, fingers). Every track writes its own chords above its own
  staff. Choose, name from the notes (<kbd>C</kbd>) and edit chords
  in the inspector; chords are imported from Guitar Pro files and go along with copy and paste
  ([Chord diagrams](/how-to/chord-diagrams/)). Songs with chords are saved in a newer file level.
- Bend presets in the inspector (bend, bend and release, pre-bend, pre-bend and release,
  release; ¼ to 3 tones) and whammy-bar presets (dive, dip, hold, release; ½ to 2½ tones)
  ([Bends and the whammy bar](/getting-started/inspector/#bends-and-the-whammy-bar)).
- All guitar techniques are played: bends and the whammy bar, slides (shift and legato, in and
  out), vibrato, trills, tremolo picking, harmonics, and fades, on the guitar sound and on
  SoundFont instruments ([Techniques you hear](/getting-started/play/#techniques-you-hear)).
- Repeats, endings and jumps in the inspector's **Bar** section: how many times a repeat is
  played, which passes an ending is played on, the marks Segno, Segno Segno, Coda, Double Coda
  and Fine, and the jumps D.C., D.S. and D.S.S. (al Fine, al Coda, al Double Coda) and To Coda
  ([Repeats, endings and jumps](/how-to/repeats-and-jumps/)).
- Fixed: a plugin's window closed with its own close button left its button in the mixer (or
  **Show window** in the Sound section) lit, and the next click only turned it off.
- Fixed: the first ending, mark or jump in a song, and a staff's first palm mute, let ring,
  harmonic, vibrato, bend or whammy bar, weren't drawn until the song was opened again.
- Fixed: a track's own bars in another time signature (the demo's 7/8 part) weren't played.
- Fixed: the level meters of a mixer in its own window stayed lit to the top instead of showing
  the levels, and stood still while the Taktloft window was minimised or covered.
- Fixed: on Windows, plugin windows opened behind the Taktloft window.
- Fixed: on Windows, plugin windows stayed behind the Taktloft window when you came back to
  Taktloft from another app.
- Fixed: on Windows, opening a plugin window while the song played made Taktloft stop
  responding, and Windows closed it.

- A new look, the **Studio** layout: the song tabs in a title bar, a transport row with a round
  play button and a display of bar, tempo, time signature and key, and an icon rail that shows
  and hides the panels ([Panels](/getting-started/panels/)).
- The edit palette in clear groups (note values, voice, dynamics, technique, beat, bar,
  edit), with music symbols for note values and dynamics and words for the techniques
  ([The Note tab](/getting-started/inspector/#the-note-tab)).
- The track overview in the same style: the bars as tiles in each track's colour across the
  whole panel, a level meter per track while playing, and a playhead line
  ([The track overview](/getting-started/panels/#the-track-overview)).
- The **focus layout** for practising and quick edits: only the score, with floating bars for
  the tracks and the common note values and techniques. Switch with **Studio | Focus**, the
  View menu or <kbd>F7</kbd> ([The focus layout](/getting-started/panels/#the-focus-layout)).
- Choose an **accent colour** in the settings: red, green, blue or purple, or any colour.
  Every colour of the window and the score is built from it and stays readable
  ([Settings](/getting-started/settings/#accent-colour)).
- The mixer's strips have an **Inserts** rack, like Studio One's console: **+** adds an effect
  plugin, the power button bypasses it, a click on its name shows its window, and rows can be
  dragged into another order ([Add plugins](/getting-started/play/#add-plugins-effects)).
- The **Track overview** panel (<kbd>F9</kbd>), next to the mixer: every track with a grid of
  the bars it plays in, the sections above, and mute, solo and volume per track
  ([Panels](/getting-started/panels/#the-track-overview)).
- Taktloft's own files now end in `.tlft`.
- Several songs in one window, one per tab: **+** or <kbd>Ctrl</kbd>+<kbd>N</kbd> starts a new
  song, opening a file adds a tab, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> switches, <kbd>Ctrl</kbd>+<kbd>W</kbd>
  closes, and tabs can be dragged. Each song keeps its view, mixer and plugins; copy in one and
  paste into another. All tabs come back after a restart
  ([Work on several songs](/how-to/several-songs/)).
- Save and open: **Save** (<kbd>Ctrl</kbd>+<kbd>S</kbd>) and **Save as…**
  (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>) write Taktloft's own `.tlft` files, with
  the mixer, the plugins and the sound choices inside. A Guitar Pro file is never changed.
  Taktloft keeps your work as you type, marks songs with unsaved changes, asks before
  you lose them, and after a crash or a restart brings back your song with its unsaved changes,
  the view and the cursor ([Save and restore](/how-to/save-and-restore/)).
- The inspector edits: song information, a track's name, colour, tuning and capo (the notes keep
  their frets or their pitches), adding and removing tracks, and, for the cursor or the
  selection, note value, dynamic, effects, time and key signature, tempo, sections and repeats
  ([The inspector](/getting-started/inspector/)).
- The **Drum grid** panel: set, clear and shade drum hits on a grid of steps, with a velocity
  per hit ([Enter drums](/how-to/enter-drums/#the-drum-grid)).
- Editing in the score, Guitar Pro style: type frets, note values, dots, triplets, rests, ties,
  voices and effects on the keyboard, add and delete bars, click, drag and rubber-band with the
  mouse, copy, cut and paste (overwrite, insert or merge), and duplicate bars. The edit palette
  has all of it as buttons. See [Enter tab](/how-to/enter-tab/),
  [Edit with the mouse](/how-to/edit-with-the-mouse/) and
  [Copy and paste](/how-to/copy-and-paste/). The shortcut reference is now generated from the
  program's own shortcut list.
- Choose a sound for each track in the inspector's **Sound** section: Automatic, the General
  MIDI sound, the guitar, the drum kit, or any VST3 or CLAP instrument (a
  synthesizer such as Surge XT, or a drum plugin with General MIDI drum notes) with its own
  window. The choice and the plugin's settings are saved with the song ([Choose a
  sound for a track](/how-to/choose-a-sound/), [Install free
  instruments](/how-to/install-free-instruments/)).
- Drums now play the *Taktloft Rock Kit*, a sampled acoustic drum kit made from
  *MuldjordKit3* by Lars Muldjord (CC BY 4.0), with half-open hi-hats, rim shots and chokes
  ([The drum kit](/reference/drum-kit/)). Percussion the kit doesn't have stays on the General
  MIDI sound. The installers include the kit and Taktloft loads it at start;
  `--check-sounds` reports it, and the credits are in
  [Credits and licences](/reference/credits/) and in the installer's `licenses` folder
  ([Install Taktloft](/getting-started/install/)).
- A console mixer: a panel along the bottom with a channel strip per track (insert slots, pan
  knob, mute, solo, a long fader with a scale, the level as a number you can type, a name tape)
  and a master strip ([Mix the tracks](/getting-started/play/#mix-the-tracks)). It replaces the
  small sliders in the track list. While the song plays, every strip has a level meter with
  peak hold and a clip light.
- Panels like Guitar Pro's: an edit palette on the left (empty until editing arrives), an
  inspector on the right with the song, its tracks and the chosen track, and the mixer at the
  bottom. Show and hide them (**View** menu, <kbd>F2</kbd>, <kbd>F6</kbd>, <kbd>F8</kbd>), drag
  them to any side of the score, tab them, float them above the score or open them in their own
  window; Taktloft remembers the arrangement ([Arrange the panels](/getting-started/panels/),
  [The inspector](/getting-started/inspector/)). The track list moved into the inspector. In
  the desktop app, panels can open in their own windows too.
- Playback polish: starting in the middle of a held note, at a loop's start or after the
  count-in now sounds the notes that are still ringing; changes you make while the song
  plays are heard from where the music is; the mixer and the plugins (with their settings)
  are remembered for each song file; and a slider sets the metronome's volume
  ([Play a song](/getting-started/play/)).
- More notation: tremolo picking (slashes on the stem), trills, slap, pop and tap, fades and
  the whammy bar's dips, and no more overlaps: high and low notes get room, labels in a row
  move apart ([Open a song](/getting-started/first-song/)).
- VST3 and CLAP effect plugins on every track and on the master, added, reordered and
  bypassed while the song plays, with their own windows
  ([Add plugins](/getting-started/play/#add-plugins-effects)).
- Settings: make the interface (90 % to 200 %) and the score (the zoom a song opens with, which
  <kbd>Ctrl</kbd>+<kbd>0</kbd> returns to) bigger or smaller, for 4K screens
  ([Settings](/getting-started/settings/)).
- A mixer for every track: mute, solo, volume and pan, and a master volume, in the track list.
  Songs start with the volume and pan from their Guitar Pro file
  ([Mix the tracks](/getting-started/play/#mix-the-tracks)).
- The page view: the song in lines that fill the window, one below the other, next to the
  horizontal view; switch with <kbd>V</kbd> ([The two views](/getting-started/views/)).
- More of the notation is drawn: repeats with endings and jump marks (Segno, Coda, D.C., D.S.,
  Fine), ties, slurs, hammer-ons and pull-offs, slides, tuplet brackets, grace notes, bends,
  vibrato, palm mute, let ring, harmonics, dead and ghost notes, and accents
  ([Open a song](/getting-started/first-song/)).
- Open songs with <kbd>Ctrl</kbd>+<kbd>O</kbd>, the **Open…** button or by dropping a file on
  the window; the desktop app remembers the last songs. Choose which tracks to show in the
  new track list ([Open a song](/getting-started/first-song/)). The score is also redrawn
  sharply when you move the window to a screen with another pixel density.
- Installers for Windows (setup program) and Linux (`.deb`, AppImage), with the sounds
  included ([Install Taktloft](/getting-started/install/)).
- Play songs: repeats, endings and jumps are followed, a line follows the music, with
  metronome, count-in and speed from 25 % to 150 %, and loop a passage of bars
  ([Play a song](/getting-started/play/)).
- Guitars and basses play with Taktloft's own guitar sound instead of the General MIDI
  SoundFont ([Sound](/getting-started/play/#sound)).
- Distorted guitars no longer play clean: electric guitars and basses play through a built-in
  amp and cabinet (clean, crunch, high gain or bass) chosen from the sound in the Guitar Pro
  file ([Sound](/getting-started/play/#sound)).
- The handbook itself.
- Open Guitar Pro 5 files (`.gp5`) and Guitar Pro 6 files (`.gpx`). Drum parts in `.gpx` files
  stay empty for now.
- Open Guitar Pro 7 and 8 files, show tab, standard notation and drums, change frets, undo and
  redo, light and dark theme.
