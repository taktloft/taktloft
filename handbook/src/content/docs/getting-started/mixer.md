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
  soloed. A track that is muted and soloed is heard. Solo doesn't silence the metronome, and
  neither changes which tracks the score shows.
- **The fader:** the track's volume from −∞ to +6 dB, with most of its travel between −20 and
  +6 dB, as on a real desk.
- **The level** as a number: click it and type a value in decibels.
- **The name tape:** click it to go to the track (while the song plays, to where the
  [music is](/getting-started/play/#switch-track-while-it-plays)); the Edit panel shows its
  [Track tab](/getting-started/inspector/#the-track-tab).

The **Master** strip has a fader for everything together and inserts for plugins on the master;
no pan, mute or solo.

## Faders and pan knobs

The same controls are on each strip, beside each track's name at the left of the score
([Track names](/getting-started/views/#track-names)), in the
[track overview](/getting-started/panels/#the-track-overview) and in the Edit panel's Track tab.
They all work alike:

- **Drag** a fader, or drag a pan knob up or down. <kbd>Shift</kbd> or <kbd>Ctrl</kbd> gives
  fine steps; a click on a fader's slot moves it there first.
- **Double-click** (or <kbd>Delete</kbd> on a pan knob) sets 0 dB or the centre.
- **Type an exact value:** right-click the control, or focus it and press the context-menu key
  or <kbd>Shift</kbd>+<kbd>F10</kbd>. Type a level (`-6.5`, `-inf` for silence; −60 to +6) or a
  pan position (`30 L`, `45 R`, `0` or `centre`), then <kbd>Enter</kbd>; <kbd>Esc</kbd> leaves it.
- **With the keyboard:** on a fader <kbd>↑</kbd> and <kbd>↓</kbd> move by half a decibel
  (<kbd>Shift</kbd>: a tenth), <kbd>Page&nbsp;up</kbd> and <kbd>Page&nbsp;down</kbd> by three,
  <kbd>Home</kbd> to +6 dB and <kbd>End</kbd> to −∞. On a pan knob the arrows move by 5 %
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
to clear it. The Master strip has a meter for left and right.

The meters show peaks, not loudness: they jump up with each peak and fall back gradually. So do
the small meters beside each track's volume in the [track names](/getting-started/views/#track-names)
and the [track overview](/getting-started/panels/#the-track-overview).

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

**Where Taktloft looks:** on Windows `C:\Program Files\Common Files\VST3` and `…\CLAP`, and
`%LOCALAPPDATA%\Programs\Common\VST3` and `…\CLAP`; on Linux `~/.vst3`, `~/.clap`,
`/usr/lib/vst3`, `/usr/lib/clap` and the same under `/usr/local/lib`. Press **Scan again** after
you install a plugin. To add folders, list them (separated like `PATH`) in the environment
variable `TAKTLOFT_PLUGIN_PATH`, or set `CLAP_PATH` for CLAP.

Instruments (synthesizers, samplers, drum plugins) are a track's sound, not an insert:
[Choose a sound for a track](/how-to/choose-a-sound/).

:::caution
- Plugins run inside Taktloft: a plugin that crashes takes Taktloft down with it. Running them
  in a separate process is on the roadmap ([#293](https://github.com/taktloft/taktloft/issues/293)).
- A plugin's delay (some limiters and linear-phase EQs report one in the list's tooltip) makes
  its track sound that much later; delay compensation is on the roadmap
  ([#236](https://github.com/taktloft/taktloft/issues/236)).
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

## The panel

The mixer is a panel like any other: drag it to another edge or into its own window
([Arrange the panels](/getting-started/panels/)); a taller panel gives longer faders. The strips
stay in line: every insert rack is as tall as the one with the most effects. <kbd>Tab</kbd>
reaches every control; <kbd>Esc</kbd> returns to the score.

A song you open from a Guitar Pro file starts with the file's volume and pan. Save it as a
Taktloft song to keep your mix ([Save and restore](/how-to/save-and-restore/)).
