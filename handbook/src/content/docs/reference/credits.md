---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Credits and licences
description: The works by others that come with Taktloft, and under which licences.
---

Taktloft is free software under the GNU General Public License, version 3 or later. This page lists the works of other
people that come with it.

You find the full licence texts in the folder `licenses`, next to the program. The file `licenses/NOTICES.md` there has the same
information as this page.

## Sounds

| Work | By | Licence | What it is in Taktloft |
|---|---|---|---|
| *MuseScore General*, version 0.2 | S. Christian Collins, based on FluidR3 by Frank Wen and Michael Cowgill, with instruments by Ethan Winer and Michael Schorsch | MIT | The SoundFont that plays every instrument except guitars, electric basses and the drums. Unchanged. |
| *Taktloft Rock Kit*, made from *MuldjordKit3*, version 3.0 | Lars Muldjord ([muldjord.com](https://www.muldjord.com)); samples provided by [DrumGizmo.org](https://drumgizmo.org) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | The sampled drum kit that comes with the installers. Changed, see below. |

### The Taktloft Rock Kit: what was changed

*MuldjordKit3* is a recording of a rock and metal drum kit with 16 microphones, made for the drum sampler DrumGizmo.
Taktloft's kit is a smaller version of it. These are the changes:

- **Stereo:** the 16 microphones were mixed to stereo. The polarity of the microphone below the snare was inverted. The kick
  triggers were left out.
- **Fewer hits:** a selection of hits was kept for each drum and sorted by loudness. Each level has several hits.
- **Shorter:** the start and the end of each hit were cut. Long cymbals were faded out.
- **Level and format:** the whole kit has one level and was converted to 16-bit FLAC.
- **Replacements:** where there is no recording, other hits are used, some with another pitch or length. An example is the
  half-open hi-hat.

The changed kit has the same licence, CC BY 4.0. Its zip file contains these credits (`CREDITS.md`) and a list of the keys
(`KEYMAP.md`).

## Downloaded for you, not included

Taktloft can [download this instrument](/how-to/install-free-instruments/) if you want it. It is not part of the installer. It
comes unchanged from its makers.

| Work | By | Licence | What it is in Taktloft |
|---|---|---|---|
| *Surge XT*, version 1.3.4: the CLAP plugin and its factory data (patches, wavetables, skins, tunings) | The Surge Synth Team ([surge-synthesizer.github.io](https://surge-synthesizer.github.io/)) | GPL-3.0 ([source code](https://github.com/surge-synthesizer/surge)) | A synthesizer to choose as a track's instrument. Downloaded from [their releases](https://github.com/surge-synthesizer/releases-xt/releases) on request; only the CLAP plugin and the data are kept. |

## Libraries in the program

| Work | By | Licence | What it is in Taktloft |
|---|---|---|---|
| *LAME* | The LAME authors ([lame.sourceforge.io](https://lame.sourceforge.io)) | LGPL-2.0-or-later, distributed under the GPL 3 | Writes the MP3 files of the [audio export](/how-to/export-audio/). |
| *libvorbis* with *aoTuV*, *libogg* | Xiph.Org Foundation; aoTuV by Aoyumi ([xiph.org](https://xiph.org)) | BSD-3-Clause | Write the Ogg Vorbis files of the audio export. |

## Fonts

| Work | By | Licence | What it is in Taktloft |
|---|---|---|---|
| *Bravura* | Steinberg Media Technologies GmbH | SIL Open Font License 1.1 | The symbols of the score, also in the PDF files you save. |
| *Noto Sans*, *Noto Serif* | The Noto Project Authors | SIL Open Font License 1.1 | Numbers and text in the score, also in the PDF files you save. |

## Taktloft itself

Taktloft has the GNU General Public License, version 3 or later. You find its
[source code on GitHub](https://github.com/taktloft/taktloft). Before we add a library, we check that its licence allows this.
