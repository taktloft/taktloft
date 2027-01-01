---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Mix the tracks
description: Set each track's volume and pan, mute and solo, add effect plugins and set the amp.
sidebar:
  order: 4
---

Press <kbd>F8</kbd> for the **Mixer**: one channel strip per track and the **Master** on the
right. Changes are heard at once, also while the song plays, and are saved with the song.

## The two views

- **Full strips** show everything a channel has on its strip: input, inserts, sends, output,
  pan, **M**, **S**, fader and meter. The mixer shows them when the panel is tall enough for all
  of it; drag its upper edge up or maximise it. Click a block's name at the left (**Input**,
  **Inserts**, **Sends**, **Output**) to fold that block on every strip: the strips then fit in a
  lower panel. Another click shows it again.
- **Compact strips** show pan, **M**, **S**, fader and meter; under the name stands how many
  effects and sends the channel has. The rest of one channel is in the **column** beside them:
  click a channel's name to see it there. The blocks follow the way of the signal, and the line
  beside them shows it.

The buttons at the right of the panel's header:

- **The channel's name** opens and closes the column (compact strips). In a narrow panel the
  column lies over the strips; <kbd>Esc</kbd> closes it.
- **Full strips** switches between the views. It is dimmed while the panel is too low for full
  strips.
- **+ Bus** makes a [bus or an FX channel](/how-to/buses-and-sends/).

The Edit panel's Track tab shows the same column for the cursor's track, under **Level and pan**.

## A channel

In the order of the signal:

- **Input:** **Trim** changes the level by up to 18 dB either way before the first effect, **Ø**
  inverts the polarity.
- **Inserts:** the track's effects, in the order they run ([Add effect
  plugins](#add-effect-plugins)). On a guitar or bass the first is its amp,
  [**Taktloft Amp**](#the-amp).
- **Pan**, from far left to far right. The number beside the knob is the position: click it and
  type one.
- **M** (mute) silences the track. **S** (solo) plays only the soloed tracks; several can be
  soloed, and <kbd>Alt</kbd>+click solos only this one. A track that is muted and soloed is
  heard. Solo doesn't silence the metronome, and neither changes which tracks the score shows.
- **The fader:** the track's volume from −∞ to +10 dB, with most of its travel between −20 and
  +10 dB, as on a real desk. The number under it is the level: click it and type a value. The
  fader's cap shows what the channel is: light with a dark line for a track, with a blue line for
  a bus, red for an FX channel, dark with a red line for the master.
- **Sends** and **Output:** where else the signal goes ([Group tracks with buses and
  sends](/how-to/buses-and-sends/)).

**Click the name** to go to the track (while the song plays, to where the
[music is](/getting-started/play/#switch-track-while-it-plays)); the Edit panel shows its
[Track tab](/getting-started/inspector/#the-track-tab). **Drag the name** to move the channel.
<kbd>Ctrl</kbd>+click and <kbd>Shift</kbd>+click select several channels.

The **Master** has a fader for everything together, an input and inserts; no pan, mute or solo.

**The colour:** each channel has one, in its icon and as the tint of its strip; the score's track
names and the track overview use it too. Click the icon on a strip or in the column to change
it. Right-click a channel and choose **Colour tabs and notes** to tint its score as well.

## Faders and pan knobs

The same controls are on each strip, beside each track's name at the left of the score
([Track names](/getting-started/views/#track-names)), in the
[track overview](/getting-started/panels/#the-track-overview) and in the Edit panel's Track tab.
They all work alike:

- **Drag** a fader, or drag a pan knob up or down. <kbd>Shift</kbd> or <kbd>Ctrl</kbd> gives
  fine steps; a click on a fader's slot moves it there first.
- **Double-click** (or <kbd>Delete</kbd> on a pan knob) sets 0 dB or the centre.
- **Type an exact value:** right-click the control, or focus it and press the context-menu key
  or <kbd>Shift</kbd>+<kbd>F10</kbd>. Type a level (`-6.5`, `-60`, `-inf` for silence), a trim or a
  pan position (`30 L`, `45 R`, `0` or `centre`), then <kbd>Enter</kbd>; <kbd>Esc</kbd> leaves it.
- **With the keyboard:** on a fader <kbd>↑</kbd> and <kbd>↓</kbd> move by half a decibel
  (<kbd>Shift</kbd>: a tenth), <kbd>Page&nbsp;up</kbd> and <kbd>Page&nbsp;down</kbd> by three,
  <kbd>Home</kbd> to +10 dB and <kbd>End</kbd> to −∞. The arrows move
  the trim by half a decibel too (<kbd>Shift</kbd>: a tenth), and a pan knob by 5 %
  (<kbd>Shift</kbd>: 1 %).
- **Undo:** <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes back a whole drag at once, as it does every other
  change in the mixer but mute and solo ([Undo and redo](/how-to/undo-and-redo/)).

**Automated controls** show an **A**: the track has an [automation](/how-to/automation/) lane for
them. While the song plays they follow the lane; stopped, they show its value at the cursor's
bar. A volume lane is added to the fader, so the fader is your trim; a pan lane replaces the
knob's pan while the song plays. While you hold the control it shows your trim, which is what
you change.

## Level meters

While the song plays, each strip shows a level meter beside its fader, one bar for a mono channel
and two for a stereo one, measured after the fader: green up to −18 dB, yellow up to −3 dB, red
above. The bar is the energy (RMS), the thin line above it the highest sample; a second line and
the number above the meter (in dBFS) keep the highest sample for 1.5 seconds. The number is
the louder side's; point at it to see left and right.

The light on top of the meter turns red when the signal reached full scale (it may have
distorted); click it to clear it.

The small meters beside each track's volume in the [track names](/getting-started/views/#track-names)
and the [track overview](/getting-started/panels/#the-track-overview) work the same way.

## Add effect plugins

Each track and the master can run VST3 and CLAP effect plugins (a reverb, an EQ, a compressor,
an amp such as Neural Amp Modeler) in their **Inserts**:

- **+** under **Inserts** opens a search over the plugins on your computer. Type part of a name and press
  <kbd>Enter</kbd> for the first match, or pick one. A track has room for eight.
- **Click a plugin's name** to show or hide its own window with its knobs. Plugin windows stay
  in front of Taktloft; close one with its own close button. [Undo](/how-to/undo-and-redo/#what-is-one-step)
  takes back a knob you turned there.
- The **light** in front of the name (in the column the power button **⏻**) bypasses a plugin,
  **×** removes it. Drag a row, or press <kbd>Alt</kbd>+<kbd>↑</kbd> or
  <kbd>Alt</kbd>+<kbd>↓</kbd> on it, to change the order; you can also drag it to another
  channel. Plugins run from top to bottom, before the volume and pan.
- **⋯** saves all of a channel's effects as a file (**Save chain**: their order, settings and
  bypass) or adds the ones from such a file (**Load chain**). Only load files you trust.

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
  A scan can time out after 5 seconds, loading after 12 seconds, and opening a plugin's window
  or saving and restoring its settings after 30 seconds. Large instruments or license prompts
  may need more time. Other platforms load plugins in the app.
- Each isolated plugin adds 1,024 samples of live delay (about 21 ms at 48 kHz).
  The extra buffer is omitted during offline export. When a plugin
  is late with a block, an effect passes that moment through unprocessed and an instrument
  drops out briefly.
- Taktloft delays the faster tracks and the click to match the slowest active plugin chain
  before mixing. It can compensate up to 65,536 samples of difference per track. Plugins must
  report their processing latency correctly. A change to lookahead or bypass can briefly
  interrupt the sound as the tracks realign. Master effects delay the whole mix together.
  The playhead follows what you hear, and an exported file starts without the delay.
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
double-click or <kbd>Delete</kbd> returns to the preset's value. Changes are heard at once.

The amp is an insert like any other: bypass it, remove it, move it, or add it to any track or
the master (**+**, vendor *Taktloft*). To use your own amp plugin instead:
[Use your own amp plugin](/how-to/choose-a-sound/#use-your-own-amp-plugin-nam).

## The panel

The mixer is a panel like any other: drag it to another edge or into its own window
([Arrange the panels](/getting-started/panels/)); a taller panel gives longer faders. The strips
stay in line: every list of effects is as tall as the longest one. <kbd>Tab</kbd>
reaches every control; <kbd>Esc</kbd> returns to the score.

A song you open from a Guitar Pro file starts with the file's volume and pan. Save it as a
Taktloft song to keep your mix ([Save and restore](/how-to/save-and-restore/)).
