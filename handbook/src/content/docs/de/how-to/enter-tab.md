---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Tabulatur mit der Tastatur eingeben
description: Noten, Notenwerte, Pausen, Haltebögen, Stimmen und Effekte tippen und Takte hinzufügen.
---

Taktloft arbeitet wie Guitar Pro: Du setzt den Cursor an die Stelle für eine Note und tippst.
Alle Tastenkürzel dieser Seite stehen in den [Tastenkürzeln](/de/reference/keyboard-shortcuts/);
die Tasten der Bearbeitungspalette tun dasselbe.

## Den Cursor bewegen

Klicke einen Schlag an oder nimm die Pfeiltasten: <kbd>←</kbd> <kbd>→</kbd> gehen um einen
Schlag, <kbd>↑</kbd> <kbd>↓</kbd> um eine Saite und, über die oberste oder unter die unterste
Saite hinaus, zum Notensystem darüber oder darunter. <kbd>Strg</kbd>+<kbd>←</kbd>
<kbd>Strg</kbd>+<kbd>→</kbd> gehen um einen Takt, <kbd>Pos1</kbd> und <kbd>Ende</kbd> an den
Anfang und das Ende des Takts, mit <kbd>Strg</kbd> an den Anfang und das Ende des Songs.

Am **Endplatz**, dem Platz nach dem letzten Schlag eines nicht vollen Takts, ist der Cursor
ein dünner Kasten ohne Note. Dort fügt Tippen einen Schlag an. Ein leerer Takt besteht nur aus
dem Endplatz. Nach rechts vom letzten Schlag eines vollen Takts geht es im nächsten Takt weiter.

## Bünde tippen

Tippe eine Ziffer, um den Bund der Note auf der Saite des Cursors zu setzen oder dort eine Note
einzufügen. Am Endplatz fügt die Ziffer einen neuen Schlag an. Zwei Ziffern innerhalb von etwa
einer halben Sekunde ergeben einen zweistelligen Bund (<kbd>1</kbd> <kbd>2</kbd> ist Bund 12);
Bünde gehen bis 30. Ein Bund, den das Instrument nicht spielen kann (die Saite gibt es nicht),
wird mit einer Meldung abgelehnt. <kbd>Entf</kbd> oder <kbd>Rücktaste</kbd> löscht die Note oder
die Noten der Auswahl.

Der neue Schlag bekommt den Notenwert des vorigen; eine Reihe Achtel braucht den Wert also nur
einmal. Auf einer Schlagzeugzeile sind die Ziffern die General-MIDI-Schlagzeugnummer, siehe
[Schlagzeug eingeben](/de/how-to/enter-drums/).

## Notenwerte und Punktierung

<kbd>+</kbd> und <kbd>-</kbd> machen den Notenwert um eine Stufe länger oder kürzer. Die
Palette hat eine Taste für jeden Wert von ganz bis vierundsechzigstel. <kbd>.</kbd> fügt eine
Punktierung hinzu, nochmal drücken nimmt sie weg; die Palette hat auch die doppelte Punktierung. Am Endplatz
vor dem Tippen gewählt, gilt der Wert für den nächsten Schlag. Mit einer Auswahl ändert sich der
Wert aller gewählten Schläge.

## Triolen und andere N-tolen

<kbd>Umschalt</kbd>+<kbd>T</kbd> macht eine Triole (drei in der Zeit von zwei); nochmal
drücken entfernt sie. Quintolen und Septolen sind in der Palette.

## Pausen und Haltebögen

<kbd>R</kbd> macht den Schlag zur Pause; am Endplatz fügt es eine Pause an, wiederholtes Drücken
füllt also den Takt mit Pausen. <kbd>T</kbd> bindet die Note an die vorige auf derselben Saite;
auf einer leeren Saite kopiert es diese Note und bindet sie. <kbd>Einfg</kbd> fügt vor dem
Cursor eine Pause ein, <kbd>Umschalt</kbd>+<kbd>Entf</kbd> löscht den Schlag und schließt die
Lücke.

## Stimmen

Ein Takt hat bis zu vier Stimmen. <kbd>Strg</kbd>+<kbd>1</kbd> bis <kbd>Strg</kbd>+<kbd>4</kbd>
schalten den Cursor auf eine Stimme: auf den nächstgelegenen Schlag dieser Stimme oder auf ihren
Endplatz. Dort beginnt Tippen die Stimme.

## Effekte

Jede Effekttaste schaltet den Effekt an der Note unter dem Cursor oder an allen gewählten Noten
um: <kbd>P</kbd> Palm Mute, <kbd>I</kbd> ausklingen lassen, <kbd>X</kbd> Dead Note, <kbd>G</kbd>
Ghost Note, <kbd>W</kbd> Vibrato, <kbd>H</kbd> Hammer-on oder Pull-off, <kbd>S</kbd> Slide,
<kbd>B</kbd> Bending, <kbd>A</kbd> Akzent, <kbd>O</kbd> Flageolett. Für den ganzen Schlag:
<kbd>K</kbd> Tremolo Picking, <kbd>D</kbd> Abschlag, <kbd>U</kbd> Aufschlag. Dynamik steht in
der Palette. Haben alle gewählten Noten den Effekt schon, entfernt die Taste ihn bei allen.
<kbd>B</kbd> setzt ein Bending von einem Ganzton; andere Bendings (Pre-Bend, Release, ¼ bis 3
Töne) und der Whammy Bar stehen im [Inspektor](/de/getting-started/inspector/#bendings-und-whammy-bar);
<kbd>Umschalt</kbd>+<kbd>B</kbd> öffnet den [Bending-Editor](/de/how-to/edit-bends/), der ein Bending Punkt für Punkt formt.

## Takte

<kbd>Strg</kbd>+<kbd>Einfg</kbd> fügt vor dem Takt des Cursors einen leeren Takt ein, in allen
Spuren, mit derselben Takt- und Tonart. <kbd>Strg</kbd>+<kbd>Entf</kbd> löscht den Takt des
Cursors oder die gewählten Takte in allen Spuren; der letzte Takt lässt sich nicht löschen.

## Rückgängig und wiederholen

Jeder Befehl ist ein Rückgängig-Schritt, egal wie viele Noten er berührt.
<kbd>Strg</kbd>+<kbd>Z</kbd> macht rückgängig, <kbd>Strg</kbd>+<kbd>Y</kbd> wiederholt.

## Die Bearbeitungspalette

Die Palette links (<kbd>F2</kbd>, [Bereiche](/de/getting-started/panels/)) hat dieselben Befehle
als Tasten, in Gruppen:

- **Notenwerte:** Ganze bis Vierundsechzigstel, dann Punktierung, doppelte Punktierung, Triole, Quintole,
  Septole, Pause und Haltebogen (⌒).
- **Stimme:** 1 bis 4 (<kbd>Strg</kbd>+<kbd>1</kbd> … <kbd>4</kbd>).
- **Dynamik:** *ppp* bis *fff*.
- **Spieltechnik:** Palm Mute (P.M.), Let Ring, Dead Notes und Ghost Notes,
  Hammer-on/Pull-off, Slide, Bend, Vibrato, Akzent, Flageolett, Tremolo Picking und die
  Anschlagsrichtung. **Mehr…** öffnet den [Inspektor](/de/getting-started/inspector/), der jeden
  Effekt der gewählten Noten mit seinen Arten hat (welcher Slide, welches Flageolett).
- **Schlag:** kürzer, länger, einen Schlag einfügen, ihn löschen.
- **Takt:** einfügen, löschen, doppeln, einen Abschnitt beginnen oder entfernen, und Taktart
  und Tonart.
- **Bearbeiten:** kopieren, ausschneiden, einfügen, einfügen mit Verschieben, einfügen mit
  Verschmelzen, rückgängig, wiederholen.

Jede Gruppe ist ein Halt für <kbd>Tab</kbd>; die
Pfeiltasten wechseln zwischen ihren Tasten, <kbd>Eingabe</kbd> drückt eine (die
<kbd>Leertaste</kbd> spielt ab). <kbd>Esc</kbd> geht zurück zur Partitur. Halte den Zeiger über eine Taste, um Name und
Tastenkürzel zu sehen.
