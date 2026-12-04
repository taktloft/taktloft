---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Bendings bearbeiten
description: Ein Bending oder den Whammy-Bar im Bending-Editor Punkt für Punkt formen.
source: cad1551ceac6
---

Die Taste <kbd>B</kbd> und die Liste **Bending** im Reiter Note geben einer Note eines der
üblichen Bendings. Für jede andere Form, ein Bending, das hochgeht, zurückkommt und wieder
hochgeht, ein langsames Viertelton-Bending am Ende einer langen Note, gibt es den
**Bending-Editor**. Er arbeitet wie das Bend-Fenster von Guitar Pro.

## Den Editor öffnen

Setze den Cursor auf eine Note oder wähle mehrere Noten aus, dann:

- drücke <kbd>Umschalt</kbd>+<kbd>B</kbd>, oder
- klicke in den **Details** des Reiters Note neben der Liste **Bending** auf **Bending
  bearbeiten…**.

Der Editor öffnet sich mit dem Bending der Note; eine Note ohne Bending beginnt mit einem
einfachen Ganzton-Bending. Haben die ausgewählten Noten verschiedene Bendings, sagt der Editor
das, und **Übernehmen** gibt allen das, das du formst.

## Die Kurve

Die Kurve zeigt, wie weit die Saite gezogen ist, während die Note klingt:

- **Nach rechts:** die Länge der Note von ihrem Anfang (0) bis zu ihrem Ende (1), in
  Zwölfteln. Punkte rasten auf den Zwölfteln ein.
- **Nach oben:** die Tonhöhe in Vierteltönen, von 0 (nicht gezogen) bis 3 Töne: ¼, ½, ¾,
  **full** (ein Ganzton), 1¼, 1½ und so weiter, die Angaben, die in den Noten über dem
  Bending-Pfeil stehen.

Eine Kurve hat 2 bis 4 Punkte, wie in Guitar Pro (ein Anfang, bis zu zwei Punkte dazwischen, ein
Ende). Vor ihrem ersten Punkt hält die Note die Tonhöhe des ersten Punkts, nach dem letzten die
des letzten (die gestrichelte Linie).

- **Punkt hinzufügen:** auf eine freie Stelle der Kurve klicken (solange es weniger als 4 sind).
- **Punkt verschieben:** ziehen. Ein Punkt bleibt zwischen seinen Nachbarn.
- **Punkt entfernen:** doppelt anklicken (eine Kurve behält mindestens 2).

Der ausgewählte Punkt ist gefüllt. Unter der Kurve zeigen **Zeit** und **Tonhöhe** seine Werte
und ändern sie über eine Liste; **Punkt hinzufügen** und **Punkt entfernen** tun dasselbe wie
die Maus.

## Vorgaben

Die Schaltflächen oben ersetzen die Kurve durch eine übliche Form: *Bending*, *Bending und
Release*, *Bending, Release, Bending*, *Pre-Bend* (schon gezogen angeschlagen), *Pre-Bend und
Bending* (gezogen angeschlagen, dann weiter hoch), *Pre-Bend und Release* und *Release*.
**Weite der Vorgabe (Töne)** stellt ein, wie weit sie gehen, ¼ bis 3 Töne; eine Änderung
skaliert auch die Kurve, die du hast.

## Übernehmen oder abbrechen

**Übernehmen** schreibt die Kurve in die Note oder in jede ausgewählte Note, als ein Schritt:
<kbd>Strg</kbd>+<kbd>Z</kbd> nimmt ihn zurück. **Abbrechen**, <kbd>Esc</kbd> oder ein Klick
neben den Editor schließt ihn und ändert nichts. **Kein Bending** entfernt das Bending.

Die Noten zeigen das neue Bending als Pfeile mit ihren Angaben (eine Kurve, die hoch, herunter
und wieder hoch geht, bekommt drei Pfeile), und der Song spielt es so, wie es dasteht
([Techniken, die du hörst](/de/getting-started/play/#techniken-die-du-hörst)).

## Mit der Tastatur

Die Kurve hat den Fokus, wenn sich der Editor öffnet.

| Taste | Was sie tut |
|---|---|
| <kbd>↑</kbd> <kbd>↓</kbd> | Ausgewählter Punkt einen Viertelton höher oder tiefer |
| <kbd>←</kbd> <kbd>→</kbd> | Ausgewählter Punkt ein Zwölftel früher oder später |
| <kbd>Bild ↑</kbd> <kbd>Bild ↓</kbd> | Den Punkt davor oder danach auswählen |
| <kbd>+</kbd> oder <kbd>Einfg</kbd> | Einen Punkt zwischen dem ausgewählten und dem nächsten hinzufügen |
| <kbd>Entf</kbd> | Den ausgewählten Punkt entfernen |
| <kbd>Eingabe</kbd> | Übernehmen |
| <kbd>Esc</kbd> | Abbrechen |
| <kbd>Tab</kbd> | Nächste Schaltfläche oder Liste (bleibt im Editor) |

## Der Whammy-Bar

Der Whammy-Bar gehört zu einem Schlag und bewegt alle seine Noten. **Whammy-Bar bearbeiten…**
in der zugeklappten Zeile **Whammy Bar** des Reiters Note öffnet denselben Editor für ihn. Seine Kurve reicht von 3
Tönen nach unten bis einen Ton nach oben, und seine Vorgaben sind *Dive*, *Dip*, *Halten* und
*Release*.
