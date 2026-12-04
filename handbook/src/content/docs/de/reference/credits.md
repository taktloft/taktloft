---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Danksagungen und Lizenzen
description: Die Werke anderer, die mit Taktloft ausgeliefert werden, und ihre Lizenzen.
source: 79d6aaa87f03
---

Taktloft ist freie Software unter der GNU General Public License, Version 3 oder neuer. Die
Installer enthalten die Lizenztexte (im Ordner `licenses` neben dem Programm) und die Datei
`licenses/NOTICES.md` mit denselben Angaben wie diese Seite.

## Klänge

| Werk | Von | Lizenz | Was es in Taktloft ist |
|---|---|---|---|
| *MuseScore General*, Version 0.2 | S. Christian Collins, nach FluidR3 von Frank Wen und Michael Cowgill, mit Instrumenten von Ethan Winer und Michael Schorsch | MIT | Die SoundFont, die jedes Instrument außer Gitarren, Bässen und (ab der nächsten Version) Schlagzeug spielt. Unverändert. |
| *Taktloft Rock Kit*, gemacht aus *MuldjordKit3*, Version 3.0 | Lars Muldjord ([muldjord.com](https://www.muldjord.com)); Samples bereitgestellt von [DrumGizmo.org](https://drumgizmo.org) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.de) | Das gesampelte Schlagzeug, das mit den Installern kommt. Verändert, siehe unten. |

### Das Taktloft Rock Kit: was verändert wurde

*MuldjordKit3* ist die Aufnahme eines Rock- und Metal-Schlagzeugs mit 16 Mikrofonen, gemacht für
den Schlagzeug-Sampler DrumGizmo. Für Taktloft hat das Werkzeug `tools/kitbuild` daraus ein
kleineres Kit gebaut:

- Die 16 Mikrofonkanäle wurden zu Stereo gemischt (das untere Snare-Mikrofon mit umgekehrter
  Polarität, die Kick-Trigger weggelassen).
- Pro Trommel und Becken wurde eine Auswahl von Schlägen behalten und in Lautstärkestufen
  einsortiert, mit mehreren abwechselnden Schlägen je Stufe.
- Die Schläge wurden vorn und hinten beschnitten, lange Beckenausklänge abgeschnitten und
  ausgeblendet.
- Das ganze Kit wurde auf einen Pegel gebracht und in 16-Bit-FLAC umgewandelt.
- Einige Tasten spielen andere Schläge des Kits oder dieselben Schläge in anderer Tonhöhe oder
  Länge, wo das Original kein eigenes Sample hat (zum Beispiel die halb offene Hi-Hat).

Das veränderte Kit steht unter derselben Lizenz, CC BY 4.0. Seine Zip-Datei enthält die
Danksagung noch einmal (`CREDITS.md`) und eine Liste, welche Taste was spielt (`KEYMAP.md`).

## Für dich heruntergeladen, nicht enthalten

Taktloft kann dieses Instrument in seinen eigenen Plugin-Ordner laden ([Kostenlose Instrumente
installieren](/de/how-to/install-free-instruments/)). Es steckt nicht in den Installern: Es kommt
unverändert aus dem Release seiner Hersteller.

| Werk | Von | Lizenz | Was es in Taktloft ist |
|---|---|---|---|
| *Surge XT*, Version 1.3.4: das CLAP-Plugin und seine Werksdaten (Klänge, Wavetables, Skins, Stimmungen) | Das Surge Synth Team ([surge-synthesizer.github.io](https://surge-synthesizer.github.io/)) | GPL-3.0 ([Quellcode](https://github.com/surge-synthesizer/surge)) | Ein Synthesizer, den du als Instrument einer Spur wählen kannst. Auf Wunsch aus [ihren Releases](https://github.com/surge-synthesizer/releases-xt/releases) heruntergeladen; behalten werden nur das CLAP-Plugin und die Daten. |

## Bibliotheken im Programm

| Werk | Von | Lizenz | Was es in Taktloft ist |
|---|---|---|---|
| *LAME* | Die LAME-Autoren ([lame.sourceforge.io](https://lame.sourceforge.io)) | LGPL-2.0-or-later, weitergegeben unter der GPL 3 | Schreibt die MP3-Dateien des [Audio-Exports](/de/how-to/export-audio/). |
| *libvorbis* mit *aoTuV*, *libogg* | Xiph.Org Foundation; aoTuV von Aoyumi ([xiph.org](https://xiph.org)) | BSD-3-Clause | Schreiben die Ogg-Vorbis-Dateien des Audio-Exports. |

Die vollständigen Lizenztexte stehen in `licenses/NOTICES.md` neben dem Programm.

## Schriften

| Werk | Von | Lizenz | Was es in Taktloft ist |
|---|---|---|---|
| *Bravura* | Steinberg Media Technologies GmbH | SIL Open Font License 1.1 | Die Symbole der Partitur. |
| *Noto Sans* | The Noto Project Authors | SIL Open Font License 1.1 | Zahlen und Text in der Partitur. |

## Taktloft selbst

GNU General Public License, Version 3 oder neuer. Maßgeblich dafür, was Taktloft tut, ist der
Quellcode; die Bibliotheken, aus denen es gebaut ist, werden vor dem Aufnehmen auf kompatible
Lizenzen geprüft.
