---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Tabs mit der Tastatur eingeben
description: Bünde tippen, Notenwerte setzen, Pausen, Haltebögen, Stimmen und Takte eingeben und Noten verschieben.
source: 0d04fd30009a
---

Setz den Cursor auf eine Saite und tippe den Bund. Die Note ist da, und du hörst sie. Das geht bei jedem Instrument außer
bei [Drums](/de/how-to/enter-drums/), auch bei Klavier oder Violine.

## Dein erstes Riff

1. Drücke <kbd>Strg</kbd>+<kbd>N</kbd> für einen neuen Song. Der Cursor steht in Takt 1 auf der obersten Saite.
2. Drücke <kbd>↓</kbd>, bis der Cursor auf der tiefsten Saite steht.
3. Drücke <kbd>+</kbd>. Die nächste Note wird eine Achtel statt einer Viertel.
4. Drücke <kbd>0</kbd>. Das ist die leere tiefe E-Saite.
5. Drücke <kbd>→</kbd> und tippe den nächsten Bund. Auch diese Note ist eine Achtel.
6. Drücke <kbd>Pos1</kbd>, um zur ersten Note zurückzugehen, und dann die <kbd>Leertaste</kbd> zum Anhören.

Vertippt? Drücke <kbd>Strg</kbd>+<kbd>Z</kbd>.

## Die wichtigsten Tasten

| Taste | Was sie macht |
|---|---|
| <kbd>0</kbd> … <kbd>9</kbd> | Setzt den Bund |
| <kbd>←</kbd> <kbd>→</kbd> | Geht zum vorigen oder nächsten Schlag |
| <kbd>↑</kbd> <kbd>↓</kbd> | Geht zur Saite darüber oder darunter |
| <kbd>+</kbd> <kbd>-</kbd> | Macht die Note kürzer oder länger |
| <kbd>.</kbd> | Punktiert die Note |
| <kbd>R</kbd> | Macht eine Pause |
| <kbd>T</kbd> | Setzt einen Haltebogen zur Note davor |
| <kbd>Entf</kbd>, <kbd>Rücktaste</kbd> | Löscht die Note, oder den Schlag, wenn er eine Pause ist |
| <kbd>Strg</kbd>+<kbd>Z</kbd> | Macht die letzte Änderung rückgängig. <kbd>Strg</kbd>+<kbd>Y</kbd> wiederholt sie |

Alle Tasten stehen in der [Liste der Tastenkürzel](/de/reference/keyboard-shortcuts/). Wenn du lieber klickst, nimm den
[Bereich „Bearbeiten“](/de/getting-started/inspector/#der-reiter-note).

## Bünde tippen

Für einen Bund über 9 tippst du beide Ziffern schnell hintereinander: <kbd>1</kbd> <kbd>2</kbd> ist der 12. Bund. Der
höchste ist der 30.

Für einen Akkord tippst du einen Bund, drückst <kbd>↑</kbd> oder <kbd>↓</kbd> und tippst den nächsten.

Wenn mehrere Noten ausgewählt sind, setzt eine Ziffer alle auf diesen Bund.

## Den Cursor bewegen

| Wohin du willst | Tasten |
|---|---|
| Zum nächsten Takt | <kbd>Strg</kbd>+<kbd>→</kbd> |
| Zum Anfang des Takts, dann zum Takt davor | <kbd>Strg</kbd>+<kbd>←</kbd> |
| Zur Spur darüber oder darunter | <kbd>Strg</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> |
| Zum Anfang oder Ende des Takts | <kbd>Pos1</kbd>, <kbd>Ende</kbd> |
| Zum Anfang oder Ende des Songs | <kbd>Strg</kbd>+<kbd>Pos1</kbd>, <kbd>Strg</kbd>+<kbd>Ende</kbd> |

Wenn ein Takt nicht voll ist, zeigt eine graue Pause nach dem letzten Schlag, wo der nächste hinkommt. Mit
<kbd>Eingabe</kbd> machst du daraus eine echte Pause. Wenn der letzte Takt des Songs voll ist, hängst du mit
<kbd>→</kbd> einen neuen an.

## Notenwerte, Punktierungen und N-tolen

Ein neuer Schlag bekommt den Notenwert des Schlags davor.

- <kbd>+</kbd> macht ihn kürzer: Viertel, Achtel, Sechzehntel. <kbd>-</kbd> macht ihn länger.
- <kbd>.</kbd> setzt eine Punktierung oder nimmt sie weg.
- <kbd>Umschalt</kbd>+<kbd>T</kbd> macht eine Triole oder nimmt sie weg.

Eine **N-tole** teilt eine Zeit anders als üblich, zum Beispiel in fünf statt vier Noten. Dafür nimmst du die Notenwerte im
[Bereich „Bearbeiten“](/de/getting-started/inspector/#der-reiter-note):

1. Klicke auf die Kachel für 5 oder 6. Für jede andere klicke auf **7:4**.
2. Tippe, wie viele Noten in der Zeit von wie vielen spielen, zum Beispiel 7 und 5.
3. Klicke auf **Setzen**.

Für eine N-tole in einer anderen wählst du ihre Schläge aus. Klicke dann am Ende der Notenwerte auf **▾** und wähle
**N-tole in einer N-tole…**.

## Pausen, Haltebögen und Schläge

| Was du willst | Tasten |
|---|---|
| Aus einem Schlag eine Pause machen | <kbd>R</kbd> |
| Einen Takt mit Pausen füllen | Am Ende des Takts mehrmals <kbd>R</kbd> oder <kbd>Eingabe</kbd> |
| Eine Note mit der davor verbinden | <kbd>T</kbd>. Auf einer Saite ohne Note kopiert <kbd>T</kbd> auch die Note davor |
| Vor dem Cursor eine Pause einfügen | <kbd>Einfg</kbd> |
| Nach dem Cursor eine Pause einfügen | <kbd>Alt</kbd>+<kbd>Einfg</kbd> |
| Den ganzen Schlag löschen und die Lücke schließen | <kbd>Umschalt</kbd>+<kbd>Entf</kbd> |

## Takte

| Was du willst | Tasten |
|---|---|
| Vor diesem Takt einen einfügen | <kbd>Strg</kbd>+<kbd>Einfg</kbd> |
| Nach diesem Takt einen einfügen | <kbd>Strg</kbd>+<kbd>Alt</kbd>+<kbd>Einfg</kbd> |
| Den Takt oder alle ausgewählten Takte löschen | <kbd>Strg</kbd>+<kbd>Entf</kbd> |

Diese Tasten ändern den Takt in allen Spuren. Taktart und Tonart änderst du im
[Reiter Takt](/de/getting-started/inspector/#der-reiter-takt).

## Noten verschieben und transponieren

| Was du willst | Tasten |
|---|---|
| Denselben Ton auf einer anderen Saite spielen | <kbd>Alt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> |
| Einen Halbton höher oder tiefer | <kbd>Alt</kbd>+<kbd>Umschalt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> |
| Eine Oktave höher oder tiefer | <kbd>Alt</kbd>+<kbd>Umschalt</kbd>+<kbd>Bild auf</kbd> <kbd>Bild ab</kbd> |

Um einen ganzen Akkord zu verschieben, geh zuerst auf eine Saite ohne Note. Um mehrere Schläge zu verschieben, wähle sie aus. Wenn eine
Note auf keine Saite passt, ändert sich nichts, und eine Meldung sagt dir den Grund.

## Stimmen

Eine **Stimme** ist eine Folge von Noten mit eigenem Rhythmus. Zwei Stimmen brauchst du zum Beispiel für eine Basslinie unter
einer Melodie. Ein Takt hat bis zu vier.

1. Drücke <kbd>Strg</kbd>+<kbd>2</kbd>, um zu Stimme 2 zu gehen.
2. Tippe ihre Noten. Die Noten von Stimme 1 werden grau.
3. Drücke <kbd>Strg</kbd>+<kbd>1</kbd>, um zu Stimme 1 zurückzugehen.

Das Grau siehst du nur beim Bearbeiten, nicht im Druck.

## Noten ins andere System verschieben

In einer Klavierspur mit zwei Systemen verschiebst du eine Note mit
<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>↑</kbd> oder <kbd>↓</kbd> ins andere System. Ihre Tonhöhe und ihr Platz im Takt
bleiben gleich.

## Deine Änderungen hören

Taktloft spielt jeden Schlag, den du änderst, auch in einer Spur mit Mute. Zum Ausschalten klicke in der Leiste mit
dem Knopf **Abspielen** auf **Mithören**. Während der Song spielt, erklingen deine Änderungen nicht extra. Den Cursor zu
bewegen macht kein Geräusch.

Weiter: [Füge Spieltechniken hinzu](/de/how-to/techniques/) oder [schreib Strumming und
Dynamik](/de/how-to/strums-and-dynamics/).
