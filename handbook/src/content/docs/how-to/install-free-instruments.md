---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Install free instruments
description: Let Taktloft download Surge XT into your plugin folder, or install other free synthesizers and drum plugins.
---

For synthesizers, organs, pianos and other drum kits beyond the built-in sounds, install a VST3
or CLAP instrument and choose it as the track's sound
([Instrument plugins](/how-to/choose-a-sound/#instrument-plugins)). Taktloft downloads one free
synthesizer for you, Surge XT.

## Surge XT, downloaded by Taktloft

*Surge XT* is a free, open-source synthesizer (GPL-3.0) by the Surge Synth Team, with a large
library of patches. To get it:

- **Choose it as a sound:** in a track's **Sound** section, **Instrument plugin…** lists
  **Surge XT (not installed)**. Choose it: Taktloft downloads it (with a progress bar and
  **Cancel**), and the track plays it.
- **Or in the settings:** **Settings → Free instruments → Download**.
- **A song that uses it** on a computer without it shows **Download Surge XT** in the track's
  **Sound** section.

Then choose it like any instrument (type *surge*) and pick a patch in its window.

**What is downloaded:** version 1.3.4, the CLAP plugin with its patches and wavetables, from the
Surge team's own release on GitHub: about 300 MB on Windows and 350 MB on Linux, about 410 MB on
disk. Each file is checked against the size and checksum Taktloft knows before anything is
unpacked. It goes into your standard plugin folder, where other music programs find it too, with
no administrator rights:

- **Windows:** `%LOCALAPPDATA%\Programs\Common\CLAP\Surge XT`
- **Linux:** `~/.clap/Surge XT`

A cancelled or failed download leaves nothing behind, and the message says what went wrong.
Downloads use your system's proxy (the `HTTPS_PROXY` variable, or the Windows proxy setting).

### Your own Surge XT stays yours

Taktloft never changes or removes a Surge XT it didn't install. If you have one, Taktloft finds
it and doesn't offer the download. If you download Taktloft's copy anyway, a note in the
settings says where the other one is: two versions can sound different, and presets saved with
one may not load in the other. A folder named `Surge XT` that Taktloft didn't create is left
alone.

### Remove it

**Settings → Free instruments → Remove** deletes the Surge XT folder Taktloft installed (it
leaves a small `taktloft-download.txt` in it to know which), and nothing else. Uninstalling
Taktloft on Windows keeps it unless you tick **Also remove the plugins Taktloft downloaded**
([Remove Taktloft](/getting-started/install/#remove-taktloft)).

### From a terminal

```sh
taktloft-desktop --fetch-instrument surge-xt    # download it, with the progress
taktloft-desktop --remove-instrument surge-xt   # remove it
taktloft-desktop --list-instruments -           # list what Taktloft installed
```

They print what they do and quit without opening a window (with the AppImage, put the options
after its name; on Windows use the settings). `--fetch-instrument` ends with status 2 when it
installed Surge XT but found another one on the computer.

## Install an instrument yourself

Install any VST3 or CLAP instrument with its installer, or copy its files into a standard
folder, then press **Scan again** in the instrument picker:

- **Windows:** `C:\Program Files\Common Files\VST3` and `…\CLAP`.
- **Linux:** `~/.vst3` and `~/.clap` (make the folders if they don't exist), or `/usr/lib/vst3`
  and `/usr/lib/clap` for a distribution's package.

All the folders Taktloft scans, and how to add others:
[Add effect plugins](/getting-started/mixer/#add-effect-plugins).

Free and open-source instruments for Windows and Linux (check each project's page for its
formats):

- **Surge XT** itself, as VST3 or for macOS:
  [surge-synthesizer.github.io](https://surge-synthesizer.github.io/).
- **Dexed**, an FM synthesizer that loads DX7 sounds.
- **OB-Xf**, a subtractive synthesizer in the style of the Oberheim OB-X.
- **Odin 2**, a polyphonic synthesizer.

**Drum plugins** such as EZdrummer, Superior Drummer or Addictive Drums install the same way;
set them to their General MIDI map ([Drum plugins](/how-to/choose-a-sound/#drum-plugins)).

Taktloft doesn't bundle these instruments: their licences, names and libraries are the makers'
to give. Surge XT is downloaded from the Surge team's own release when you ask.
