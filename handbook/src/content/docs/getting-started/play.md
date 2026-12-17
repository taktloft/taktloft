---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Play a song
description: Listen to a song, with metronome, count-in and slower speeds.
sidebar:
  order: 3
---

## Start and stop

Press <kbd>Space</kbd> or the round **Play** button. Taktloft plays from the beat the cursor is
on (with a selection, from its first beat); without a cursor, from the first bar on screen. A
beat inside a repeat plays from the first time it comes. An amber line follows the music, and
the view scrolls along.

| Key or button | While stopped | While playing |
| --- | --- | --- |
| <kbd>Space</kbd>, **Play** / **Pause** | Plays from the cursor. | **Pause:** stops, and the cursor stays on the beat that was playing, so the next <kbd>Space</kbd> goes on from there. |
| <kbd>Ctrl</kbd>+<kbd>Space</kbd> | Plays from the start of the song. | **Stop:** stops, and the cursor goes back to where playback started. |
| **Stop** (the square) | | Like <kbd>Ctrl</kbd>+<kbd>Space</kbd>. |
| **Back** (left of Play) | Puts the cursor on the first beat of the song (and clears the selection). | The music goes on from the start of the song. |

<kbd>Space</kbd> and <kbd>Ctrl</kbd>+<kbd>Space</kbd> always mean playback, whatever you
clicked last: a button, a checkbox or a slider in a panel or in the transport row doesn't take
them over. To press a focused button with the keyboard, use <kbd>Enter</kbd>. Only while you
type text (a lyric, a name, a search) or in an open menu or dialog does <kbd>Space</kbd> type
or choose as usual.

Taktloft plays the song as written: repeats, first and second endings, *D.C.*, *D.S.*,
*al Coda* and *al Fine* are followed, and tempo changes, including gradual ones, are heard.
The display next to the Play button shows which bar is playing (and the beats of the
count-in); when the song stops it shows the cursor's bar again, with the tempo, time signature
and key there.

### How long the song is, and where you are

The **Time** cell of the display reads like `0:28 / 1:09`: the time at the playhead while the
song plays, or at the cursor's beat while it is stopped, and how long the whole song plays. It
is the time the song takes when played as written: repeats and jumps are played out and tempo
changes count, so editing the tempo or adding a repeat changes the length. The count-in isn't
part of it, and neither is the **speed**: at half speed the music takes twice as long, but the
cell still shows the song's own time. A song of an hour or more reads `1:02:03`. Hover the cell
for a short explanation.

### Jump while it plays

While the song plays, click a note or a beat in the score, or a bar in the
[track overview](/getting-started/panels/#the-track-overview): the music goes on from there, without stopping. That
place is also where **Stop** (<kbd>Ctrl</kbd>+<kbd>Space</kbd>) now takes the cursor back to.
Dragging to select doesn't jump. <kbd>Ctrl</kbd>+<kbd>→</kbd> jumps to the next bar, and
<kbd>Ctrl</kbd>+<kbd>←</kbd> to the start of the bar the cursor is in; pressed again on that
beat, to the previous bar ([move the cursor](/how-to/enter-tab/#move-the-cursor)).

### Scroll while it plays

While the song plays you can scroll anywhere: with the mouse wheel, the scrollbars or the
cursor keys. As long as the amber line stays in reach, the view keeps scrolling along with the
music:

- In the horizontal view, scrolling up or down to another instrument never stops it. Only
  scrolling sideways past the amber line does: to before it, or so far back that it is near the
  right edge.
- In the page view, you can scroll within the line that plays, for example down to the
  instruments at the bottom of a tall line. When the music goes on to the next line, the view
  moves on with it and shows the same instruments there. Only scrolling so far that the line
  that plays is out of view stops it.

Once you scrolled away, the view stays where you put it, and a **Follow playback** button
appears at the bottom right of the score. Click it or press <kbd>F</kbd> to jump back to the
amber line and scroll along with the music again. Starting playback again also follows it
again.

## Practise

Next to the **Play** button:

- **Speed:** choose from 25 % to 150 % of the written tempo. The pitch stays the same.
- **Metronome:** a click on every beat, louder on the first beat of each bar. It is lit while
  it is on.
- **Count-in:** one bar of clicks before the music starts.
- The slider next to **Metronome** sets how loud the clicks are, from silent to +6 dB;
  double-click it to go back to 0 dB. The level is yours, not the song's: Taktloft remembers
  it for every song.

The settings apply from the next time you press **Play**; the metronome's volume is heard at
once.

When you start in the middle of a held note (a long note, a tie, a note that rings on), you
hear it from where you start, a little quieter the longer it has already been ringing. The
same goes for the start of a loop and for the end of the count-in.

## Loop a passage

To practise a passage again and again:

1. Click the first note, then hold <kbd>Shift</kbd> and click the last note. Or hold
   <kbd>Shift</kbd> and move with the arrow keys. Selecting bars works too. The selection
   takes on the [accent colour](/getting-started/settings/#accent-colour).
2. Press **Loop** or <kbd>L</kbd>. The selection turns amber.
3. Press <kbd>Space</kbd>. Taktloft plays from the first selected note to the end of the last
   selected note and starts again at the first one until you stop. The loop does not have to
   begin or end at a bar line.

Without a selection, **Loop** repeats the whole song: it plays to the last bar and starts
again at the first at once. Press **Loop** again to play on normally; <kbd>Esc</kbd> clears the
selection.

A selection is the cursor on all of its notes at once, so the cursor is never outside the loop:
a click or a key that moves the cursor clears the selection, and the loop becomes the whole
song again. <kbd>Space</kbd> plays from the loop's first note when something is selected, and
from the cursor otherwise. Start before a loop (for example with **Back**) and the music plays
on from there, then repeats the loop once it gets there; start after its end and the music
simply plays to the end of the song.

Turning **Loop** on or off while the song plays does not interrupt it: the music goes on where
it is, and the loop takes effect from there.

## Techniques you hear

Taktloft plays the techniques written in the song, on guitar and bass tracks with its own
guitar sound and on every instrument that plays from the SoundFont:

- **Bends** follow the curve in the song: a bend rises over the note, a pre-bend starts
  already bent, a release comes back down ([bend presets](/getting-started/inspector/#bends-and-the-whammy-bar)).
- **The whammy bar** dips or dives all the notes of its beat, so a chord moves as one.
- **Slides** glide to the next note: a *shift* slide strikes the next note again, a *legato*
  slide does not. A slide in starts a little below or above the note, a slide out leaves the
  note downwards or upwards and fades.
- **Vibrato** sets in a moment after the note starts, about a quarter of a semitone either way.
- **Trills** alternate the note with the trill's fret in sixteenth notes (thirty-seconds on
  notes shorter than a quarter). **Tremolo picking** strikes the note again in eighths,
  sixteenths or thirty-seconds, as many slashes as on the stem.
- **Harmonics** sound their overtone: a natural harmonic on the 12th fret is an octave above
  the open string, on the 7th or 19th fret an octave and a fifth, on the 5th or 24th two
  octaves, on the 4th or 9th two octaves and a major third. An artificial or tapped harmonic is
  an octave above the fretted note, a pinch harmonic an octave and a fifth.
- **Fades** (fade in, fade out, volume swell) change the loudness over the beat.
- **Hairpins** (crescendo, decrescendo) make each beat under them louder or softer, towards the
  dynamic after them ([Crescendo and decrescendo](/how-to/enter-tab/#crescendo-and-decrescendo)).

On the SoundFont, a bent note plays on its own channel of the instrument so that it doesn't
bend the other notes of the track; a track with many bent notes at once may run out of free
channels, and the last bends then move the whole track.

Instrument plugins play all of these too, as MIDI pitch bend and expression (CC 11). A CLAP
instrument that takes MIDI gets them, with the bend range set to 12 semitones either way (RPN 0).
A VST3 instrument gets them only if it maps pitch bend or expression to a parameter (its MIDI
mapping); one that doesn't, plays the notes without bends, slides, vibrato, the whammy bar or
fades. A VST3 instrument bends over its own bend range, usually 2 semitones, so large bends sound
smaller than written unless you set its range to 12 semitones.

## Mix the tracks

The **Mixer** panel (**View** menu, or <kbd>F8</kbd>) is a mixing desk along the bottom of the
window: one channel strip per track, and the **Master** strip on the right, laid out like the
console of a DAW such as Studio One. From top to bottom, a strip has:

- The **Inserts** rack: the track's effects in the order they run (see [Add
  plugins](#add-plugins-effects)). **+** adds one. For a guitar or bass the first is its amp,
  **Taktloft Amp** ([The amp](#the-amp)).
- The **pan** knob, from far left to far right. Drag it up or down, or focus it and use the
  arrow keys (5 % a step, <kbd>Shift</kbd> for 1 %); <kbd>Delete</kbd> or a double-click
  centres it.
- **M** (mute) silences the track. **S** (solo) plays only the soloed tracks; several tracks can
  be soloed at once. A track that is both muted and soloed is heard. The metronome is not
  affected by solo.
- The **fader**, the track's volume from −∞ to +6 dB, with a printed scale. Like on a real
  desk, most of its travel is between −20 and +6 dB. Drag it; a click elsewhere on its slot
  moves it there first. Hold <kbd>Shift</kbd> or <kbd>Ctrl</kbd> while dragging for fine steps. With the fader focused, <kbd>↑</kbd> and
  <kbd>↓</kbd> move it by half a decibel (<kbd>Shift</kbd>: a tenth), <kbd>Page&nbsp;up</kbd> and
  <kbd>Page&nbsp;down</kbd> by three, <kbd>Home</kbd> goes to +6 dB and <kbd>End</kbd> to −∞.
  A double-click returns it to 0 dB.
- The level as a number. **Click it and type** an exact value in decibels (for example
  <kbd>-3.5</kbd>), then press <kbd>Enter</kbd>; <kbd>Esc</kbd> cancels.
- To **type an exact value** for the fader (in dB) or the pan knob (`30 L`, `45 R`, `0`), you
  can also right-click it, or focus it and press the context-menu key or
  <kbd>Shift</kbd>+<kbd>F10</kbd>. A small window opens; <kbd>Enter</kbd> applies the value,
  <kbd>Esc</kbd> leaves it as it was. The same works on the Master fader, in the track
  overview's rows and in the Edit panel's Track tab. A double-click on any of these controls
  sets it back to 0 dB, or to the centre for a pan knob.
- The **name tape** at the foot shows the track's icon and name. Click it to go to the track:
  the cursor moves to it, in the bar it is in now, and the Edit panel shows its
  [Track tab](/getting-started/inspector/#the-track-tab), as a click on a name beside the score
  does.

The strips stay in line: every insert rack is as tall as the one with the most effects (past
about seven a rack scrolls), so the knobs, buttons and faders of all tracks sit at the same
height. In a short panel the faders get shorter, and the level and the name tape always stay
in view.

While the song plays, each strip also shows a **level meter** beside its fader, lined up with
the fader's scale: green up to −18 dB (below full scale), yellow up to −3 dB and red above. The
bar falls back slowly after a loud note, a thin mark holds the highest peak for about a second
and a half, and the small light above the meter turns red when the signal reached full scale
(it was too loud for the output and may have distorted). Click the light to clear it. The
Master strip has one meter for each side, left and right. The meters show peaks, as on a
console, not loudness.

**Automated controls.** A fader or pan knob whose track has an
[automation](/how-to/automation/) lane for it shows an **A** and follows the lane: while the song
plays it moves with the curve, and while it is stopped it shows the value at the bar with the
cursor. A volume lane adds its decibels to the fader (the fader is the trim, 0 dB on the lane means
no change), so the level shown is the sum; a pan lane replaces the knob's pan while the song plays.
While you hold the control, or for a moment after you used the keys, it shows its own setting,
the trim, which is what you change; then it goes back to showing the lane. Without a lane, a
control is as before.

The **Master** strip has no pan, mute or solo; its fader sets the level of everything together,
and its insert slots hold plugins on the master. Press <kbd>Tab</kbd> to reach every control;
<kbd>Esc</kbd> returns to the score. Changes are heard immediately, also while the song plays,
and stay when you press **Play** again. Muting or soloing a track does not change which tracks
the score shows. Make the panel taller and the faders get longer; drag it to another edge, or
into its own window, like [any panel](/getting-started/panels/).

When you open a song for the first time, each track starts with the volume and pan stored in
the Guitar Pro file. Your mixer settings are part of the song: save it (<kbd>Ctrl</kbd>+<kbd>S</kbd>)
and the mix is as you left it when you open the file again, also on another computer. A Guitar Pro
file is never changed; save the song as a Taktloft file to keep the mix ([save and
restore](/how-to/save-and-restore/)). Until then Taktloft keeps the changes for you in case it
closes unexpectedly.

## Add plugins (effects)

Each track, and the master, can run VST3 and CLAP effect plugins (a reverb, an EQ, a
compressor, an amp such as Neural Amp Modeler) after its sound. They sit in the **Inserts**
rack near the top of each strip in the [mixer](#mix-the-tracks):

- **+** in the rack's header opens a search over the plugins on your computer. Type part of a
  name and press <kbd>Enter</kbd> to add the first match, or pick one with the arrow keys or
  the mouse. A track has room for eight.
- Each plugin has a row: the **power button** (⏻) on the left bypasses it (skips it without
  removing it; a bypassed plugin is grey and crossed out), a click on its **name** shows or
  hides the plugin's own window with its knobs, and **×** (when you point at the row) removes
  it. Drag a row onto another to change the order; plugins run from top to bottom, before the
  track's volume and pan.
- **⋯** opens the full list of the channel's plugins, with **↑** and **↓** to move them by
  keyboard, and **Add plugin…**.
- Plugin windows open separately from the Taktloft window, in front of it. On Windows they stay
  in front of it: when you come back to Taktloft from another app, its plugin windows come back
  too, and minimising Taktloft takes them along. Close one with its own close button.
  <kbd>Esc</kbd> closes the search or the list; the focus goes back to the rack.

The **Master effects** section of the Edit panel's **Song** tab has the same list for the master.

You can add, remove, reorder and bypass plugins while the song plays; the change is heard
at once. A reverb or delay keeps ringing for a moment after you press **Pause**.

**The plugins are saved in the song**, like the mixer: their order, bypass and their
own settings (what you turned in their window) come back when you open the saved song again.
The settings go into the song when you change the list or press **Pause**, and when you save. A plugin that is no longer installed is left out, and a message names it;
Taktloft keeps its settings, so it is back when you install the plugin again.

**Where Taktloft looks.** In the standard folders: on Windows `C:\Program Files\Common
Files\VST3` and `…\CLAP` and `%LOCALAPPDATA%\Programs\Common\VST3` and `…\CLAP`; on Linux
`~/.vst3`, `~/.clap`, `/usr/lib/vst3`, `/usr/lib/clap` and the same under `/usr/local/lib`.
Taktloft scans them the first time you open **Add plugin…** and remembers the list; press
**Scan again** after you install a plugin. To look in other folders as well, list them
(separated like `PATH`) in the environment variable `TAKTLOFT_PLUGIN_PATH` before you start
Taktloft, or set `CLAP_PATH` for CLAP.

:::caution
- Plugins run inside Taktloft. A plugin that crashes takes Taktloft down with it; save
  nothing you care about in it. (Running plugins in a separate process is planned.)
- Taktloft doesn't compensate for a plugin's delay yet. A plugin that reports a latency
  (some limiters and linear-phase EQs) shows it in the list's tooltip; the track then sounds
  that much later than the others.
- Only effects are offered here; a synthesizer or sampler is a track's sound instead
  ([Choose a sound for a track](/how-to/choose-a-sound/)).
:::

## The amp

An electric guitar or bass track plays Taktloft's simulated instrument as a plain DI signal, as from a
DI box, into its **Inserts**, and the first insert is its amp: **Taktloft Amp**, Taktloft's
amp and cabinet simulation, with the preset the track's Guitar Pro sound calls for (clean,
crunch, high gain or bass). Acoustic and nylon-string guitars switched to the DI have none. The amp is an insert
like any plugin: the power button turns it off, **×** removes it, you can drag it to another
place, and **+** adds it again (it is first in the list, under the vendor *Taktloft*), also to
other tracks or the master. It counts toward the eight inserts of a track.

Click **Taktloft Amp** in the rack (or **Window** in the **⋯** list) to open its settings
beside the rack:

- **Preset**: clean, crunch, high gain or bass. Choosing one sets all knobs to its values.
- **Gain**: how hard the amp is driven, from 0 to 10; more gain, more distortion.
- **Volume**: the amp's output level, from −24 to +12 dB.
- **Bass**, **Middle** and **Treble**: the amp's tone controls, from 0 to 10.

Each knob shows its value. Drag a knob up or down (<kbd>Shift</kbd> for fine steps), or focus
it with <kbd>Tab</kbd> and use the arrow keys (half a step on a dial, 1 dB on Volume;
<kbd>Shift</kbd> for a tenth of that), <kbd>Page&nbsp;up</kbd> and <kbd>Page&nbsp;down</kbd> for five
steps, <kbd>Home</kbd> and <kbd>End</kbd> for the lowest and highest setting. A double-click or
<kbd>Delete</kbd> puts a knob back to the preset's value. Changes are heard at once, also
while the song plays, without a break in the music, and each change is one step that
<kbd>Ctrl</kbd>+<kbd>Z</kbd> takes back (a drag is one step). <kbd>Esc</kbd> closes the
settings. The amp and its settings are saved in the song.

Songs saved before the amp became an insert open with the sound they had: a track that played
the guitar with amp gets **Taktloft Amp**, one that played the clean guitar gets none.

## Sound

Electric guitar and bass tracks play with Taktloft's own guitar sound: every string is
modelled, and the pickup follows the one stored in the Guitar Pro file. They then play
through a built-in amp with a speaker cabinet, **Taktloft Amp** ([The amp](#the-amp)), set
from the sound stored in the file (its amp and pedals, or else the instrument): clean, crunch,
high gain or bass. A distorted
part therefore sounds distorted, and a clean one stays clean. Acoustic and nylon-string
guitars and the acoustic bass play the SoundFont (Taktloft's guitar sound is an electric
pickup's), but you can switch them to it. Drum tracks play the *Taktloft Rock Kit*, a sampled acoustic rock
kit with several strengths and alternating hits for each drum, so a fast roll doesn't repeat
the same sample. It knows half-open hi-hats, rim shots and cymbal chokes
([The drum kit](/reference/drum-kit/)). Percussion tracks with congas, cowbells and the like,
which the kit doesn't have, keep the General MIDI sounds. Every other instrument plays with
General MIDI sounds from the free *MuseScore General* SoundFont, which comes with the
installers. You can change the sound of any track, also to an *instrument plugin* (a
synthesizer, or a drum plugin such as EZdrummer) with its own window, in the **Sound** section
of the Edit panel's **Track** tab; the choice is saved with the song ([Choose a sound for a
track](/how-to/choose-a-sound/), [Install free instruments](/how-to/install-free-instruments/)).
Effect plugins can be added
([Add plugins](#add-plugins-effects)). If you built Taktloft from source, put the
SoundFont in place first; see
[Install Taktloft](/getting-started/install/#sounds).

:::note
Changes you make to the song while it plays are heard from where the music is, without
stopping it. Notes that are ringing at that moment start again from there.
:::
