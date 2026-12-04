---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Mit der Maus bearbeiten
description: Klicken, ziehen, doppelklicken und auswählen mit der Maus.
source: cad1551ceac6
---

Maus und [Tastatur](/de/how-to/enter-tab/) bearbeiten denselben Cursor und dieselbe Auswahl.

## Klicken

Ein Klick setzt den Cursor auf den Schlag, der dem Zeiger am nächsten liegt, auf die Saite
darunter. Ein Klick rechts vom letzten Schlag eines nicht vollen Takts setzt ihn auf den
Endplatz, an dem Tippen einen Schlag anfügt. In einem leeren Takt landet der Klick ebenfalls
am Endplatz.

## Auswählen

**Ziehe** ein Rechteck auf, egal wo du anfängst, auch auf einer Note: Es wählt jeden Schlag
darin auf jedem Notensystem, das es berührt. Schon beim Ziehen reicht das Rechteck über die ganze
Höhe dieser Notensysteme (Noten und Tabulatur einer Spur), denn genau das wird ausgewählt: alle Noten
der Schläge, egal wie hoch du es aufziehst. **Umschalt+Klick** wählt vom Cursor, oder von wo
die Auswahl begann, bis zum angeklickten Schlag. Beides geht über mehrere Notensysteme. Siehe
[Kopieren, Ausschneiden und Einfügen](/de/how-to/copy-and-paste/).

### Einzelne Noten auswählen

Halte <kbd>Alt</kbd> und **ziehe**, um nur die Noten im Rechteck auszuwählen, zum Beispiel die
Noten einer Saite in einem Riff. Eine Note zählt, wenn ihre Bundzahl in der Tabulatur oder ihr
Notenkopf in der Notenzeile im Rechteck liegt. Die ausgewählten Noten werden einzeln
hervorgehoben.

- <kbd>Alt</kbd>+Klick auf eine Note wählt nur diese Note.
- <kbd>Umschalt</kbd>+<kbd>Alt</kbd>+Ziehen fügt die Noten im Rechteck zu den schon
  ausgewählten hinzu; <kbd>Umschalt</kbd>+<kbd>Alt</kbd>+Klick fügt eine Note hinzu oder nimmt
  sie wieder heraus.
- <kbd>Esc</kbd> hebt die Auswahl auf.

Noteneffekte (Palm Mute <kbd>P</kbd>, Let Ring, Akzente und die anderen), die
Noteneinstellungen im Bereich Bearbeiten und <kbd>Entf</kbd> ändern dann nur diese Noten. Befehle für
Schläge (Notenwerte, Punktierung, N-tolen, Pausen, Schlageffekte, Dynamik) ändern die Schläge,
in denen eine ausgewählte Note liegt. Kopieren nimmt die Schläge der Auswahl mit ihrem Rhythmus,
darin aber nur die ausgewählten Noten.

Unter Linux verschieben manche Desktops das Fenster, wenn du mit <kbd>Alt</kbd> ziehst. Tut
deiner das, schalte es in seinen Einstellungen ab (oder lege das Fensterverschieben auf
<kbd>Super</kbd>). <kbd>AltGr</kbd> wählt keine einzelnen Noten.

## Eine Note hinzufügen

**Doppelklick** auf eine Saite der Tabulatur fügt eine Note mit dem zuletzt getippten Bund
hinzu. Doppelklick auf einer Notenzeile oder Schlagzeugzeile fügt die Note in dieser Höhe
hinzu: Taktloft errechnet die Tonhöhe aus Schlüssel und Tonart und wählt auf einer Gitarre
unter den freien Saiten die mit dem niedrigsten Bund.

## Eine Note verschieben

Halte <kbd>Strg</kbd> (<kbd>Cmd</kbd> auf dem Mac) und **ziehe eine Note** auf eine andere Saite
ihres Schlags, um sie mit derselben Tonhöhe zu verschieben (der Bund passt sich der neuen Saite
an). Halte beim Loslassen zusätzlich <kbd>Umschalt</kbd>, um stattdessen den Bund zu behalten.
Ziehe sie auf einen anderen Schlag, um sie dorthin zu verschieben. Ziehen ohne <kbd>Strg</kbd>
wählt aus, auch wenn es auf einer Note beginnt. Eine Note, die auf einer Saite landen würde, auf der schon eine Note liegt, wird
abgelehnt.
