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

## Bravura and Noto Sans (score symbols and text)

The symbols and numbers in the score are drawn from the fonts Bravura (Steinberg Media
Technologies GmbH) and Noto Sans (The Noto Project Authors), both under the SIL Open Font
License 1.1: `Bravura-OFL.txt` and `NotoSans-OFL.txt` in this folder.
