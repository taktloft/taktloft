---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Choose a sound for a track
description: Play a track with Taktloft's own sounds or with an instrument plugin, and open the plugin's window.
---

Choose the track (click its name beside the score or in the mixer), open the **Sound** section
in the Edit panel's [Track tab](/getting-started/inspector/#the-track-tab) and pick an option.
The choice is heard at once and saved with the song; <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes it back.

## The sounds

| Option | For | Default of |
|---|---|---|
| **Taktloft Guitar** | Guitars | Guitars |
| **Taktloft Bass** | Basses | Electric basses |
| **Taktloft Rock Kit** | Drum tracks | Drum tracks |
| **SoundFont** | Every track | Everything else |
| **Instrument plugin…** | Every track | – |

- **Taktloft Guitar** and **Taktloft Bass** are Taktloft's own modelled guitar and bass: every
  string is simulated. What you hear depends on the instrument, and the Sound section says which
  it is:
  - An **electric guitar** or a **bass** plays from its pickup, which follows the Guitar Pro
    file: a plain DI signal into the track's amp,
    [**Taktloft Amp**](/getting-started/mixer/#the-amp).
  - A **steel-string** or **nylon-string guitar** has no pickup and no amp: its strings drive a
    simulated wooden body, the steel-string guitar's bright and full, the nylon-string guitar's
    softer and darker, played with fingers and nails.

  Every track is its own instrument and its own player, tuned and timed a little differently, so
  two tracks playing the same part sound like a part recorded twice, not like one guitar copied.
  The track's [Humanize](/how-to/humanize/) amount scales how much the player varies. The
  acoustic bass starts on the SoundFont but can play Taktloft Bass.
- **Taktloft Rock Kit** is a sampled acoustic rock kit with several strengths and alternating
  hits per drum ([The drum kit](/reference/drum-kit/)). If the kit lacks some of the track's
  drums, the section says how many it has; the others are silent. Percussion tracks (congas,
  cowbells and the like) default to the SoundFont.
- **SoundFont** plays the track's General MIDI sound from *MuseScore General*, which comes with
  Taktloft; see [below](#variations-and-drum-kits-of-the-soundfont).
- **Instrument plugin…** opens a search over the VST3 and CLAP instruments on your computer
  ([Instrument plugins](#instrument-plugins)).

What counts is the instrument, not the staff: a piano with a tab staff plays the SoundFont.

## Variations and drum kits of the SoundFont

When a track plays the **SoundFont**, a list under the option names the sound:

- **Variation:** the instrument and its variations in the SoundFont, such as *Mellow Grand
  Piano* next to *Grand Piano*, or *12-String Guitar* and *Mandolin* next to the steel-string
  guitar. Many instruments have just one.
- **Kit**, on drum tracks: the SoundFont's 37 kits, among them *Standard* (the default),
  *Room*, *Power*, *Electronic*, *TR-808*, *Jazz* and *Brush*.

A variation or kit takes over without stopping the music. To give a track another instrument
altogether, use **Change instrument…**; its notes stay
([Change the instrument of a track](/how-to/add-a-track/#change-the-instrument-of-a-track)).

## Instrument plugins

1. Choose **Instrument plugin…**, type part of a name and press <kbd>Enter</kbd> (or pick one).
   On a drum track, drum plugins are listed first.
2. **Show window** opens the plugin's own window with its knobs and presets.

If the list is empty, install an instrument
([Install free instruments](/how-to/install-free-instruments/)) and press **Scan again**.

- **Saved with the song:** the plugin and the settings you made in its window. On a computer
  without the plugin, the section says so and the track plays its default sound; the settings
  are kept for when the plugin is installed.
- **Changing to or from a plugin while the music plays** starts the music again from the bar it
  was in, because the instruments are built anew.
- **Swells and fades** reach plugins as expression (CC 11) too. If your plugin doesn't follow them,
  connect expression to its volume; it gets full expression before the first note.
- **Techniques** reach plugins as MIDI pitch bend and expression (CC 11). A CLAP instrument gets
  them with a bend range of 12 semitones (RPN 0). A VST3 instrument gets them only if it maps
  pitch bend or expression to a parameter, and bends over its own range, usually 2 semitones:
  set it to 12 for bends to sound as written. Articulation maps for plugins are on the roadmap
  ([#237](https://github.com/taktloft/taktloft/issues/237)).

On Windows, the desktop runs each external instrument in a separate process.
If it fails, that instrument falls silent. Choose it again to reload it. On other
platforms an instrument crash can still close Taktloft.

## Drum plugins

Drum plugins such as EZdrummer, Superior Drummer or Addictive Drums work as a drum track's sound.
Taktloft sends *General MIDI* drum notes on channel 10: kick on 35 and 36, snare on 38, closed
hi-hat on 42 and so on ([the full list](/reference/drum-kit/)). In the plugin:

- Choose its General MIDI map (often called "GM" in its MIDI map or preset menu).
- If kick, snare and hi-hat play the wrong pads, remap the pads to the notes in the list.

Half-open hi-hats and rim shots reach the plugin as the plain hi-hat and snare, and cymbal chokes
aren't sent: General MIDI has no notes for them.

## Use your own amp plugin (NAM)

To play a guitar or bass through an amp plugin such as *Neural Amp Modeler* with a capture of
your amp: bypass or remove the track's **Taktloft Amp** in the mixer, add the plugin to the
track's inserts and load the capture in its window
([Add effect plugins](/getting-started/mixer/#add-effect-plugins)).
