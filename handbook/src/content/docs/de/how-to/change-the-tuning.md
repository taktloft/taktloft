---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Das Tuning ändern
description: Ein Tuning wie Drop D wählen, ein eigenes tippen, eine siebte Saite hinzufügen und den Capo setzen.
source: 28c1cec8a36d
---

1. Klicke auf den Namen der Spur.
2. Geh im Bereich **Bearbeiten** im Reiter **Spur** (<kbd>Umschalt</kbd>+<kbd>F3</kbd>) zu **Tuning**.
3. Wenn die Spur schon Noten hat, wähle unter **Bei geänderter Tonhöhe einer Saite behalten**,
   [was gleich bleibt](#tonhöhen-oder-bünde-behalten).
4. Wähle unter **Preset** ein Tuning, zum Beispiel **Drop D**.

Mit <kbd>Strg</kbd>+<kbd>Z</kbd> kommst du zurück.

Die Liste zeigt die üblichen Tunings für dein Instrument, sortiert nach der Zahl der Saiten. Wenn du eins mit mehr oder weniger Saiten
wählst, kommen Saiten am tiefen Ende dazu oder fallen dort weg.

## Tonhöhen oder Bünde behalten

Wenn du eine Saite anders stimmst, gibt es für ihre Noten zwei Möglichkeiten:

- **die Tonhöhen:** Der Song klingt wie vorher, und Taktloft sucht neue Bünde für die Noten. Das ist am Anfang eingestellt.
- **die Bünde:** Die Tabs bleiben, wie sie sind, und die Noten klingen höher oder tiefer.

Nimm **die Bünde**, wenn du einen Tab getippt hast und dann merkst, dass der Song in Drop D ist.

## Ein eigenes Tuning tippen

1. Wähle unter **Preset** den Eintrag **Eigenes Tuning …**. Ein Feld mit den leeren Saiten erscheint.
2. Klicke in das Feld und tippe deine Saiten, die tiefste zuerst: `B1 E2 A2 D3 G3 B3 E4`.
3. Drücke <kbd>Eingabe</kbd>.

Die Zahl ist
die Oktave. Du kannst sie weglassen: `E A D G B E` oder `DADGAD`. Kreuz und b schreibst du `F#` und `Bb`.

Taktloft benutzt die internationalen Namen: `B` ist das deutsche H, `Bb` das deutsche B.

Um nur eine Saite zu ändern, tippe ihren Ton in ihre Zeile oder klicke daneben auf **−** und **+**.

## Eine Saite hinzufügen

Um aus einer 6-saitigen Gitarre eine 7-saitige zu machen, klicke auf **+ Saite darunter (B1)**. Für eine höhere Saite klicke auf
**+ Saite darüber**. Alle Noten bleiben auf ihren Saiten und Bünden.

Eine Spur hat höchstens 12 Saiten. Gezählt wird von der höchsten an: Saite 1 einer Gitarre ist die hohe E-Saite.

## Eine Saite entfernen

Klicke neben der tiefsten oder höchsten Saite auf **×**. Die Noten darauf sind dann weg, und Taktloft sagt dir, wie viele. Alle anderen Noten
bleiben, wo sie sind.

## Den Capo setzen

Tippe unter **Capo** den Bund, von 0 (kein Capo) bis 30. Auch hier zählt die Wahl zwischen **die Tonhöhen** und **die Bünde**.

Wenn eine Spur zwei Systeme hat, zum Beispiel ein Klavier, ändert **Tuning** nur das erste
([#554](https://github.com/taktloft/taktloft/issues/554)).
