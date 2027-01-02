---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Akkordnamen und Akkorddiagramme schreiben
description: Einen Akkordnamen über einen Schlag schreiben, auf Wunsch mit Griffbild.
source: 8d2c0fbe2b12
---

Taktloft erkennt einen Akkord an seinen Noten und zeichnet das Akkorddiagramm dazu.

## Aus den Noten

1. Setz den Cursor auf einen Schlag mit mindestens zwei Noten.
2. Drücke <kbd>C</kbd>. Über dem System erscheinen Name und Diagramm.

Taktloft beachtet dabei Tuning und Capo. Wenn es den Akkord nicht kennt, erscheint nur das Diagramm. Dann
[tippst du den Namen selbst](#einen-akkord-bearbeiten).

Es kennt Dur- und Mollakkorde und Powerchords (5). Dazu kommen 6, m6, 7, maj7, m7, 9, add9, sus2, sus4, dim und aug. Spielt der Bass
einen anderen Ton als den Grundton, steht das im Namen, zum Beispiel C/E.

## Einen Akkord wieder verwenden

Jede Spur hat eine Liste ihrer Akkorde. So setzt du einen davon auf einen anderen Schlag:

1. Setz den Cursor auf den Schlag oder wähle mehrere Schläge aus.
2. Öffne im Bereich **Bearbeiten** im Reiter **Note** (<kbd>F2</kbd>) den Abschnitt **Akkord**.
3. Wähle den Akkord aus der Liste. Um den Akkord wegzunehmen, wähle **Kein Akkord**.

## Einen Akkord bearbeiten

1. Setz den Cursor auf einen Schlag mit dem Akkord.
2. Öffne im Bereich **Bearbeiten** im Reiter **Note** (<kbd>F2</kbd>) den Abschnitt **Akkord**.
3. Ändere die Felder.

Der Akkord ändert sich auf jedem Schlag der Spur, auf dem du ihn benutzt.

| Feld | Was es macht |
|---|---|
| **Name** | Der Name über dem System |
| **Erster Bund** | Der oberste Bund im Diagramm |
| **Bünde** | Ein Feld pro Saite, die tiefste zuerst: ein Bund, `0` für eine leere Saite oder `x` für eine, die du nicht spielst |
| **Finger** | Der Finger für jede Saite: 1 (Zeigefinger) bis 4 (kleiner Finger) oder T (Daumen) |
| **Akkorddiagramm anzeigen** | Ohne Häkchen steht nur der Name da |

**Diesen Akkord löschen** nimmt den Akkord aus der Liste und von allen Schlägen.

Um einen Akkord ohne Noten zu zeichnen, klicke auf **Neuer leerer Akkord** und fülle die Felder aus.

## Das Aussehen der Diagramme ändern

Öffne [Seite und Stil](/de/how-to/stylesheet/#akkorde) und wähle **Akkorde**. Dort stellst du die Größe der Diagramme ein oder
blendest alle aus. Du wählst auch, wo sie stehen: über den Noten, in einer Liste auf Seite 1 oder an
beiden Stellen.

## Akkorde kopieren

Wenn du Schläge kopierst, kommen ihre Akkorde mit, auch in eine andere Spur oder einen anderen Song.

## Akkorde aus Guitar Pro

Taktloft liest die Akkordnamen, Diagramme und Finger aus Dateien von Guitar Pro 3 bis 8.
