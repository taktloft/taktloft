---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Kopieren und einfügen
description: Noten und Takte kopieren, verschieben und wiederholen, auf einer Spur oder für die ganze Band.
source: 60d92d770a4e
---

1. Doppelklicke auf einen Schlag, um seinen Takt auszuwählen.
2. Drücke <kbd>Strg</kbd>+<kbd>C</kbd>, um ihn zu kopieren.
3. Klicke auf den Schlag, an dem die Kopie anfangen soll.
4. Drücke <kbd>Strg</kbd>+<kbd>V</kbd>. Die Kopie ersetzt die Noten, die dort stehen.

Dieselben Befehle findest du als Knöpfe im Bereich **Bearbeiten** im Reiter **Note** (<kbd>F2</kbd>). Mit
<kbd>Strg</kbd>+<kbd>Z</kbd> machst du das Einfügen rückgängig.

## Auswählen

Mit der Maus:

- **Einen Takt:** Doppelklicke auf einen Schlag.
- **Mehr Schläge oder Spuren:** Zieh darüber. Oder klicke auf den ersten Schlag und mit <kbd>Umschalt</kbd> auf den letzten.
- **Einzelne Noten:** Halte <kbd>Alt</kbd> und zieh darüber
  ([Einzelne Noten auswählen](/de/how-to/edit-with-the-mouse/#einzelne-noten-auswählen)).

Mit der Tastatur:

| Tasten | Was sie auswählen |
|---|---|
| <kbd>Umschalt</kbd>+<kbd>←</kbd> <kbd>→</kbd> | Einen Schlag mehr |
| <kbd>Umschalt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> | Auch das Notensystem darüber oder darunter |
| <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>→</kbd> | Bis zum Ende des Takts, dann jedes Mal einen Takt mehr |
| <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>←</kbd> | Zurück bis zum Anfang des Takts, dann jedes Mal einen Takt mehr |
| <kbd>Strg</kbd>+<kbd>A</kbd> | Den ganzen Song |
| <kbd>Esc</kbd> | Nichts |

## Kopieren, ausschneiden und einfügen

| Tasten | Was sie machen |
|---|---|
| <kbd>Strg</kbd>+<kbd>C</kbd> | Kopiert die Auswahl |
| <kbd>Strg</kbd>+<kbd>X</kbd> | Schneidet die Auswahl aus. An ihrer Stelle stehen Pausen |
| <kbd>Strg</kbd>+<kbd>V</kbd> | Fügt am Cursor ein |

- **Mehrere Spuren:** Die erste kopierte Spur kommt auf die Spur mit dem Cursor, die anderen auf die Spuren darunter.
- **Anderes Tuning:** Die Bünde bleiben gleich, also klingen die Noten vielleicht anders. Damit der Ton gleich bleibt, nimm
  [Inhalte einfügen](/de/how-to/paste-special/#die-tonhöhe-auf-einem-anderen-instrument-behalten).
- **Weniger Saiten:** Noten auf Saiten, die es auf der Spur nicht gibt, fallen weg. Eine Meldung sagt dir, wie viele.
- **Drums:** Drums kannst du nur auf Drums einfügen.
- **Ende des Songs:** Wenn die Kopie länger ist als der Rest des Songs, hängt Taktloft Takte an.

### Alle Spuren kopieren

Du kannst einen Teil des Songs für die ganze Band kopieren. Wähle auf einer Spur die Takte aus und drücke
<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>C</kbd>. Auch ausgeblendete Spuren kommen mit. Setz vor dem Einfügen den Cursor auf
die erste Spur.

Du kannst auch in der [Spurübersicht](/de/getting-started/panels/#die-spurübersicht) über die Takte mehrerer Spuren ziehen und
<kbd>Strg</kbd>+<kbd>C</kbd> drücken.

## Verdoppeln

Um Takte direkt dahinter zu wiederholen, wähle sie aus und drücke <kbd>Strg</kbd>+<kbd>D</kbd>. Das kopiert alle Spuren, auch
Tempowechsel, Namen der Abschnitte und [Automation](/de/how-to/automation/). Ohne Auswahl wiederholt es den Takt mit dem
Cursor.

## Arten einzufügen

Es gibt drei Arten einzufügen. Mit den letzten beiden ergänzt du, was schon da ist:

| Modus | Tasten | Was mit den Noten passiert, die dort stehen |
|---|---|---|
| **Überschreiben** | <kbd>Strg</kbd>+<kbd>V</kbd> | Die Kopie ersetzt sie |
| **Einfügen** | <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>V</kbd> | Sie rücken nach rechts |
| **Zusammenführen** | <kbd>Strg</kbd>+<kbd>M</kbd> | Sie bleiben, und die Kopie kommt dazu |

- **Einfügen** setzt ganze Takte als neue Takte vor den Takt mit dem Cursor, in allen Spuren.
- **Zusammenführen** legt zum Beispiel ein Hi-Hat-Pattern über einen Groove aus Bassdrum und Snare. Wenn die Rhythmen nicht
  zusammenpassen, kommt die Kopie in eine andere [Stimme](/de/how-to/enter-tab/#stimmen).

Nur den Rhythmus einfügen, eine Kopie wiederholen oder die Spuren wählen: Das geht mit
[Inhalte einfügen](/de/how-to/paste-special/).

## Andere Programme

Kopierte Noten kannst du in einen Text einfügen, zum Beispiel in eine E-Mail. Dort stehen sie als Tab aus normalen Zeichen.
Für ein anderes Notenprogramm [speicherst du eine MusicXML-Datei](/de/how-to/print-and-export/#als-musicxml-speichern).

Du kannst auch den Text einer MusicXML-Datei kopieren und in Taktloft einfügen. Tabs aus einem Text einzufügen
[geht noch nicht](https://github.com/taktloft/taktloft/issues/156).
