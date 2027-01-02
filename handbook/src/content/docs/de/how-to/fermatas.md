---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Eine Note mit einer Fermate halten
description: Die ganze Band auf einer Note warten lassen.
source: 73cb0add8e0a
---

Eine **Fermate** hält eine Note länger, und alle Spuren warten auf sie. Am schnellsten geht es mit
<kbd>Umschalt</kbd>+<kbd>H</kbd>.

1. Setz den Cursor auf den Schlag, an dem die Musik wartet.
2. Klicke im Bereich **Bearbeiten** im Reiter **Note** (<kbd>F2</kbd>) unter **Zeichen** auf die Fermate
   (<kbd>Umschalt</kbd>+<kbd>H</kbd>).

Zum Löschen klicke noch einmal auf den Knopf. Die kurze und die lange Fermate stehen unter **▾**:

| Zeichen | Wie lange die Note dauert |
|---|---|
| **Kurze Fermate** (ein Dreieck) | Anderthalbmal so lang |
| **Fermate** (rund) | Doppelt so lang |
| **Lange Fermate** (ein Viereck) | Dreimal so lang |

## Alle Spuren warten zusammen

Alle Spuren zeigen die Fermate, und alle warten, auch das Metronom. Wenn du die Stelle wiederholst, warten sie jedes Mal.

Die Musik geht mit dem nächsten Schlag irgendeiner Spur weiter. Vielleicht hat eine Spur eine halbe Note, und eine andere spielt
darunter Achtel. Dann wird nur eine Achtel länger. Setz die Fermate also auf den letzten Schlag vor der Pause.

## Andere Programme

Taktloft liest Fermaten aus Dateien von Guitar Pro 7 und 8, MuseScore und MusicXML. Es schreibt sie in Guitar-Pro- und
MusicXML-Dateien. In MusicXML braucht eine Fermate eine Note oder Pause, die dort anfängt. In einer MIDI-Datei wird stattdessen
das Tempo langsamer.
