---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Akkorddiagramme
description: Einen Akkordnamen über einen Schlag schreiben, auf Wunsch mit einem kleinen Griffbrettdiagramm.
source: cad1551ceac6
---

Ein Schlag kann einen **Akkord** zeigen: seinen Namen (zum Beispiel „Am7“) über dem System und,
wenn du willst, ein kleines Griffbrettdiagramm mit den Punkten, den nicht gespielten (x) oder
leeren (o) Saiten, der Nummer des ersten Bundes und einem Balken über den Saiten eines Barrés.
Akkorde gehören zum System einer Spur: Jedes System hat eine eigene Liste, und jeder Schlag
dieses Systems kann auf einen davon verweisen. Ändert man einen Akkord in der Liste, ändert er
sich überall, wo er gezeigt wird.

Die Akkorde stehen über dem System ihrer Spur, an ihrem Schlag. Sind mehrere Spuren sichtbar,
schreibt jede Spur, die Akkorde benutzt, ihre eigenen über ihr oberstes System; eine Spur ohne
Akkorde bekommt keinen zusätzlichen Platz. Der erste Akkord einer Spur schafft Platz über ihrem
System (ein Name braucht weniger als ein Diagramm), die Systeme darunter rücken also ein Stück
nach unten.

## Einen Akkord auf einen Schlag setzen

1. Setze den Cursor auf den Schlag und öffne den [Bereich Bearbeiten](/de/getting-started/inspector/#akkord-und-liedtext) (<kbd>F2</kbd>).
2. Öffne im Reiter Note die zugeklappte Zeile **Akkord**: **Akkord** listet die Akkorde der Spur. Wähle einen, oder *Kein
   Akkord*, um ihn wegzunehmen.

Bei einer Auswahl gilt die Wahl für jeden gewählten Schlag.

## Aus den Noten

Drücke <kbd>C</kbd>, wenn der Cursor auf einem Schlag mit Noten steht (oder **Neu aus den Noten**
im Bereich Bearbeiten). Taktloft

- benennt den Akkord aus den Noten, die zusammen erklingen (Grundton und Art: Dur, m, 7, maj7,
  m7, sus2, sus4, dim, aug, 5, add9, 6, m6, 9; ein Sept- oder Nonenakkord darf die Quinte
  weglassen, und ein Basston, der nicht der Grundton ist, wird als „C/E“ geschrieben) und
  berücksichtigt Stimmung und Kapodaster,
- zeichnet ein Diagramm aus den Bundnummern der Noten (eine Saite ohne Note wird nicht
  gespielt), mit einem Balken, wo der tiefste gedrückte Bund über mehrere Saiten liegt,
- fügt den Akkord der Liste der Spur hinzu, außer sie hat denselben schon, und setzt ihn auf den
  Schlag.

Passen die Noten zu keiner bekannten Art, hat der Akkord keinen Namen und nur das Diagramm:
tippe im Akkord-Editor einen Namen ein. Ein Schlag ohne Noten lässt sich nicht benennen; Taktloft
sagt es. Das Ganze ist ein Rückgängig-Schritt.

## Einen Akkord bearbeiten

Mit einem Akkord auf dem Schlag zeigt die Zeile **Akkord** unter der **Akkord**-Auswahl seinen Editor:

- **Name:** was über dem System steht.
- **Erster Bund:** der Bund oben im Diagramm. Bei 1 ist die obere Linie der Sattel; höhere Zahlen
  stehen neben dem Gitter.
- **Bünde:** ein Feld pro Saite, die tiefste zuerst (die Nummern sind die Saiten, wie Guitar Pro
  sie zählt, 1 ist die höchste). Tippe eine Bundnummer, 0 für eine leere Saite oder *x* für eine
  Saite, die nicht gespielt wird.
- **Finger:** eine Auswahl pro Saite, die tiefste zuerst: keiner, *T* (Daumen) oder 1 bis 4
  (Zeigefinger bis kleiner Finger). Ein Akkord mit Fingern zeigt sie als kleine Ziffern unter
  seinem Diagramm, unter den Saiten, die sie greifen, wie in Guitar Pro; nur ein Akkord mit
  Fingern braucht den zusätzlichen Platz unter seinem Diagramm.
- **Diagramm anzeigen:** ohne das steht nur der Name.
- **Diesen Akkord löschen** entfernt ihn aus der Liste und von jedem Schlag, der ihn zeigte;
  Rückgängig holt beides zurück.

**Neuer leerer Akkord** fügt einen Akkord ohne Namen und Form hinzu und setzt ihn auf den Schlag,
zum Ausfüllen.

## Kopieren und Einfügen

Ein Akkord geht mit den kopierten Schlägen mit. Beim Einfügen in eine andere Spur bekommen die
Schläge den Akkord dieser Spur, der derselbe ist (gleicher Name und gleiches Diagramm), oder der
Akkord wird ihrer Liste hinzugefügt. In einen anderen Song einzufügen funktioniert genauso.
Rückgängig nimmt auch die Akkorde wieder weg.

## Guitar-Pro-Dateien

Akkordnamen und -diagramme von Guitar-Pro-5-Dateien und von Dateien von Guitar Pro 6, 7 und 8
werden importiert. Ein Akkord, der in der Datei einen Namen, aber kein Diagramm hat, zeigt nur
seinen Namen. Guitar Pro 5 wiederholt das Diagramm an jedem Schlag, der es zeigt; Taktloft behält
einen Akkord pro verschiedenem Diagramm. Der Fingersatz wird
übernommen und unter dem Diagramm gezeichnet; Guitar Pros Schalter, alle Diagramme oder alle
Finger auszublenden, werden nicht benutzt.

Songs mit Akkorden werden in einer neueren Dateistufe gespeichert: ältere Versionen von Taktloft
öffnen sie nicht, statt die Akkorde zu verlieren.
