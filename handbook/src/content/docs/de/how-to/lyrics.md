---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Liedtext
description: Den Text eines Songs unter die Noten schreiben, eine Silbe pro Note.
source: cad1551ceac6
---

Ein Schlag kann eine **Silbe** des Liedtexts tragen. Die Silben stehen unter dem System, jede
mittig unter ihrer Note. Es gibt bis zu fünf **Zeilen** Text (die fünf Zeilen von Guitar Pro),
zum Beispiel die Strophen, je eine Zeile; sie stehen untereinander.

Eine Silbe kann nur an einem *gesungenen* Schlag stehen: einem Schlag mit einer angeschlagenen
Note. Pausen, Vorschlagnoten und Noten, die nur einen Haltebogen fortsetzen, haben keine. Wenn du
Text tippst oder einfügst, überspringt Taktloft diese Schläge für dich.

Der Text steht unter dem Fünf-Linien-System, wenn es gezeigt wird (über der Tabulatur), und sonst
unter der Tabulatur. Die erste Silbe eines Songs schafft Platz, die Systeme darunter rücken also
ein Stück nach unten.

## Die Silben tippen

1. Setze den Cursor auf die erste Note, die eine Silbe bekommt.
2. Drücke <kbd>Umschalt</kbd>+<kbd>L</kbd> (die Taste <kbd>L</kbd> allein schaltet die Schleife
   ein). Unten in der Partitur öffnet sich ein kleines Feld. **Zeile** wählt, welche der fünf
   Zeilen du tippst (1 bis 5).
3. Tippe die Silbe der Note unter dem Cursor und drücke <kbd>Leertaste</kbd> oder <kbd>Tab</kbd>:
   Die Silbe wird geschrieben und der Cursor springt zur nächsten gesungenen Note.

Solange das Feld offen ist:

| Taste | Was sie tut |
| --- | --- |
| <kbd>Leertaste</kbd>, <kbd>Tab</kbd> | Schreibt die Silbe und geht zur nächsten gesungenen Note. |
| <kbd>-</kbd> | Schreibt die Silbe *mit* Trennstrich („Hel-“) und geht weiter: Das Wort geht in der nächsten Silbe weiter. Zwischen beiden wird ein Strich gezeichnet. |
| <kbd>Umschalt</kbd>+<kbd>Tab</kbd> | Schreibt die Silbe und geht eine gesungene Note zurück. |
| <kbd>Rücktaste</kbd> in einem leeren Feld | Geht eine gesungene Note zurück, ohne etwas zu ändern. |
| <kbd>Eingabe</kbd> | Schreibt die Silbe und schließt das Feld. |
| <kbd>Esc</kbd> | Schließt das Feld, ohne zu schreiben, was darin steht. |

Das Feld zeigt immer die Silbe, die die Note schon hat, du kannst sie also verbessern. Leere das
Feld und drücke die <kbd>Leertaste</kbd>, um eine Silbe zu entfernen. Jede Silbe ist ein
Rückgängig-Schritt.

Zwei besondere Silben: Ein einzelner `_` bedeutet, dass die vorige Silbe über diese Note
gehalten wird (Melisma): Von dieser Note bis zur nächsten wird ein Strich gezeichnet. Ein `+`
innerhalb einer Silbe steht für ein Leerzeichen („a+b“ wird als „a b“ geschrieben), wie bei
Guitar Pro.

## Einen ganzen Text einfügen

Silbe für Silbe zu tippen dauert bei einer langen Strophe zu lange. Füge stattdessen den Text ein:

1. Setze den Cursor auf die Note, bei der der Text beginnt, und wähle die Zeile.
2. Drücke im Textfeld **Text einfügen …**, füge die Worte ein und drücke **Auf die Noten
   verteilen**. (Der [Bereich Bearbeiten](/de/getting-started/inspector/#akkord-und-liedtext) hat dasselbe: **Text für die
   Zeile** und **Ab diesem Schlag verteilen**.)

Der Text wird wie bei Guitar Pro in Silben geschnitten:

- Ein Leerzeichen oder ein Zeilenumbruch beendet eine Silbe.
- Ein Bindestrich beendet eine Silbe ebenfalls und bleibt an ihr: „Hel-lo wor-ld“ wird zu *Hel-*,
  *lo*, *wor-*, *ld*.
- Text in eckigen Klammern, etwa `[Refrain]`, ist ein Kommentar und wird übersprungen.
- Ein zweites Leerzeichen in Folge lässt eine Note ohne Silbe.
- Unterstriche am Ende werden abgeschnitten („You___“ ist „You“).

Die Silben kommen ab dem Cursor auf die gesungenen Noten, über die Takte hinweg. Silben, die vor
dem Ende des Songs keinen Platz mehr finden, entfallen; Taktloft sagt, wie viele. Das ganze
Einfügen ist ein Rückgängig-Schritt.

## Im Bereich Bearbeiten

Steht der Cursor auf einem gesungenen Schlag, hat der Reiter **Note** des Bereichs Bearbeiten
unten eine zugeklappte Zeile **Liedtext** (sie zeigt die Silbe des Schlags): die Zeile, die Silbe
dieses Schlags in der Zeile und das Textfeld zum Einfügen.

## Kopieren und Einfügen

Der Liedtext gehört zum Schlag und wandert beim Kopieren mit. Beim Einfügen mit **Mischen**
bleiben die Silben beider Schläge erhalten; haben beide in derselben Zeile eine, bleibt die, die
schon da war.

## Guitar-Pro-Dateien

Der Liedtext von Guitar-Pro-5-Dateien (eine Spur, fünf Zeilen, jede beginnt in einem Takt) und von
Guitar-Pro-6-, -7- und -8-Dateien wird importiert und wie oben beschrieben auf die gesungenen
Noten dieser Spur verteilt. Guitar-Pro-7- und -8-Dateien, die die Silbe an jedem Schlag speichern,
werden so gelesen, wie sie sind. Die Sonderzeichen von Guitar Pro sind die oben genannten; alles
andere bleibt, wie es geschrieben ist.

Songs mit Liedtext werden in einer neueren Dateistufe der Schläge gespeichert: Ältere Versionen
von Taktloft öffnen sie nicht, statt den Liedtext zu verlieren.
