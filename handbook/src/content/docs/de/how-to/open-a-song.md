---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Einen Song öffnen
description: Songs von Taktloft und Dateien von Guitar Pro, MuseScore, TuxGuitar, MIDI und MusicXML öffnen.
source: ff3d50ed0da9
---

Drücke <kbd>Strg</kbd>+<kbd>O</kbd> und wähle eine Datei. Du kannst eine Datei auch ins Fenster ziehen. Taktloft öffnet
seine eigenen Songs (`.tlft`) und [Dateien anderer Programme](/de/reference/file-formats/), zum Beispiel von Guitar Pro.
Jeder Song bekommt [seinen eigenen Reiter](/de/how-to/several-songs/).

Einen Song, den du schon einmal offen hattest, findest du unter **Zuletzt** neben dem Ordner-Knopf.

## Die Startseite

Du siehst die Startseite, wenn du Taktloft startest oder den letzten Song schließt. Um zu ihr zurückzukommen, klicke oben
links auf das Logo. Deine Songs bleiben offen.

- **Neuer Song** (<kbd>Strg</kbd>+<kbd>N</kbd>) legt einen leeren Song mit einer Gitarrenspur an.
- **Datei öffnen …** (<kbd>Strg</kbd>+<kbd>O</kbd>) öffnet eine Datei.
- **Demo-Song** öffnet [einen fertigen Rocksong](/de/getting-started/first-song/) zum Ausprobieren.
- **Letzte Sitzung wiederherstellen** holt die Songs zurück, die offen waren, auch mit
  [ungespeicherten Änderungen](/de/how-to/save-and-restore/#deine-arbeit-zurückholen). Den Knopf gibt es nur, wenn es
  etwas zurückzuholen gibt.
- **Zuletzt geöffnete Songs** ist die Liste deiner letzten Songs. Mit **×** nimmst du einen heraus. Ein Song ist
  durchgestrichen, wenn seine Datei fehlt.

## Dateien anderer Programme

Taktloft ändert nie eine Datei eines anderen Programms. Beim Speichern bekommst du daneben einen neuen Taktloft-Song.

Wenn Taktloft etwas in der Datei nicht nutzen kann oder raten musste, listet eine Meldung das auf. Sieh dir diese
Stellen zuerst an.

- **MIDI**-Dateien enthalten nur Tasten und Zeiten. Taktloft wählt Notenwerte, Saiten und Bünde selbst. Bei Gitarren und Bässen
  bekommen Noten, die ineinander klingen, *Let Ring*. Wenn jemand die
  Datei von Hand eingespielt hat, prüfe die Rhythmen.
- **MuseScore**-Dateien müssen aus MuseScore 3 oder 4 kommen. Öffne eine ältere Datei in MuseScore und speichere sie dort
  neu. Lautstärke und Pan aus dem Mixer von MuseScore 4 kommen nicht mit. Prüfe also den Mix.
- **TuxGuitar**-Dateien behalten Lautstärke, Pan, Mute und Solo. Chorus, Reverb, Phaser und Tremolo fallen weg.

## Wenn sich eine Datei nicht öffnet

Eine Meldung sagt dir, warum. Sieh in der [Liste der Dateiformate](/de/reference/file-formats/) nach. Wenn dein Format
fehlt, exportiere den Song im anderen Programm als MusicXML.

## Einen Song über die Befehlszeile öffnen

```sh
taktloft-desktop "Mein Song.gp"
```
