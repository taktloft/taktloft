---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Kopieren und Einfügen
description: Auswählen, kopieren, ausschneiden, überschreibend einfügen, einschieben oder verschmelzen und Takte verdoppeln.
---

## Auswählen

- <kbd>Umschalt</kbd>+<kbd>←</kbd> <kbd>→</kbd> erweitern die Auswahl um einen Schlag,
  <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>←</kbd> <kbd>→</kbd> um einen Takt,
  <kbd>Umschalt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> auf die Zeile darüber oder darunter.
- Ein Rechteck aufziehen oder Umschalt+Klick ([Maus](/de/how-to/edit-with-the-mouse/)).
- <kbd>Strg</kbd>+<kbd>A</kbd> wählt den ganzen Song, <kbd>Esc</kbd> hebt die Auswahl auf.

Die Auswahl wird auf den Zeilen gezeigt, die sie umfasst. Die Schleife nutzt ihre Takte
([Schleife](/de/getting-started/play/)).

## Kopieren, Ausschneiden und Einfügen

<kbd>Strg</kbd>+<kbd>C</kbd> kopiert die Auswahl, <kbd>Strg</kbd>+<kbd>X</kbd> schneidet sie
aus (der Inhalt wird zu Pausen), <kbd>Strg</kbd>+<kbd>V</kbd> fügt am Cursor ein. Die erste
kopierte Zeile geht auf die Zeile des Cursors, die weiteren auf die Zeilen darunter.
Schlagzeug lässt sich nicht auf Saiten einfügen und umgekehrt; diese Zeilen werden mit einer
Meldung übersprungen. Bünde bleiben unverändert, wenn die Stimmung abweicht.

Taktloft legt die Noten auch als ASCII-Tabulatur in die Zwischenablage des Systems, sodass du
sie in einen Text einfügen kannst. Das Einfügen zurück in Taktloft nutzt die exakte Kopie. Hast
du seitdem etwas anderes kopiert (einen Text in einem anderen Programm), liegt das in der
Zwischenablage, und <kbd>Strg</kbd>+<kbd>V</kbd> meldet, dass es nichts einzufügen gibt:
ASCII-Tabulatur liest Taktloft noch nicht.

## Einfügemodi

- **Überschreiben** (<kbd>Strg</kbd>+<kbd>V</kbd>): Die eingefügten Noten ersetzen, was in
  ihrer Zeitspanne liegt.
- **Einschieben** (<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>V</kbd>): Ganze Takte werden vor dem
  Takt des Cursors in allen Spuren eingefügt, mit Taktarten und Tempowechseln; alles andere
  wird vor dem Schlag des Cursors eingeschoben und schiebt den Rest nach rechts.
- **Verschmelzen** (<kbd>Strg</kbd>+<kbd>M</kbd>): Die eingefügten Noten werden mit den
  vorhandenen kombiniert. Kopiere ein Hi-Hat-Muster aus Achteln und verschmelze es mit einem
  Groove aus Bassdrum und Snare in Vierteln, dann hast du einen Takt mit allen dreien; Bassdrum
  und Snare behalten ihre Plätze. Lassen sich die Rhythmen nicht zusammen schreiben, kommen die
  eingefügten Schläge in eine freie Stimme, und Taktloft sagt es.

Ein Einfügen ist ein Rückgängig-Schritt.

## Verdoppeln

<kbd>Strg</kbd>+<kbd>D</kbd> kopiert die gewählten Takte in allen Spuren direkt hinter den
letzten von ihnen, mit Taktarten, Tempowechseln und Abschnittsmarken. Ohne Auswahl verdoppelt
es den Takt des Cursors.
