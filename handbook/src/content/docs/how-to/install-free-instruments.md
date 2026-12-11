---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Install free instruments
description: Let Taktloft download Surge XT into your plugin folder, install other free synthesizers, and use drum plugins with Taktloft.
---

Taktloft plays drums with its own kit and everything else with General MIDI sounds. For
synthesizers, organs, pianos and other drum kits, install a VST3 or CLAP instrument and choose
it as the track's sound. Taktloft downloads one for you, Surge XT; the others you download
from their makers.

Guitars and basses play on Taktloft's own guitar engine unless you choose otherwise; it is
made for them, so keep it for guitar and bass parts and use plugins for synth parts.

## Surge XT: downloaded by Taktloft

*Surge XT* is a free, open-source synthesizer (GPL-3.0) by the Surge Synth Team, with a large
library of patches. On Windows and Linux, Taktloft downloads it for you: version 1.3.4, the
CLAP plugin and its factory patches and wavetables, from the Surge team's own release on
GitHub (about 300 MB on Windows and 350 MB on Linux; it takes about 410 MB on disk). Every file
is checked against the size and checksum Taktloft knows for it before anything is unpacked.

It goes into your **standard plugin folder**, the one other music programs scan too, in a folder
of its own with its data beside the plugin (no administrator rights needed):

- **Windows:** `%LOCALAPPDATA%\Programs\Common\CLAP\Surge XT`
- **Linux:** `~/.clap/Surge XT`

So your other music programs find it after their next plugin scan.

**An older Taktloft put it elsewhere?** Versions before this change downloaded Surge XT into
Taktloft's own folder (`%APPDATA%\de.strassan.taktloft\plugins` on Windows,
`~/.local/share/de.strassan.taktloft/plugins` on Linux). Taktloft moves that install into the
standard folder when it starts (or when the installer runs), without downloading it again.

**Taktloft never changes or removes a Surge XT you installed yourself.** If you have another
Surge XT on the computer (in a standard plugin folder, as CLAP or VST3) and Taktloft installs
its own as well, a note names where the other one is: two versions can sound different, and
presets saved with one may not load in the other. Both stay installed; decide yourself which
one to keep. The same goes for other plugins Taktloft may download later. A folder named
`Surge XT` that Taktloft didn't create is left as it is, and Taktloft installs nothing there.

### When it is offered

- **Windows installer:** the welcome page has a box **Download Surge XT (synthesizer, about
  300 MB)**, ticked. Leave it ticked and the installer downloads Surge XT at the end of the
  installation (the details list shows the progress). Untick it and Taktloft won't ask about it
  again. If the download fails, the installation still finishes, and Taktloft asks at its
  first start.
- **First start** (Linux, and Windows when the installer couldn't download it): Taktloft asks
  once: **Download Surge XT, a free synthesizer (about 350 MB)?** **Download** starts it, with
  a progress bar and **Cancel**. **Not now** asks again the next time Taktloft starts; **Don't
  ask again** never asks again.
- **The instrument picker:** in the **Sound** section of a track, **Instrument plugin…** lists
  **Surge XT (not installed)** while it isn't there. Choose it: Taktloft downloads it, shows
  the progress (with **Cancel**), and then the track plays Surge XT.
- **A song that uses it:** a song made with Surge XT on a computer that doesn't have it says
  so in the **Sound** section (the track plays its default sound meanwhile), with a button
  **Download Surge XT**. Once it is in, the song's Surge XT tracks play it again, with the
  patches saved in the song.
- **Settings:** **Free instruments** shows whether Surge XT is installed, with **Download**
  and **Remove**, and the note about another Surge XT on the computer, if there is one.

A cancelled or failed download leaves nothing behind, and the message says what went wrong
(no connection, or a file that isn't the expected one). Downloads go through the proxy your
system is set up with (the `HTTPS_PROXY` variable, or the Windows proxy setting).

### Remove it

**Settings** → **Free instruments** → **Remove** deletes the `Surge XT` folder that Taktloft
installed, and nothing else. Taktloft knows which one that is from a small file
(`taktloft-download.txt`) it leaves in the folder; a Surge XT you installed yourself has none
and is never removed by Taktloft. Uninstalling Taktloft on Windows leaves the plugins it
downloaded, because your other music programs may use them, unless you tick **Also remove the
plugins Taktloft downloaded** on the uninstaller's plugin page, where you can also select each
plugin on its own ([Install](/getting-started/install/)). From a terminal (with the AppImage,
put the options after its name):

```sh
taktloft-desktop --fetch-instrument surge-xt    # download it, with the progress
taktloft-desktop --remove-instrument surge-xt   # remove it
taktloft-desktop --list-instruments -           # list what Taktloft installed
```

Both print what they do and quit without opening a window; Taktloft scans for plugins again
at its next start. `--fetch-instrument` ends with status 2 when it installed Surge XT but found
another one on the computer (it prints where). On Windows, Taktloft has no console window to
print to, so use Settings.

### Use it

In the **Sound** section of a track, choose **Instrument plugin…**, type *surge* and press
<kbd>Enter</kbd>. **Show window** opens its editor, where you pick a patch. What you choose in
its window is saved with the song.

### Install it yourself

On other systems (macOS), or to use the VST3 version or other DAWs, install Surge XT from its
website ([surge-synthesizer.github.io](https://surge-synthesizer.github.io/)) or its releases
page on GitHub:

- **Windows:** its installer puts the VST3 into `C:\Program Files\Common Files\VST3` and the
  CLAP into `C:\Program Files\Common Files\CLAP`.
- **Linux:** the plugins-only download is an archive holding `Surge XT.vst3` and
  `Surge XT.clap` (and `Surge XT Effects` in both formats). Copy `Surge XT.vst3` to `~/.vst3`
  and `Surge XT.clap` to `~/.clap` (make the folders if they don't exist). If your distribution
  packages Surge XT, its package installs them under `/usr/lib/vst3` and `/usr/lib/clap`.

Then press **Scan again** in the instrument picker. Taktloft finds plugins in these standard
folders; to look elsewhere, list the folders in the environment variable
`TAKTLOFT_PLUGIN_PATH` (see [Add plugins](/getting-started/play/#add-plugins-effects)). A Surge
XT you installed yourself counts: Taktloft doesn't offer the download then. If you download it
anyway (**Download** in the settings, or the installer's box), it installs its own copy next
to yours, as described above.

## Other free instruments

These are free and open-source too, with downloads for Windows and Linux on their own sites
(check each project's page for the formats it offers; not all offer both):

- **Dexed**, an FM synthesizer that loads DX7 sounds.
- **OB-Xf**, a subtractive synthesizer in the style of the Oberheim OB-X (it continues OB-Xd).
- **Odin 2**, a polyphonic synthesizer.

Install them as in [Install it yourself](#install-it-yourself): put the VST3 or CLAP file into
the standard folder (or use their installer), press **Scan again**, and choose the plugin as the
track's sound.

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
makers' to give. Surge XT isn't in the installers either: Taktloft downloads it for you from the
Surge team's own release.
:::
