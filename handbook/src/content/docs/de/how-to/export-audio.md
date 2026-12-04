---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Audio exportieren
description: Den Song, einige Takte oder jede Spur als WAV-, FLAC-, MP3- oder Ogg-Vorbis-Datei speichern.
source: 79d6aaa87f03
---

Taktloft macht aus einem Song eine Audiodatei, die so klingt wie beim Abspielen: mit dem Mixer
(Lautstärke, Panorama, Stumm und Solo), dem Klang jeder Spur, den Amps, deinen Plugins und der
Automation. Der Song wird schneller gerendert, als er spielt, ohne das Audiogerät.

## Den Song exportieren

1. Klicke auf **Audio exportieren** (die Schaltfläche mit Datei und Kopfhörer neben
   **Speichern unter…**) oder drücke <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>E</kbd>. Die Suche
   findet es auch: tippe „exportieren“.
2. Wähle das **Format** und seine **Qualität**:

   | Format | Qualität | Wofür |
   |---|---|---|
   | WAV | 16 Bit (CD), 24 Bit, 32 Bit Gleitkomma | Unkomprimiert; für andere Musikprogramme |
   | FLAC | 16 Bit (CD), 24 Bit | Verlustfrei und etwa halb so groß wie WAV |
   | MP3 | 128 bis 320 kbit/s | Spielt überall; zum Teilen |
   | Ogg Vorbis | Qualität 4 bis 10 (etwa 128 bis 500 kbit/s) | Kleiner als MP3 bei gleicher Qualität |

3. Wähle, **was exportiert wird**: **Der ganze Song**, **Die ausgewählten Takte** (vorher in der
   Partitur auswählen) oder **Die Schleife** (wenn die Schleife an ist). Ausgewählte Takte und
   die Schleife spielen einmal, vom ersten bis zum letzten Takt.
4. Wähle die **Dateien**: **Eine Datei: der Mix** oder **Eine Datei pro Spur**.
5. Hake **Metronom** und **Einzähler** an, um die Klicks in der Datei zu hören; beide sind
   zunächst aus.
6. Klicke auf **Exportieren…** und wähle, wo die Datei gespeichert wird und wie sie heißt.

Ein Fortschrittsbalken zeigt, wie weit der Export ist; **Abbrechen** (oder <kbd>Esc</kbd>)
hält ihn an und entfernt, was schon geschrieben war. Danach listet der Dialog die Dateien;
**Schließen** führt zurück zur Partitur. Musik, die gerade spielt, hält beim Start an.

Die Datei geht so lange weiter, wie die letzten Töne klingen: zwei Sekunden nach dem letzten
Takt und länger, solange ein Hall oder Delay noch klingt (bis zu zehn Sekunden mehr).

## Eine Datei pro Spur

Mit **Eine Datei pro Spur** bekommt jede Spur, die im Mix zu hören ist, eine eigene Datei, benannt
nach der gewählten Datei und der Spur: `Song - 01 Lead guitar.wav`, `Song - 02 Bass.wav` und so
weiter. Mit Metronom oder Einzähler bekommen die Klicks auch eine Datei (`Song - Metronom.wav`).
Stummgeschaltete Spuren und Spuren, die ein Solo verstummen lässt, bekommen keine Datei.

Die Datei einer Spur ist die Spur, wie sie in den Mix geht: ihr Klang, ihre Inserts, Lautstärke,
Panorama und Automation sowie die Master-Lautstärke. Die Inserts des Masters formen nur den Mix;
mit Plugins im Master ergeben die Spurdateien zusammen also nicht mehr genau den Mix.

## Gut zu wissen

- Die Abtastrate ist die deines Audiogeräts (meist 44,1 oder 48 kHz), damit jedes Plugin seine
  Einstellungen behält. MP3 kennt nichts über 48 kHz: Audio eines schnelleren Geräts wird auf
  48 kHz umgerechnet.
- Eine 16-Bit-Datei bekommt ein wenig Dither, das übliche Rauschen, das leise Stellen sauber hält.
- Die Abspielgeschwindigkeit des Transports gilt nicht: der Export spielt im notierten Tempo.
- In einem Browser (dem Entwickler-Server) werden die Dateien stattdessen heruntergeladen.
- MP3-Dateien macht LAME, Ogg-Vorbis-Dateien libvorbis (aoTuV), WAV und FLAC Taktloft mit
  eigenen Rust-Bibliotheken ([Danksagungen](/de/reference/credits/)).
