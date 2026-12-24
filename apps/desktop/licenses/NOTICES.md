<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Taktloft: licences and credits

Taktloft is free software under the GNU General Public License, version 3 or later
(`GPL-3.0-or-later.txt` in this folder). It comes with the following works by others.

## MuseScore General (sounds)

The SoundFont Taktloft plays songs with, `sounds/MuseScore_General.sf3`, version 0.2 of
13 May 2020, unchanged. It is MuseScore General by S. Christian Collins, based on FluidR3Mono
by Michael Cowgill and FluidR3 by Frank Wen, with instruments by Ethan Winer and Michael
Schorsch. MIT licence; its acknowledgements, copyright notices and licence text are in
`sounds/MuseScore_General_License.md`, next to the SoundFont.

## Taktloft Rock Kit (drum sounds)

The drum kit Taktloft plays drums with, `sounds/Taktloft_Rock_Kit.zip`. Drum samples provided
by DrumGizmo.org. It is made from **MuldjordKit3** by Lars Muldjord (www.muldjord.com),
version 3.0 of 7 August 2018, under the Creative Commons Attribution 4.0 International
License (CC BY 4.0): `CC-BY-4.0.txt` in this folder, and https://creativecommons.org/licenses/by/4.0/

Changes made for Taktloft (by `tools/kitbuild`): the 16 microphone channels were mixed to
stereo; a selection of hits was kept and sorted into velocity layers and alternating hits;
hits were trimmed, long tails were cut and faded out; the kit was set to one level and
converted to 16-bit FLAC; some keys play other hits of the kit, or the same hits changed in
pitch or length, where the original has no sample. The kit is distributed under the same
licence (CC BY 4.0); its own `CREDITS.md` and `KEYMAP.md` are inside the zip.

## Surge XT (downloaded on request, not included)

Taktloft can download the synthesizer **Surge XT** 1.3.4 by the Surge Synth Team
(https://surge-synthesizer.github.io/) into the user's standard plugin folder, from the Surge team's own
release (https://github.com/surge-synthesizer/releases-xt/releases), when the user asks for it
(the instrument picker, a song that needs it, or the settings).
It is free software under the GNU General Public License, version 3 (`GPL-3.0-or-later.txt`
in this folder); its source code is at https://github.com/surge-synthesizer/surge. Taktloft
keeps only the CLAP plugin and its factory data (patches, wavetables, skins, tunings),
unchanged. Surge XT is not part of the Taktloft installers.

## LAME (MP3 export)

The audio export writes MP3 files with LAME (https://lame.sourceforge.io), copyright the LAME
authors, built into the program from the sources in the `mp3lame-sys` crate
(https://github.com/DoumanAsh/mp3lame-sys). LAME is under the GNU Library General Public
License, version 2 or later; as part of Taktloft it is distributed under the GNU General
Public License, version 3 or later (section 3 of the LGPL allows it),
`GPL-3.0-or-later.txt` in this folder.

## libvorbis with aoTuV, and libogg (Ogg Vorbis export)

The audio export writes Ogg Vorbis files with libvorbis and libogg
(https://xiph.org), built into the program from the sources in the `aotuv_lancer_vorbis_sys`
and `ogg_next_sys` crates (https://github.com/ComunidadAylas/vorbis-rs).

aoTuV - Copyright (c) 2003-2021 Aoyumi
Copyright (c) 2002-2020 Xiph.org Foundation

Redistribution and use in source and binary forms, with or without modification, are
permitted provided that the following conditions are met:

- Redistributions of source code must retain the above copyright notice, this list of
  conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright notice, this list of
  conditions and the following disclaimer in the documentation and/or other materials
  provided with the distribution.
- Neither the name of the Xiph.org Foundation nor the names of its contributors may be used
  to endorse or promote products derived from this software without specific prior written
  permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS
OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
FOUNDATION OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE
GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED
AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED
OF THE POSSIBILITY OF SUCH DAMAGE.

## Bravura, Noto Sans and Noto Serif (score symbols and text)

The symbols and numbers in the score are drawn from the fonts Bravura (Steinberg Media
Technologies GmbH), Noto Sans and Noto Serif (The Noto Project Authors), all under the SIL
Open Font License 1.1: `Bravura-OFL.txt` and, for both Noto fonts, `NotoSans-OFL.txt` in this
folder.
