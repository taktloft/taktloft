---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Mitwirkende und Lizenzen
description: Die Werke anderer, die in Taktloft stecken, und ihre Lizenzen.
source: cc69bd11e7e1
---

Taktloft ist freie Software unter der GNU General Public License, Version 3 oder neuer. Diese Seite nennt die Werke anderer, die in Taktloft enthalten sind.

Die vollständigen Lizenztexte liegen im Ordner `licenses` neben dem Programm. Die Datei `licenses/NOTICES.md` dort enthält dasselbe wie diese Seite, auf Englisch.

## Sounds

| Werk | Von | Lizenz | Was es in Taktloft macht |
|---|---|---|---|
| *MuseScore General*, Version 0.2 | S. Christian Collins, auf Basis von FluidR3 von Frank Wen und Michael Cowgill, mit Instrumenten von Ethan Winer und Michael Schorsch | MIT | Der SoundFont, der alle Instrumente spielt, außer Gitarren, E-Bässen und Drums. Unverändert. |
| *Taktloft Rock Kit*, gemacht aus *MuldjordKit3*, Version 3.0 | Lars Muldjord ([muldjord.com](https://www.muldjord.com)); Samples bereitgestellt von [DrumGizmo.org](https://drumgizmo.org) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | Das gesampelte Drumset, das in den Installern enthalten ist. Verändert, siehe unten. |

### Taktloft Rock Kit: was verändert wurde

*MuldjordKit3* ist die Aufnahme eines Rock- und Metal-Drumsets mit 16 Mikrofonen, gemacht für den Drum-Sampler DrumGizmo. Das Kit von Taktloft ist eine kleinere Version davon.
Das sind die Änderungen:

- **Stereo:** Die 16 Mikrofone sind auf Stereo gemischt. Die Polarität des Mikrofons unter der Snare ist umgedreht. Die Kick-Trigger sind weggelassen.
- **Weniger Hits:** Jede Trommel hat eine Auswahl von Hits, sortiert nach Lautstärke. Jede Lautstärkestufe hat mehrere Hits.
- **Kürzer:** Anfang und Ende jedes Hits sind geschnitten. Lange Becken sind ausgeblendet.
- **Pegel und Format:** Das ganze Kit hat einen einheitlichen Pegel und liegt als FLAC mit 16&nbsp;Bit vor.
- **Ersatz:** Wo es keine Aufnahme gibt, springen andere Hits ein, manche mit anderer Tonhöhe oder Länge. Ein Beispiel ist die halb offene Hi-Hat.

Das veränderte Kit hat dieselbe Lizenz, CC BY 4.0. In seiner Zip-Datei stehen diese Angaben (`CREDITS.md`) und eine Liste der Tasten (`KEYMAP.md`).

## Für dich heruntergeladen, nicht enthalten

Taktloft kann [dieses Instrument herunterladen](/de/how-to/install-free-instruments/), wenn du willst. Es ist nicht im Installer. Es kommt unverändert von seinen Machern.

| Werk | Von | Lizenz | Was es in Taktloft macht |
|---|---|---|---|
| *Surge XT*, Version 1.3.4: das CLAP-Plugin und seine Werksdaten (Patches, Wavetables, Skins, Tunings) | The Surge Synth Team ([surge-synthesizer.github.io](https://surge-synthesizer.github.io/)) | GPL-3.0 ([Quellcode](https://github.com/surge-synthesizer/surge)) | Ein Synthesizer als Instrument für eine Spur. Auf Wunsch von [ihren Releases](https://github.com/surge-synthesizer/releases-xt/releases) geladen. Taktloft behält nur das CLAP-Plugin und die Daten. |

## Bibliotheken im Programm

| Werk | Von | Lizenz | Was es in Taktloft macht |
|---|---|---|---|
| *LAME* | Die LAME-Autoren ([lame.sourceforge.io](https://lame.sourceforge.io)) | LGPL-2.0-or-later, verbreitet unter der GPL 3 | Schreibt die MP3-Dateien beim [Audio-Export](/de/how-to/export-audio/). |
| *libvorbis* mit *aoTuV*, *libogg* | Xiph.Org Foundation; aoTuV von Aoyumi ([xiph.org](https://xiph.org)) | BSD-3-Clause | Schreiben die Ogg-Vorbis-Dateien beim Audio-Export. |

## Schriften

| Werk | Von | Lizenz | Was es in Taktloft macht |
|---|---|---|---|
| *Bravura* | Steinberg Media Technologies GmbH | SIL Open Font License 1.1 | Die Zeichen der Partitur, auch in gespeicherten PDF-Dateien. |
| *Noto Sans*, *Noto Serif* | The Noto Project Authors | SIL Open Font License 1.1 | Zahlen und Text in der Partitur, auch in gespeicherten PDF-Dateien. |

## Taktloft selbst

Taktloft steht unter der GNU General Public License, Version 3 oder neuer. Der [Quellcode ist auf GitHub](https://github.com/taktloft/taktloft). Bevor wir eine Bibliothek einbauen,
prüfen wir, ob ihre Lizenz das erlaubt.
