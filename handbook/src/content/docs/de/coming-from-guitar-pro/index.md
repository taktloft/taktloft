---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Umstieg von Guitar Pro
description: Guitar-Pro-Dateien in Taktloft öffnen, und was anders funktioniert.
source: 795e3d8ae053
---

Taktloft ist ein neues Programm, keine Version von Guitar Pro. Es öffnet Guitar-Pro-Dateien,
deine Songs kommen also mit.

## Deine Dateien

Taktloft öffnet die Dateien von Guitar Pro 5, 6, 7 und 8 (`.gp5`, `.gpx` und `.gp`); Guitar
Pro 3 und 4 folgen später. Die [Dateiformat-Referenz](/de/reference/file-formats/) zeigt immer genau, was
geht und was Taktloft aus einer Datei noch nicht lesen kann. Taktloft
ändert eine Guitar-Pro-Datei nie: **Speichern** fragt nach einem `.tlft`-Namen und schreibt
eine neue Datei daneben ([Speichern und Wiederherstellen](/de/how-to/save-and-restore/)).
Änderungen von Lautstärke und Panorama, die eine Guitar-Pro-Datei während des Songs macht
(Automation in 7 und 8, Mixtabellen-Änderungen in 5), übernimmt Taktloft als [Automationsspuren](/de/how-to/automation/); du kannst sie
ansehen, bearbeiten und abspielen. Eigene
Songs speichert Taktloft im Format `.tlft`.

## Was anders funktioniert

- **Tastenkürzel richten sich nach dem Buchstaben auf der Taste, bei jedem Tastaturlayout.**
  <kbd>Strg</kbd>+<kbd>Z</kbd> ist die Taste mit dem Z, auf deutschen, englischen und
  französischen Tastaturen gleichermaßen. Tasten, die du mit <kbd>AltGr</kbd> drückst,
  tippen immer Zeichen (etwa @ oder €) und sind nie Tastenkürzel.
- **Die Bereiche sitzen dort, wo sie in Guitar Pro sind, mit ähnlichen Tasten.** Bearbeitungspalette
  und Inspektor von Guitar Pro sind ein Bereich **Bearbeiten** links, wie in Guitar Pro: <kbd>F2</kbd> öffnet seinen
  Reiter Note, wie in Guitar Pro, und <kbd>F6</kbd> den Bereich (Guitar Pro nutzt <kbd>F5</kbd> und <kbd>F6</kbd> für seine Seitenleisten, aber
  <kbd>F5</kbd> lädt in einem Browser die Seite neu, deshalb nutzt Taktloft sie nicht) und die
  Spurübersicht mit dem Mischpult dahinter unten (<kbd>F9</kbd> und <kbd>F8</kbd>; das Mischpult ist Guitar Pros globale Ansicht). Zieh jeden Bereich woandershin,
  oder drück eine Taste zweimal, um ihn auszublenden ([Bereiche](/de/getting-started/panels/)).
- **Einige Bearbeitungstasten sind anders.** Ein Haltebogen ist <kbd>T</kbd>, die Schleife
  <kbd>L</kbd>, Stimmen sind <kbd>Strg</kbd>+<kbd>1</kbd> bis <kbd>Strg</kbd>+<kbd>4</kbd>, und
  Einfügen hat drei Modi: überschreiben, einschieben und verschmelzen
  ([Kopieren und Einfügen](/de/how-to/copy-and-paste/)). Tippen am **Endplatz** nach dem letzten
  Schlag eines Takts fügt einen Schlag an; eine Geisterpause zeigt ihn, und <kbd>Enter</kbd>
  behält ihn als Pause ([Tabulatur eingeben](/de/how-to/enter-tab/)). In Guitar Pro sind
  <kbd>Einfg</kbd> und <kbd>Strg</kbd>+<kbd>Einfg</kbd> andersherum belegt (Takt und Schlag),
  und seine <kbd>Strg</kbd>+Pfeiltasten spulen und wechseln die Spur; hier gehen sie um einen
  Takt.
- **Das Stylesheet ist Teil der Bearbeiten-Leiste**, kein eigenes Fenster (in Guitar Pro Datei
  → Stylesheet, <kbd>F7</kbd>): der zugeklappte Abschnitt **Stylesheet** im Reiter Song. Er hat
  Seite, Kopf- und Fußzeile und die bisher meistgenutzten Schalter ([das
  Stylesheet](/de/how-to/stylesheet/)).
- **Eine lange Zeile.** Vorerst wird der Song als eine waagrechte Zeile gezeigt; eine
  Seitenansicht folgt.
