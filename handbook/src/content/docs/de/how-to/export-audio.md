---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Audio exportieren
description: Den Song, einen Teil davon oder jede Spur als WAV, FLAC, MP3 oder Ogg Vorbis speichern.
source: d3048abb24bc
---

Die Datei klingt wie der Song beim **Abspielen**, mit dem Mixer und allen Effekten.

1. Drücke <kbd>Strg</kbd>+<kbd>E</kbd>.
2. Wähle unter **Was exportiert wird** den Eintrag **Der ganze Song**. Wenn ein Loop an ist, ist zuerst **Der Loop** gewählt.
3. Wähle den **Dateityp**, zum Beispiel **MP3** zum Verschicken.
4. Klicke auf **Exportieren…** und wähle einen Ordner und einen Namen.

Im Fenster siehst du, wann die Datei fertig ist. Um den Export zu stoppen, klicke auf **Abbrechen**.

## Den Dateityp wählen

| Dateityp | Gut für |
|---|---|
| **WAV** | Weiterarbeiten in einem anderen Musikprogramm. Große Dateien |
| **FLAC** | Dieselbe Qualität wie WAV, etwa halb so groß |
| **MP3** | Verschicken. Läuft überall |
| **Ogg Vorbis** | Verschicken. Bessere Qualität als ein gleich großes MP3 |

Mit **Qualität** bestimmst du, wie groß die Datei ist. Nimm bei WAV und FLAC **24 Bit**, wenn du den Song später mischen oder mastern willst.

## Einen Teil des Songs exportieren

1. Wähle die Takte in der Partitur aus oder mach einen [Loop](/de/getting-started/play/#eine-stelle-loopen) daraus.
2. Drücke <kbd>Strg</kbd>+<kbd>E</kbd>.
3. Wähle unter **Was exportiert wird** den Eintrag **Die ausgewählten Takte** oder **Der Loop**. In der Datei erklingt beides nur einmal.

## Eine Datei pro Spur

Um den Song in einem anderen Programm zu mischen, wähle **Eine Datei pro Spur**. Jede Datei hat den Namen ihrer Spur, zum Beispiel `Song - 02 Bass.wav`.

- Eine Spur, die du wegen Mute oder Solo nicht hörst, bekommt keine Datei.
- In den Dateien stecken Sound, Effekte, Lautstärke, Pan und [Automation](/de/how-to/automation/) jeder Spur, dazu die Lautstärke des Masters.
- Es fehlt, was [Busse und FX-Kanäle](/de/how-to/buses-and-sends/) hinzufügen, zum Beispiel ein gemeinsamer Reverb oder der Fader eines Busses. Auch die Effekte des Masters fehlen.
  Zusammen können die Dateien also anders klingen als dein Mix.

## Einen Klick hinzufügen

Hake **Metronom** oder **Vorzähler** an, um den Klick in der Datei zu hören. Bei **Eine Datei pro Spur** bekommt der Klick eine eigene Datei.

## Gut zu wissen

- **Geschwindigkeit:** Die Datei hat das Tempo der Partitur, auch wenn du gerade langsamer übst.
- **Ende:** Die Datei geht nach dem letzten Takt noch ein paar Sekunden weiter, damit Noten und Reverb ausklingen.
- **Dateien mit demselben Namen:** Taktloft fragt, bevor es sie ersetzt. Wenn du den Export abbrichst, bleiben die alten Dateien.
- **Samplerate:** Die Datei hat die Samplerate deines Audiogeräts, meistens 44,1 oder 48&nbsp;kHz. Du
  [kannst sie noch nicht wählen](https://github.com/taktloft/taktloft/issues/396).
- **Übrige Datei:** Wenn Taktloft sich während eines Exports schließt, bleibt manchmal eine Datei `taktloft-….tmp` im Ordner. Du kannst sie löschen.
