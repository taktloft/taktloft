---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Mix the tracks
description: Set each track's volume and pan, mute and solo, add effect plugins and set the amp.
sidebar:
  order: 4
---

Press <kbd>F8</kbd> for the **Mixer**: one channel strip per track and the **Master** strip on
the right. Changes are heard at once, also while the song plays, and are saved with the song.

## A channel strip

From top to bottom:

- **Inserts:** the track's effects, in the order they run ([Add effect
  plugins](#add-effect-plugins)). On a guitar or bass the first is its amp,
  [**Taktloft Amp**](#the-amp).
- **Pan**, from far left to far right.
- **M** (mute) silences the track. **S** (solo) plays only the soloed tracks; several can be
  soloed. Hold <kbd>Alt</kbd> and click **S** to replace the solo selection with this channel.
  Soloing a child keeps its path through the bus open. Soloing a bus includes its sources.
  A track that is muted and soloed is heard. Solo doesn't silence the metronome, and
  neither changes which tracks the score shows.
- **The fader:** the track's volume from −∞ to +10 dB, with most of its travel between −20 and
  +10 dB, as on a real desk.
- **The level** as a number: click it and type a value in decibels.
- **The name tape:** click it to go to the track (while the song plays, to where the
  [music is](/getting-started/play/#switch-track-while-it-plays)); the Edit panel shows its
  [Track tab](/getting-started/inspector/#the-track-tab).

The **Master** strip has a fader for everything together and inserts for plugins on the master;
no pan, mute or solo.

The Track tab in the Edit panel shows the same channel strip. Adjust trim, polarity,
inserts, sends or the destination in either place. The other view follows the change.
Use the section buttons in the mixer to hide controls and leave more space for the faders.

## Faders and pan knobs

The same controls are on each strip, beside each track's name at the left of the score
([Track names](/getting-started/views/#track-names)), in the
[track overview](/getting-started/panels/#the-track-overview) and in the Edit panel's Track tab.
They all work alike:

- **Drag** a fader, or drag a pan knob up or down. <kbd>Shift</kbd> or <kbd>Ctrl</kbd> gives
  fine steps; a click on a fader's slot moves it there first.
- **Double-click** (or <kbd>Delete</kbd> on a pan knob) sets 0 dB or the centre.
- **Type an exact value:** right-click the control, or focus it and press the context-menu key
  or <kbd>Shift</kbd>+<kbd>F10</kbd>. In the mixer you can also click the value below the control.
  Type a level (`-6.5`, `-60`, `-inf` for silence) or a
  pan position (`30 L`, `45 R`, `0` or `centre`), then <kbd>Enter</kbd>; <kbd>Esc</kbd> leaves it.
- **With the keyboard:** on a fader <kbd>↑</kbd> and <kbd>↓</kbd> move by half a decibel
  (<kbd>Shift</kbd>: a tenth), <kbd>Page&nbsp;up</kbd> and <kbd>Page&nbsp;down</kbd> by three,
  <kbd>Home</kbd> to +10 dB and <kbd>End</kbd> to −∞. On a pan knob the arrows move by 5 %
  (<kbd>Shift</kbd>: 1 %).

**Automated controls** show an **A**: the track has an [automation](/how-to/automation/) lane for
them. While the song plays they follow the lane; stopped, they show its value at the cursor's
bar. A volume lane is added to the fader, so the fader is your trim; a pan lane replaces the
knob's pan while the song plays. While you hold the control it shows your trim, which is what
you change.

## Level meters

While the song plays, each strip shows a level meter beside its fader: green up to −18 dB,
yellow up to −3 dB, red above. A thin mark holds the highest peak for a moment, and the light
above the meter turns red when the signal reached full scale (it may have distorted); click it
to clear it. Mono strips have one bar. Stereo strips have independent left and right bars,
including the master. The filled LEDs show the RMS level of the samples since the last meter update.
A bright segment follows the sample peak. The second marker and the numeric peak in dBFS
hold the maximum for 1.5 seconds. These readings are taken after the fader.

The small meters beside each track's volume in the [track names](/getting-started/views/#track-names)
and the [track overview](/getting-started/panels/#the-track-overview) fall back gradually too.

## Channel colours and drum buses

Click the colour strip under the name to choose a channel colour. Score headers and the
track overview follow the track colour. Right-click a channel and choose **Colour tabs and
notes** to tint its score too. The fader line is white for tracks, blue for buses and red
for the master. An FX return has a red cap with a black line.

Double-click a drum bus name to reveal the drum grid lanes to its left. Each lane has
a channel strip. Adding a grid lane adds the matching channel. The Rock Kit mixes and meters individual sounds before the drum bus inserts.
With SoundFonts and external instruments the faders adjust the velocity of new notes,
up to the MIDI maximum. Use an instrument's separate audio outputs for post-instrument
mixing and metering.

## Add effect plugins

Each track and the master can run VST3 and CLAP effect plugins (a reverb, an EQ, a compressor,
an amp such as Neural Amp Modeler) in their **Inserts**:

- **+** opens a search over the plugins on your computer. Type part of a name and press
  <kbd>Enter</kbd> for the first match, or pick one. A track has room for eight.
- **Click a plugin's name** to show or hide its own window with its knobs. Plugin windows stay
  in front of Taktloft; close one with its own close button.
- The **power button** (⏻) bypasses a plugin, **×** removes it, and dragging a row changes the
  order; plugins run from top to bottom, before the track's volume and pan.
- **⋯** opens the full list, with **↑** and **↓** to reorder by keyboard and **Add plugin…**.

You can change plugins while the song plays. The plugins, their order, bypass and settings are
saved with the song. A plugin that isn't installed on this computer is left out with a message;
its settings are kept, so it is back once you install it.

Tempo-synced effects follow the song tempo and playback speed. Taktloft sends the current
beat, bar, time signature, loop boundaries and playback state at each block. Enable sync
in the plugin if it offers that option.

**Where Taktloft looks:** on Windows `C:\Program Files\Common Files\VST3` and `…\CLAP`, and
`%LOCALAPPDATA%\Programs\Common\VST3` and `…\CLAP`; on Linux `~/.vst3`, `~/.clap`,
`/usr/lib/vst3`, `/usr/lib/clap` and the same under `/usr/local/lib`. Press **Scan again** after
you install a plugin. To add folders, list them (separated like `PATH`) in the environment
variable `TAKTLOFT_PLUGIN_PATH`, or set `CLAP_PATH` for CLAP.

Instruments (synthesizers, samplers, drum plugins) are a track's sound, not an insert:
[Choose a sound for a track](/how-to/choose-a-sound/).

:::caution
- On Windows, the desktop scans each plugin file and runs each external plugin instance
  in a separate process. Failed files are skipped. A failed effect passes audio through,
  a failed instrument falls silent. Remove and add it again after fixing the cause.
  A scan can time out after 5 seconds and loading after 12 seconds. Large instruments
  or license prompts may need more time. Other platforms still load plugins in the app.
- Each isolated plugin adds 1,024 samples of live delay (about 21 ms at 48 kHz).
  The extra buffer is omitted during offline export. A late worker can briefly drop out.
- Taktloft delays the faster tracks and the click to match the slowest active plugin chain
  before mixing. It can compensate up to 65,536 samples of difference per track. Plugins must
  report their processing latency correctly. A change to lookahead or bypass can briefly
  interrupt the sound as the tracks realign. Master effects delay the whole mix together.
:::

## The amp

Electric guitars and basses play a plain DI signal into their inserts, and the first insert is
**Taktloft Amp**, an amp and cabinet simulation. Its preset comes from the track's sound in the
Guitar Pro file, or from the instrument: clean, crunch, high gain or bass.

Click **Taktloft Amp** in the rack to open its settings:

- **Preset:** clean, crunch, high gain or bass; sets all knobs to its values.
- **Gain** (0 to 10): how hard the amp is driven.
- **Volume** (−24 to +12 dB): its output level.
- **Bass**, **Middle** and **Treble** (0 to 10).

Drag a knob up or down (<kbd>Shift</kbd> for fine steps), or use the arrow keys,
<kbd>Page&nbsp;up</kbd>/<kbd>Page&nbsp;down</kbd>, <kbd>Home</kbd> and <kbd>End</kbd>; a
double-click or <kbd>Delete</kbd> returns to the preset's value. Changes are heard at once, and
each is one undo step.

The amp is an insert like any other: bypass it, remove it, move it, or add it to any track or
the master (**+**, vendor *Taktloft*). To use your own amp plugin instead:
[Use your own amp plugin](/how-to/choose-a-sound/#use-your-own-amp-plugin-nam).

## Buses and sends

Right-click empty mixer space to create a bus or FX return without routing any tracks.
Double-click a bus name to fold its sources or show them again. The same commands are
in the context menu. Folding leaves the audio paths intact.

At the top of each strip, **Trim** adjusts the signal by up to 18 dB in either
direction before the first insert. Double-click to reset. **Ø** reverses the polarity
of both sides. These controls are also available on instrument outputs, buses and Main.

**Ctrl** (Cmd on macOS) adds or removes a strip from the selection. **Shift** selects
a range. Right-click a selected strip to route the whole selection to Main or a bus.
You can name a new bus here or choose an existing one. The output selector below
**Sends** changes a single output. Double-click a bus name to rename it.
A bus can feed another bus. Choices that would create a feedback loop are unavailable.

**New FX channel with sends** creates one return and a send from each selected strip.
The original outputs stay connected. Insert a wet effect on the return. Select an
existing FX channel to add any missing sends without resetting levels.

Use **+** beside **Sends** to send to a bus or an effect's sidechain. Switch each send
between **POST** (default, follows the fader and pan) and **PRE** (after inserts,
before the fader and pan). Click the name to change the send level or disconnect it.
To duck bass with a kick, put a compressor on the bass and send the kick to that
compressor. On a Taktloft compressor choose **External** or leave **Auto** enabled.

## Insert chains

Open **...** next to Inserts. **Save chain** writes a .tlchain file containing the
insert order, plugin states and bypass switches. **Load chain** appends the file's
effects to the strip. Channel trim, polarity, routing and sidechain connections
stay with the song. Only load files you trust. The plugins must be installed locally.

## Instrument outputs

The instrument track plays the first output. Taktloft puts additional audio outputs
directly to its right, in blue. Each has a meter, volume, pan, mute, solo, inserts,
sends and an output selector. Double-click a strip name to change it. Shift-click
the last strip to select a range and right-click to group the channels on one bus.

Assign sounds to the individual outputs **inside the instrument**. A stereo preset
can leave every other output silent. Mono ports take one strip, multichannel ports
are split into pairs. Taktloft reads the port layout at load time. The mix export
includes all active outputs. Track stems capture the first pair only.

When changing instruments, Taktloft keeps matching strip positions. A discontinued
output with inserts stays in the mixer as an effects bus to preserve its chain.

## Limits

The mixer supports 16 buses, 128 additional instrument strips (up to 63 per instance) and 256 routes. An empty rack shows two slots. A populated rack keeps one slot free until all eight are in use. A mix export includes bus processing. Individual track exports are taken before
the buses.

## The panel

The mixer is a panel like any other: drag it to another edge or into its own window
([Arrange the panels](/getting-started/panels/)); a taller panel gives longer faders. The strips
stay in line: every insert rack is as tall as the one with the most effects. <kbd>Tab</kbd>
reaches every control; <kbd>Esc</kbd> returns to the score.

A song you open from a Guitar Pro file starts with the file's volume and pan. Save it as a
Taktloft song to keep your mix ([Save and restore](/how-to/save-and-restore/)).
