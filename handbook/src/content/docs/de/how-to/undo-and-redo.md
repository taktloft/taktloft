---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Rückgängig machen und wiederholen
description: Die letzte Änderung zurücknehmen oder nur eine ältere, und sehen, wo sie war.
source: 251aca99092a
---

Um die letzte Änderung zurückzunehmen, klicke oben in der Leiste auf den Pfeil zum Rückgängigmachen
(<kbd>Strg</kbd>+<kbd>Z</kbd>). Mit dem Pfeil daneben wiederholst du sie (<kbd>Strg</kbd>+<kbd>Y</kbd> oder
<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>Z</kbd>).

Taktloft geht zur Stelle der Änderung, damit du siehst, was passiert ist. Nach einer neuen Änderung gibt es nichts mehr zu
wiederholen.

## Nur eine ältere Änderung zurücknehmen

Du kannst eine einzelne Änderung zurücknehmen und alles behalten, was du danach gemacht hast.

1. Halte den Pfeil zum Rückgängigmachen gedrückt oder klicke mit rechts darauf. Eine Liste zeigt die letzten 20
   Änderungen, die neueste zuerst.
2. Klicke auf die Änderung.

Manche Änderungen bauen aufeinander auf. Wenn du dieselbe Note zweimal geändert hast, nimmst du mit der
ersten Änderung auch die zweite zurück. Die Liste sagt dir das vor dem Klick: **Macht auch 1 spätere Änderung rückgängig**. Ein
einziges <kbd>Strg</kbd>+<kbd>Y</kbd> holt alle zurück.

Der Pfeil zum Wiederholen hat dieselbe Liste. Mit der Tastatur öffnest du sie mit <kbd>↓</kbd>, wenn der Pfeil den Fokus hat.

## Sehen, was zurückgenommen wurde

- **In der Partitur** sind die Noten der Änderung ausgewählt. Du kannst gleich mit ihnen weitermachen. Wenn die Spur
  ausgeblendet war, ist sie wieder da.
- **In einem Bereich** zeigt ein Ring, was sich geändert hat. Wenn du den Bereich geschlossen hattest, öffnet er sich wieder.

Wenn du lesen willst, was sich geändert hat, öffne **Einstellungen → Allgemein** und schalte **Sagen, was rückgängig gemacht
wurde** ein. Eine kleine Meldung nennt dann die Änderung mit dem Wert davor und danach. Mit ihrem Knopf **Wiederholen** holst du die Änderung zurück.

## Was ein Schritt ist

- Ein Befehl oder eine getippte Zahl ist ein Schritt, für alle Noten, die sich dabei ändern.
- Wenn du einen Fader oder Regler ziehst, ist das ein Schritt, egal wie weit.
- Wenn du auf einem Fader mehrmals eine Pfeiltaste drückst, ist auch das nur ein Schritt. An den Reglern des Amps ist jeder Tastendruck ein
  Schritt.
- Im Mixer ist jede Änderung ein Schritt, zum Beispiel ein neuer Effekt oder ein gelöschter Bus. Ein Bus
  ist ein Kanal, den sich mehrere Spuren teilen. Was du gelöscht hast,
  kommt mit allen Einstellungen zurück.

Mute und Solo sind keine Schritte. Sie bleiben beim Rückgängigmachen, wie sie sind.

Jeder Song hat seine eigenen Schritte. Sie sind weg, wenn du den Song schließt.

### Plugins

Ein **Plugin** ist ein Programm, das in Taktloft läuft, zum Beispiel ein Synthesizer. Wenn du in seinem Fenster an einem Regler drehst, kannst du auch das zurücknehmen. Das Plugin muss Taktloft dafür die
Änderung melden. Viele Plugins tun das nicht, wenn du in ihrem eigenen Menü ein Preset wählst.
