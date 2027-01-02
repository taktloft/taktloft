---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Strumming und Dynamik
description: Abschlag, Aufschlag, Strumming und Arpeggio setzen, und wie laut die Noten sind.
source: 5bd41d029247
---

Setz den Cursor auf einen Akkord und klicke im [Bereich „Bearbeiten“](/de/getting-started/inspector/#der-reiter-note) auf ein
Zeichen unter **Strumming** oder **Dynamik**. Ein zweiter Klick löscht das Strumming wieder. Um mehrere Schläge auf einmal zu
ändern, wähle sie zuerst aus.

## Abschlag und Aufschlag

| Zeichen | Was es macht |
|---|---|
| Abschlag (<kbd>D</kbd>), Aufschlag (<kbd>U</kbd>) | Zeigt die Richtung des Plektrums |
| Strumming abwärts, aufwärts | Spielt die Saiten des Akkords schnell nacheinander |
| Arpeggio abwärts, aufwärts | Spielt den Akkord langsam Saite für Saite |

Beim Strumming abwärts zeigt der Pfeil in der Partitur nach oben. Denn das Strumming geht von den tiefen zu den hohen Saiten.

### Die Geschwindigkeit des Strummings ändern

1. Setz den Cursor auf ein Strumming.
2. Scrolle im Reiter **Note** nach unten und öffne **Strumming**.
3. Zieh **Dauer des Strummings**, um es schneller oder langsamer zu machen. Mit **Natürliche Dauer** klingt es wieder wie von Hand.
4. Optional: Zieh **Lage des Strummings** nach links, damit es vor dem Schlag anfängt.

Ein Doppelklick setzt einen Regler zurück.

## Dynamik

Die Dynamik bestimmt, wie laut ein Schlag ist, von *ppp* (sehr leise) bis *fff* (sehr laut). Ein neuer Song fängt mit *mf* an, das
ist mittellaut.

Ein Dynamikzeichen ändert nur die ausgewählten Schläge. Wenn eine ganze Strophe leise sein soll, wähle zuerst die Strophe aus. In der
Partitur steht nur dort ein Zeichen, wo sich die Dynamik ändert.

- **Ein Dynamikzeichen setzen:** Klicke in der Gruppe **Dynamik** darauf.
- **Eine Stufe lauter oder leiser:** Drücke <kbd>Alt</kbd>+<kbd>Bild auf</kbd> oder <kbd>Alt</kbd>+<kbd>Bild ab</kbd>.

## Crescendo und Decrescendo

Ein Crescendo wird über mehrere Schläge lauter, ein Decrescendo wird leiser.

1. Setz auf den ersten Schlag ein Dynamikzeichen, zum Beispiel *p*.
2. Wähle die Noten nach der Stelle aus und setz ihre Dynamik, zum Beispiel *f*.
3. Wähle die Schläge der Stelle aus.
4. Klicke unter **Zeichen** auf das Crescendo oder Decrescendo. Die Lautstärke geht jetzt vom ersten Zeichen zum zweiten.

Ohne zweites Dynamikzeichen ändert sich die Lautstärke um eine Stufe. Zum Löschen klicke noch einmal auf das Zeichen.

Bei Drums ist jeder Hit etwas lauter oder leiser als der davor. Ein
[Instrument-Plugin](/de/how-to/instrument-plugins/) macht lange Noten nur lauter, wenn es MIDI-Expression versteht.

Um die Zeichen in der Partitur auszublenden, öffne [Seite und Stil](/de/how-to/stylesheet/#notation). Du hörst sie trotzdem.
