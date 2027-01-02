---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Install free instruments
description: Get more sounds with Surge XT and other free instruments.
---

You can add more sounds, such as synthesizers, to Taktloft. For this, you install an **instrument plugin**, a small program that
makes sounds inside Taktloft. Taktloft can download one for you: **Surge XT**, a free synthesizer with many sounds.

## Get Surge XT

1. Put the cursor on the track.
2. On the **Track** tab of the **Edit** panel (<kbd>Shift</kbd>+<kbd>F3</kbd>), under **Sound**, click
   **Instrument plugin…**.
3. Click **Surge XT (not installed)**. The download starts. It is about 300 MB on Windows and 350 MB on Linux.
4. When the download is done, the track plays Surge XT. Choose a sound in
   [its window](/how-to/instrument-plugins/).

You can also download it in the [settings](/getting-started/settings/), under **Free instruments**.

If you open a song that needs Surge XT and you don't have it, click **Download Surge XT** under **Sound**.

### Where it is

Surge XT needs about 410 MB. Your other music programs can use it too. You don't need administrator rights.

- **Windows:** `%LOCALAPPDATA%\Programs\Common\CLAP\Surge XT`
- **Linux:** `~/.clap/Surge XT`

Taktloft downloads version 1.3.4 from the makers of Surge XT and checks that the files are right. If
your network uses a proxy, the download uses the one from Windows or from the variable `HTTPS_PROXY`.

### If you already have Surge XT

Taktloft uses yours and never changes it. If you download it here too, you have two versions. They can sound different.

### Remove it

In the settings, under **Free instruments**, click **Remove**. Only the Surge XT that Taktloft downloaded is deleted.

If you [remove Taktloft](/getting-started/install/#remove-taktloft), Surge XT stays. On Windows, the uninstaller can remove it too.

### In a terminal

On Linux, you can do the same with commands:

```sh
taktloft-desktop --fetch-instrument surge-xt    # download it
taktloft-desktop --remove-instrument surge-xt   # remove it
taktloft-desktop --list-instruments -           # list what Taktloft downloaded
```

For the AppImage, write its name instead of `taktloft-desktop`.

## Install another instrument

Taktloft can use instruments in the formats **VST3** and **CLAP**.

1. Install the instrument with its own installer.
2. Under **Sound**, click **Instrument plugin…**, then **Scan again**.
3. Choose the instrument.

If it has no installer, copy its files into one of these folders first:

| System | VST3 | CLAP |
|---|---|---|
| Windows | `C:\Program Files\Common Files\VST3` | `C:\Program Files\Common Files\CLAP` |
| Linux | `~/.vst3` | `~/.clap` |

To use other folders, see [Add effect plugins](/how-to/effect-plugins/).

These instruments are free:

- **[Surge XT](https://surge-synthesizer.github.io/)**, also as VST3
- **Dexed**, a synthesizer that can load sounds of the Yamaha DX7
- **OB-Xf**, a synthesizer that sounds like the Oberheim OB-X
- **Odin 2**, a synthesizer with many kinds of sounds

For drums, such as EZdrummer or Superior Drummer, see [Drum plugins](/how-to/instrument-plugins/#drum-plugins).
