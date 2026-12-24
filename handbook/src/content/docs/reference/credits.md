---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Credits and licences
description: The works by others that come with Taktloft, and under which licences.
---

Taktloft is free software under the GNU General Public License, version 3 or later. The
installers carry the licence texts (in the folder `licenses`, next to the program) and the
file `licenses/NOTICES.md` with the same information as this page.

## Sounds

| Work | By | Licence | What it is in Taktloft |
|---|---|---|---|
| *MuseScore General*, version 0.2 | S. Christian Collins, based on FluidR3 by Frank Wen and Michael Cowgill, with instruments by Ethan Winer and Michael Schorsch | MIT | The SoundFont that plays every instrument except guitars, electric basses and the drums. Unchanged. |
| *Taktloft Rock Kit*, made from *MuldjordKit3*, version 3.0 | Lars Muldjord ([muldjord.com](https://www.muldjord.com)); samples provided by [DrumGizmo.org](https://drumgizmo.org) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | The sampled drum kit that comes with the installers. Changed, see below. |

### The Taktloft Rock Kit: what was changed

*MuldjordKit3* is a recording of a rock and metal drum kit with 16 microphones, made for the
DrumGizmo drum sampler. Taktloft's kit is a smaller kit made from it:

- the 16 microphone channels were mixed to stereo (the snare's bottom microphone with its
  polarity inverted, the kick triggers left out);
- a selection of hits per drum and cymbal was kept and sorted into velocity layers, with
  several alternating hits per layer;
- hits were trimmed at the start and the end, long cymbal tails were cut and faded out;
- the whole kit was set to one level and converted to 16-bit FLAC;
- some keys play other hits of the kit, or the same hits changed in pitch or length, where the
  original has no sample of its own (for example the half-open hi-hat).

The changed kit is shared under the same licence, CC BY 4.0. Its zip file contains the
credits again (`CREDITS.md`) and a list of which key plays what (`KEYMAP.md`).

## Downloaded for you, not included

Taktloft can download this instrument into your plugin folder when you ask ([Install free
instruments](/how-to/install-free-instruments/)). It is not part of the installers: it comes
from its makers' own release, unchanged.

| Work | By | Licence | What it is in Taktloft |
|---|---|---|---|
| *Surge XT*, version 1.3.4: the CLAP plugin and its factory data (patches, wavetables, skins, tunings) | The Surge Synth Team ([surge-synthesizer.github.io](https://surge-synthesizer.github.io/)) | GPL-3.0 ([source code](https://github.com/surge-synthesizer/surge)) | A synthesizer to choose as a track's instrument. Downloaded from [their releases](https://github.com/surge-synthesizer/releases-xt/releases) on request; only the CLAP plugin and the data are kept. |

## Libraries in the program

| Work | By | Licence | What it is in Taktloft |
|---|---|---|---|
| *LAME* | The LAME authors ([lame.sourceforge.io](https://lame.sourceforge.io)) | LGPL-2.0-or-later, distributed under the GPL 3 | Writes the MP3 files of the [audio export](/how-to/export-audio/). |
| *libvorbis* with *aoTuV*, *libogg* | Xiph.Org Foundation; aoTuV by Aoyumi ([xiph.org](https://xiph.org)) | BSD-3-Clause | Write the Ogg Vorbis files of the audio export. |

The full licence texts are in `licenses/NOTICES.md` next to the program.

## Fonts

| Work | By | Licence | What it is in Taktloft |
|---|---|---|---|
| *Bravura* | Steinberg Media Technologies GmbH | SIL Open Font License 1.1 | The symbols of the score, also in the PDF files you save. |
| *Noto Sans*, *Noto Serif* | The Noto Project Authors | SIL Open Font License 1.1 | Numbers and text in the score, also in the PDF files you save. |

## Taktloft itself

GNU General Public License, version 3 or later. The source code is the source of truth for
what Taktloft does; the libraries it is built from are checked for compatible licences before
they are added.
