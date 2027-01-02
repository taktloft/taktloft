---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Das Aussehen der Partitur ändern
description: Papier, Kopf- und Fußzeile, Abstände, Schrift und alles einstellen, was die Notation zeigt.
source: 1037efe95ac1
---

Im Bereich **Seite und Stil** findest du alle Einstellungen für das Aussehen eines Songs. Klicke oben rechts auf **Ansicht** und dann auf **Seite und Stil**
(<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>P</kbd>).

1. Wähle links ein Thema oder tippe oben ein Wort in das Suchfeld.
2. Ändere eine Einstellung. Die Partitur ändert sich sofort.

Mit <kbd>Strg</kbd>+<kbd>Z</kbd> nimmst du eine Änderung zurück.

Ein Punkt neben einer Einstellung heißt, dass du sie geändert hast. Klicke auf den Punkt, um zu [deinem Standard](#dein-standard) zurückzugehen.

Manche Einstellungen siehst du nur auf Seiten. Klicke dann im Bereich auf **Seiten zeigen**. Die Einstellungen sind im Song gespeichert. Alle, die ihn öffnen, sehen also
dasselbe.

## Seite

| Einstellung | Was sie macht |
|---|---|
| **Format** | Das Papier, zum Beispiel A4 oder Letter. Bei **Eigenes Format** wählst du Breite und Höhe, von 80 bis 600&nbsp;mm |
| **Ausrichtung** | **Hochformat** oder **Querformat** |
| **Ränder** | Der leere Platz an jeder Seite, bis 100&nbsp;mm |
| **Titel, auf Seite 1** | Was oben auf Seite 1 steht. Titel, Interpret und den Rest tippst du im [Bereich „Bearbeiten“](/de/getting-started/inspector/#der-reiter-song) im Reiter **Song** |
| **Höhe des Notensystems** | Die Größe der Noten, von 3 bis 12&nbsp;mm. Kleiner heißt: mehr Takte pro Seite |

## Kopf-, Fußzeile

Die Kopfzeile steht oben auf jeder Seite, die Fußzeile unten. Beide haben einen Text links, in der Mitte und rechts.

Klicke in einen Text und tippe. Was Taktloft selbst ausfüllen soll, zum Beispiel Titel oder Seitenzahl, fügst du mit einem Knopf darunter ein:

| Knopf | Im Text |
|---|---|
| **Titel**, **Untertitel** | `%TITLE%`, `%SUBTITLE%` |
| **Interpret**, **Album** | `%ARTIST%`, `%ALBUM%` |
| **Text**, **Musik** | `%WORDS%`, `%MUSIC%` |
| **Tab von**, **Copyright** | `%TABBER%`, `%COPYRIGHT%` |
| **Seite**, **Seiten** (wie viele es sind) | `%PAGE%`, `%PAGES%` |

Auf Seite 1 steht der Titel statt der Kopfzeile. Für beides schalte **Kopfzeile auch auf Seite 1** ein.

## Abstände

Ein **System** ist hier eine Zeile der Partitur mit allen Spuren.

| Einstellung | Was sie macht |
|---|---|
| **Zwischen den Systemen**, **Zwischen den Spuren**, **Noten zu Tabulatur** | Der kleinste Abstand. Wenn Noten mehr Platz brauchen, wächst er |
| **Letztes System ausfüllen** | Die letzte Zeile ist so breit wie die anderen |
| **Systeme über die Seite verteilen** | Die Zeilen füllen die ganze Seite |
| **Striche zwischen den Systemen** | Zwei schräge Striche zeigen, wo die nächste Zeile anfängt |
| **Spurnamen** | In jeder Zeile, nur in der ersten oder nie. Die erste Zeile hat die vollen Namen, die anderen die Kurznamen |

## Text, Schrift

Unter **Alle Texte** wählst du eine Schrift für die ganze Partitur. Unter **Größen** machst du jede Art von Text kleiner oder größer, zum Beispiel Songtext oder
Akkordnamen.

## Akkorde

| Einstellung | Was sie macht |
|---|---|
| **Akkorddiagramme** | Zeigt sie über der Partitur, in einer Liste auf Seite 1 oder an beiden Stellen |
| **Größe** | Klein, mittel oder groß |
| **Diagramme**, **Akkordnamen** | Ohne **Diagramme** siehst du nur die Namen |
| **Fingernummern**, **Leere und stumme Saiten (o, x)** | Zeigt sie in den Diagrammen oder nicht |
| **Gezeigte Bünde** | 4, 5 oder 6 Bünde pro Diagramm |
| **Wiederholter Akkord** | Wenn derselbe Akkord noch einmal kommt: das Diagramm, nur der Name oder nichts |

Wie du Akkorde in deinen Song schreibst, steht unter [Akkordnamen und Akkorddiagramme](/de/how-to/chord-diagrams/).

## Notation

Was du hier ausblendest, hörst du trotzdem.

| Einstellung | Was sie macht |
|---|---|
| **Taktnummern** | In jedem Takt, am Anfang eines Systems, alle 5 Takte oder gar nicht |
| **C für 4/4, durchgestrichenes C für 2/2** | Zeigt die alten Zeichen statt Zahlen |
| **Abschnittsnamen im Rahmen** | Zeichnet einen Rahmen um Namen wie *Strophe* |
| **Rhythmus in der Tabulatur unter Noten** | Zeigt Hälse und Pausen auch im Tab. Ohne das stehen dort nur die Bünde |
| **Hälse, wenn nur Tabulatur da ist**, **Pausen in der Tabulatur** | Zeigt sie in Spuren, die nur Tabs haben |
| **Waagerechte Balken** | Zeichnet die Balken gerade statt schräg |
| **Zeichen für das Triolen-Feeling** | Zeigt das Zeichen für [Swing](/de/how-to/swing-and-grooves/#die-angaben-in-der-partitur) |
| **Tempo**, **Dynamik**, **Crescendo-Gabeln**, **Freier Text**, **Songtext**, **Abschlag und Aufschlag** | Zeigt sie oder nicht. Die Gabeln (die Zeichen für lauter und leiser) brauchen **Dynamik** |
| **H und P über Legato** | Zeigt die Buchstaben bei Hammer-ons und Pull-offs |
| **Linien nach P.M. und let ring** | Zeigt, wie lange ein Palm Mute oder Let Ring dauert |
| **Klavierpedal** | Zeigt das [Pedal](/de/how-to/piano/#das-haltepedal) als Linien oder als *Ped.* und ✱ |
| **Schlüsselwechsel** | Setzt einen neuen [Schlüssel](/de/how-to/clefs-and-octave-signs/#notenschlüssel) vor oder nach den Taktstrich |
| **8 am Schlüssel von Gitarren und Bässen** | Zeigt, dass sie eine Oktave tiefer klingen als geschrieben |
| **TAB-Schlüssel** | Zeigt am Anfang der Zeile das Wort *TAB* |

## Presets

Ein **Preset** merkt sich alle diese Einstellungen unter einem Namen, zum Beispiel *Großdruck*. Du kannst es in jedem Song nutzen.

1. Klicke unten links im Bereich auf den Knopf.
2. Klicke auf **Preset speichern …** und tippe einen Namen.

Um das Preset in einem anderen Song zu nutzen, klicke dort auf den Knopf und wähle den Namen. Um ein Preset zu ändern,
speichere es neu unter demselben Namen. Zum Löschen klicke neben dem Namen auf **✕**.

Wenn du ein Preset änderst oder löschst, ändern sich Songs, die es nutzen, nicht. In einem niedrigen Bereich ist der Knopf das **⋯** oben.

## Dein Standard

So starten alle neuen Songs mit deinem Look:

1. Ändere die Einstellungen in einem Song.
2. Klicke unten links im Bereich auf den Knopf.
3. Klicke auf **Als meinen Standard speichern**.

Die Songs, die du schon hast, ändern sich nicht. Um deinen Standard in einem davon zu nutzen, öffne dieselbe Liste und wähle **Meinen Standard verwenden**.
**Taktlofts Standard** bringt die ursprünglichen Einstellungen zurück.

**Alles zurücksetzen** setzt in diesem Song alles auf deinen Standard zurück. Deine Presets und dein Standard bleiben auf diesem Computer.

## Was du nicht ändern kannst

Wenn du das Stylesheet von Guitar Pro kennst, fehlen dir vielleicht ein paar Einstellungen. Taktloft macht es immer so:

- **Neue Tonarten und Taktarten** am Anfang einer Zeile stehen nur in dieser Zeile.
- **Bendings und Flageoletts** zeigen in der Standardnotation den gegriffenen Ton.
- **Slides** haben eine Linie, aber kein „sl.“.
- **Fingersätze** sind Zahlen.
- **Das Tuning** steht beim Titel.
- **Leere Systeme** bleiben in der Partitur.
- **Alle Texte** haben dieselbe Schrift.

Zeilen- und Seitenumbrüche kannst du noch nicht setzen ([#147](https://github.com/taktloft/taktloft/issues/147)).
