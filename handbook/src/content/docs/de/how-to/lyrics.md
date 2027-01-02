---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Songtext schreiben
description: Den Text eines Songs unter die Noten tippen oder eine ganze Strophe einfügen.
source: 9965db8364c3
---

Der Songtext steht unter den Noten, eine Silbe pro Note. Schreib zuerst die Noten, denn jede Silbe braucht eine.

## Die Silben tippen

1. Setz den Cursor auf die erste Note, die du singst.
2. Drücke <kbd>Umschalt</kbd>+<kbd>L</kbd>. Unten in der Partitur öffnet sich das Feld **Songtext**.
3. Tippe die erste Silbe. Wenn das Wort weitergeht, drücke <kbd>-</kbd>. Wenn es zu Ende ist, drücke die <kbd>Leertaste</kbd>.
   Der Cursor geht zur nächsten Note.
4. Mach so weiter bis zum Ende und drücke <kbd>Eingabe</kbd>.

Für „Hallo Welt“ tippst du `Hal-lo Welt`.

Pausen, Vorschlagsnoten und angebundene Noten (am Ende eines Haltebogens) bekommen keine Silbe. Taktloft überspringt sie.

| Taste | Was sie macht |
|---|---|
| <kbd>Leertaste</kbd> oder <kbd>Tab</kbd> | Geht zur nächsten Note |
| <kbd>-</kbd> | Geht zur nächsten Note und zeichnet einen Bindestrich zwischen die Silben |
| <kbd>Umschalt</kbd>+<kbd>Tab</kbd>, oder <kbd>Rücktaste</kbd> im leeren Feld | Geht eine Note zurück |
| <kbd>Eingabe</kbd> | Schreibt die Silbe und schließt das Feld |
| <kbd>Esc</kbd> | Schließt das Feld, ohne die Silbe darin zu schreiben |

Um eine Silbe zu ändern, geh zu ihrer Note und tippe sie neu. Zum Löschen leere das Feld und drücke die <kbd>Leertaste</kbd>.

### Eine Silbe halten oder zwei Wörter verbinden

- **Eine Silbe über mehrere Noten:** Tippe für jede Note, die sie hält, ein `_`. Taktloft zeichnet eine Linie.
- **Zwei Wörter auf einer Note:** Schreib ein `+` dazwischen. Aus `a+b` wird „a b“.

## Mehrere Strophen schreiben

Ein Song kann fünf Zeilen Songtext haben, eine unter der anderen. Wähle unter **Zeile** die Zeile, bevor du tippst, zum Beispiel 2
für die zweite Strophe.

## Einen ganzen Text einfügen

1. Setz den Cursor auf die Note, bei der der Text anfängt.
2. Drücke <kbd>Umschalt</kbd>+<kbd>L</kbd> und wähle die **Zeile**.
3. Klicke auf **Text einfügen …** und füge den Text ein.
4. Klicke auf **Auf die Noten verteilen**.

Jedes Wort kommt auf eine Note. Wenn ein Wort auf mehrere Noten kommen soll, schreib Bindestriche hinein, zum Beispiel `Hal-lo`. Wenn der Text
länger ist als der Song, fällt der Rest weg. Taktloft sagt dir, wie viele Silben das sind.

| Im Text | Was passiert |
|---|---|
| `[Refrain]` | Text in eckigen Klammern fällt weg |
| Zwei Leerzeichen | Eine Note bleibt ohne Silbe |
| `Du___` | Die Unterstriche am Ende fallen weg, also steht „Du“ da |

Dasselbe geht im Bereich **Bearbeiten** im Reiter **Note** (<kbd>F2</kbd>) unter **Songtext**.

## Songtext kopieren

Wenn du [Schläge kopierst](/de/how-to/copy-and-paste/), kommt ihr Songtext mit. Wenn du sie mit anderen Schlägen zusammenführst,
bleiben vorhandene Silben stehen.

## Songtext aus Guitar Pro

Taktloft liest den Songtext aus Dateien von Guitar Pro 4 bis 8 und schreibt ihn unter die Noten seiner Spur.
