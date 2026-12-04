---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Das Schlagzeug
description: Was das Taktloft Rock Kit spielt, welche Guitar-Pro-Schlagzeugklänge es kennt und wie Abdämpfungen und Ersatzklänge funktionieren.
source: d1d408386f25
---

Schlagzeugspuren spielen das *Taktloft Rock Kit*: ein gesampeltes akustisches Rock-Schlagzeug,
aus den Mikrofonen von *MuldjordKit3* von Lars Muldjord (CC BY 4.0, siehe [Danksagungen und
Lizenzen](/de/reference/credits/)) zu Stereo gemischt. Jede Trommel hat mehrere Anschlagstärken
und abwechselnde Schläge.

Eine Schlagzeugspur spielt das Kit, wenn es geladen ist und die Trommeln hat, die die Spur
benutzt (mindestens 90 % ihrer Noten). Spuren mit vielen anderen Percussion-Klängen (Congas,
Kuhglocken, Shaker …) behalten die General-MIDI-Klänge der SoundFont, ebenso alle Trommeln, wenn
das Kit nicht installiert ist.

## Guitar-Pro-Artikulationen

Guitar Pro 7 kennt mehr Schlagzeugklänge, als General MIDI Noten hat: Rimshot, halboffene
Hi-Hat, abgedämpftes Becken. Taktloft liest sie aus dem Namen der Trommel im Song („Snare (rim
shot)“, „Hi-Hat (half)“, „Ride (choke)“). Das Kit spielt jeden davon; Klänge, die nur General
MIDI kennen (SoundFonts und Instrument-Plugins), bekommen die einfache Note, Abdämpfungen
entfallen dort.

| Guitar-Pro-Trommel | Kit-Taste | General-MIDI-Note | Im Kit |
|---|---|---|---|
| Kick | 35, 36 | 35, 36 | die beiden Bassdrum-Samples |
| Snare (hit) | 38 | 38 | Snare |
| Snare (rim shot) | 91 | 38 | Ersatz: die lautesten Snare-Schläge |
| Snare (side stick) | 37, 31 | 37, 40 | Ersatz: die leisesten Snare-Schläge |
| Hi-Hat (closed) | 42 | 42 | geschlossene Hi-Hat |
| Pedal Hi-Hat | 44 | 44 | Ersatz: die leisesten geschlossenen Schläge |
| Hi-Hat (open) | 46 | 46 | offene Hi-Hat |
| Hi-Hat (half) | 92 | 46 | Ersatz: die offene Hi-Hat, kürzer |
| Toms | 41, 43, 45, 47, 48, 50 | gleich | vier Toms; das höchste und das tiefste der sechs von Guitar Pro sind dieselben Trommeln, höher gestimmt |
| Ride (middle) | 51 | 51 | Ride |
| Ride (edge) | 93 | 51 | Ersatz: die lautesten Ride-Schläge |
| Ride (bell) | 53 | 53 | Ride-Glocke |
| Zweites Ride (edge, middle, bell) | 59, 126, 127 | 59 | das zweite Ride und seine Glocke |
| Crash high, Crash medium, China | 49, 57, 52 | gleich | Crash- und China-Becken |
| Splash | 55 | 55 | Ersatz: das hohe Crash, höher und kürzer |
| Becken (choke) | 94 (Ride), 95 (Splash), 96 (China), 97 (Crash high), 98 (Crash medium), 29 (zweites Ride) | 51, 55, 52, 49, 57, 59 | beendet das Nachklingen des Beckens |

Ein *Ersatz* ist ein Klang, den die Aufnahme des Kits nicht hat und der aus dem nächsten
gemacht wird; gut zum Üben, kein Studioersatz.

## Abdämpfungen

Eine Choke-Note (eine Hand greift das Becken) macht selbst keinen Ton; sie beendet das Becken,
das gerade klingt. Die Hi-Hat tut dasselbe: Ein geschlossener Schlag beendet eine offene Hi-Hat.

## Bearbeiten während der Wiedergabe

Eine Änderung, die du während der Wiedergabe machst, tauscht die neuen Noten an der
Abspielposition ein, und klingende Noten werden kurz ausgeblendet. Ein langes Becken, das in
diesem Moment klingt, wird dadurch abgeschnitten.

## Ein anderes Schlagzeug-Plugin verwenden

Taktloft sendet General-MIDI-Schlagzeugnoten auf Kanal 10 an Instrument-Plugins; die Tabelle
oben nennt sie (Spalte „General-MIDI-Note“).
