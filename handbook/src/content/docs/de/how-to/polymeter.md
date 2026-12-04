---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Verschiedene Taktarten pro Spur (Polymeter)
description: Eine Spur in ihrer eigenen Taktart spielen lassen, während die anderen in der des Songs bleiben.
source: cad1551ceac6
---

Die meisten Songs haben immer nur eine Taktart, die für alle Spuren gilt. Manche nicht: Ein
Gitarrenriff in 7/8 kann über einem Schlagzeug kreisen, das im 4/4 bleibt, und beide treffen
sich erst nach einigen Takten wieder. Guitar Pro kann das nicht schreiben. Taktloft kann es: Eine
Spur bekommt für einen Bereich von Takten ihre **eigene Taktart**.

## So funktioniert es

- Die Takte des Songs (die *Haupttakte*) bleiben das gemeinsame Raster. Abschnitte,
  Wiederholungen, Tempowechsel und das Arrangieren arbeiten wie immer auf ihnen.
- Über einem Bereich von Haupttakten kann eine Spur **lokale Takte** in einer Taktart deiner Wahl
  haben. Ihre Taktstriche liegen dann zwischen denen der anderen, und alles wird nach der Zeit
  ausgerichtet: Eine Note, die gleichzeitig mit einem Schlagzeugschlag erklingt, steht darüber.
- Die lokalen Takte füllen den Bereich genau aus. Zwei 4/4-Takte sind zwei ganze Noten; in 7/8
  sind das zwei Takte 7/8 und ein letzter, kürzerer Takt 2/8. Dieser letzte Takt ist, wie man
  solche Teile von Hand schreibt (ein Riff in 23/16 über 4/4 endet in einem 13/16-Takt).
- Der Bereich muss an einem Haupttaktstrich beginnen und enden und innerhalb **eines
  Abschnitts** bleiben, damit das Verdoppeln oder Verschieben eines Abschnitts ihn nicht
  zerschneiden kann.
- Das Tempo ist für alle Spuren dasselbe.

## Einer Spur eine eigene Taktart geben

1. Klicke einen Takt der Spur an oder wähle die Takte, die sie umfassen soll
   (<kbd>Umschalt</kbd>+<kbd>Klick</kbd>). Die Auswahl besteht aus ganzen Haupttakten, auch wenn du
   nur einige Noten gewählt hast.
2. Öffne im Reiter **Takt** des Bereichs Bearbeiten **Taktart dieser Spur** (zugeklappt, ganz unten).
3. Wähle die Taktart der neuen Takte (zum Beispiel 7 / 8).
4. Drücke **Eigene Taktart über den Takten … bis …**.

Die Noten, die die Spur in diesen Takten hatte, bleiben erhalten und fließen über die neuen
Taktstriche: Eine Note, die einen neuen Taktstrich überquert, wird in zwei Noten geteilt, die ein
Haltebogen verbindet. Der Cursor geht in den ersten lokalen Takt. Das ist ein Rückgängig-Schritt.

Die Schaltfläche ist grau, mit dem Grund darunter, wenn der Bereich den Beginn eines Abschnitts
überquert oder die Spur dort schon eine eigene Taktart hat.

## In lokalen Takten arbeiten

Alles funktioniert wie in jedem anderen Takt: Bünde tippen, Notenwerte ändern, Kopieren und
Einfügen, das Schlagzeug-Raster. Die Pfeiltasten gehen in zeitlicher Reihenfolge durch die lokalen
Takte, und <kbd>Strg</kbd>+<kbd>Links</kbd> und <kbd>Strg</kbd>+<kbd>Rechts</kbd> springen von
lokalem Takt zu lokalem Takt. Ein lokaler Takt kann über einen Haupttaktstrich hinweg gezeichnet
sein; seine Taktstriche haben eine andere Farbe.

Kopieren und Einfügen arbeitet nach der Zeit: Was du aus einem lokalen Takt kopierst, wird an
derselben Stelle der Takte des Ziels eingefügt, egal welcher Art, und eine Note, die einen
Taktstrich überquert, wird mit einem Haltebogen geteilt.

## Die Taktart eines lokalen Takts ändern

Steht der Cursor in einem lokalen Takt, zeigt die Gruppe die Nummer des Takts in seinem Bereich
und seine Taktart. Ändere sie dort. Der Bereich wird neu gefüllt, damit die Takte weiter den
Haupttakten entsprechen: Die Einstellung **Eine Änderung gilt** bestimmt, ob nur dieser Takt
oder dieser und die folgenden bis zur nächsten Änderung geändert werden.

## Zurück zur gemeinsamen Taktart

Drücke bei einem Cursor in einem lokalen Takt **Zurück zur gemeinsamen Taktart**. Die Noten
kommen wieder auf die Haupttakte, mit Haltebögen geteilt, wo sie Haupttaktstriche überqueren.
Noten, die eine frühere Änderung der Taktart geteilt hat, werden wieder zusammengefügt, wo das
Ergebnis in einen Takt passt, ebenso aufeinanderfolgende einfache Pausen (wenn die
zusammengefügte Pause auf einem Vielfachen ihrer Länge beginnt): Eine Halbe, die ein
3/4-Taktstrich zerschnitten hat, ist im 4/4 wieder eine Halbe. Zwei durch Haltebogen verbundene Noten in einem Takt
werden ebenfalls zu einer längeren Note; eine Note mit Haltebogen und Text, Akkord oder eigener Technik
bleibt unberührt, ebenso Triolen und andere N-tolen. Dasselbe passiert, wenn du eine Taktart
zurückänderst. Das ist ein Rückgängig-Schritt.

## Wenn die Takte nicht mehr aufgehen

Ändern sich die Haupttakte unter einem Bereich (du hast die Taktart eines Haupttakts geändert
oder ein Bandkollege hat einen Takt hineingesetzt, während ihr beide am Song gearbeitet habt),
ergeben die lokalen Takte nicht mehr genau die Takte, die sie ersetzen. Taktloft ändert deine
Noten nicht: Es zeichnet die Taktstriche dieser Spur in der Warnfarbe, und die Gruppe **Taktart
dieser Spur** sagt, um wie viel die Summen abweichen. Drücke **Takte wieder aufgehen lassen**, um
den Bereich neu zu füllen: Der letzte, kurze Takt wird neu gebildet, oder es kommen Takte hinzu.

## Takte einfügen und löschen

Takte, die nach einem lokalen Takt eingefügt werden, kommen hinter den ganzen Bereich. Du kannst
keine Takte in die eigene Taktart einer Spur einfügen und auch nur einen Teil davon löschen:
Taktloft sagt es und tut nichts. Setze die Taktart zuerst auf die gemeinsame zurück, oder lösche
alle ihre Takte (der Bereich geht dann mit).

## Grenzen

- Andere Programme erwarten in allen Spuren dieselben Taktstriche. Taktloft kann noch nicht nach
  Guitar Pro oder MusicXML exportieren; wenn es das kann, werden lokale Takte auf das gemeinsame
  Raster geschrieben, mit Haltebögen, und Taktloft warnt, dass die eigene Taktart verloren geht.
- Das Tempo kann nicht je Spur verschieden sein.
