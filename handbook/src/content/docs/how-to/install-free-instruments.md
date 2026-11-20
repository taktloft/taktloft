---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Install free instruments
description: Install Surge XT (and other free synthesizers) on Windows and Linux, and use drum plugins with Taktloft.
---

Taktloft plays drums with its own kit and everything else with General MIDI sounds. For
synthesizers, organs, pianos and other drum kits, install a VST3 or CLAP instrument and choose
it as the track's sound. Taktloft doesn't include any: you download them from their makers.

Guitars and basses play on Taktloft's own guitar engine unless you choose otherwise; it is
made for them, so keep it for guitar and bass parts and use plugins for synth parts.

## Surge XT

*Surge XT* is a free, open-source synthesizer with a large library of patches.

1. Download it from the Surge XT website ([surge-synthesizer.github.io](https://surge-synthesizer.github.io/))
   or its releases page on GitHub, and choose the build for your system.
2. **Windows:** run the installer, and let it install the VST3 and CLAP plugins. The installer
   puts the VST3 into the standard folder `C:\Program Files\Common Files\VST3`
   and the CLAP into `C:\Program Files\Common Files\CLAP`.
3. **Linux:** the plugins-only download is an archive holding `Surge XT.vst3` and
   `Surge XT.clap` (and `Surge XT Effects` in both formats). Copy `Surge XT.vst3` to `~/.vst3`
   and `Surge XT.clap` to `~/.clap` (make the folders if they don't exist). If your distribution
   packages Surge XT, its package installs them under `/usr/lib/vst3` and `/usr/lib/clap`.
4. In Taktloft, open the **Sound** section of a track, choose **Instrument plugin…** and press
   **Scan again**. Taktloft finds plugins in these standard folders; to look elsewhere, list
   the folders in the environment variable `TAKTLOFT_PLUGIN_PATH` (see [Add
   plugins](/getting-started/play/#add-plugins-effects)).
5. Type *surge* in the search and press <kbd>Enter</kbd>. The track now plays Surge XT.
   **Show window** opens its editor, where you pick a patch. Choose the CLAP or the VST3: they
   sound the same.

What you choose in its window is saved with the song.

## Other free instruments

These are free and open-source too, with downloads for Windows and Linux on their own sites
(check each project's page for the formats it offers; not all offer both):

- **Dexed**, an FM synthesizer that loads DX7 sounds.
- **OB-Xf**, a subtractive synthesizer in the style of the Oberheim OB-X (it continues OB-Xd).
- **Odin 2**, a polyphonic synthesizer.

Install them like Surge XT: put the VST3 or CLAP file into the standard folder (or use their
installer), press **Scan again**, and choose the plugin as the track's sound.

## Drum plugins

Commercial drum plugins such as EZdrummer, Superior Drummer or Addictive Drums work as a
drum track's sound. Install the plugin the way its maker describes, make sure it ends up in one
of the VST3 or CLAP folders above, press **Scan again** and choose it for the drum track (drum
plugins are listed first on drum tracks).

Taktloft sends General MIDI drum notes on channel 10, so the plugin should use its General
MIDI map. Notes it doesn't map play nothing, and a kit mapped differently plays the wrong drums.
What to check:

- The plugin's MIDI map or "mapping" setting is General MIDI (often named GM).
- Kick, snare and hi-hat sound at the right pads when you play the song. If not, remap the
  pads to the notes in [The drum kit](/reference/drum-kit/) (the "General MIDI note" column).
- Half-open hi-hats and rim shots reach the plugin as the plain hi-hat and snare, and cymbal
  chokes aren't sent.

:::note
Taktloft doesn't bundle these instruments: their licences, names and sound libraries are the
makers' to give. Whether Surge XT can ship with Taktloft is still open.
:::
