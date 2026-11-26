---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Der Inspektor
description: Der Bereich rechts mit dem Song, der gewählten Spur und ihren Einstellungen.
sidebar:
  order: 5
---

Der **Inspektor** (Menü **Ansicht** oder <kbd>F6</kbd>) ist ein Bereich rechts, aufgebaut aus
**Abschnitten**, die du auf- und zuklappen kannst (klick auf den Namen eines Abschnitts oder
drück <kbd>Eingabe</kbd> oder <kbd>Leertaste</kbd> darauf). Taktloft merkt sich, welche offen
sind. Die Abschnitte stehen in Gruppen:

## Song

- **Informationen:** Titel, Untertitel, Interpret, Album, Copyright und wer die Tabulatur geschrieben
  hat. Ändere ein Feld und drück <kbd>Eingabe</kbd> oder verlass es; jede Änderung ist ein
  Rückgängig-Schritt.
- **Spuren:** die Liste der Spuren. Klick auf eine Spur, um nur diese zu zeigen;
  <kbd>Strg</kbd>+Klick und <kbd>Umschalt</kbd>+Klick fügen weitere hinzu. Siehe [Spuren
  auswählen](/de/getting-started/first-song/#spuren-auswählen). Die Spur, die du anklickst, ist
  auch die, die die Gruppe darunter zeigt.
- **Master-Effekte:** die Plugins auf dem Master ([Plugins
  hinzufügen](/de/getting-started/play/#plugins-effekte-hinzufügen)).

## Spur

Die Gruppe heißt wie die gewählte Spur. Wähle eine Spur, indem du sie in der Liste anklickst
oder ihr Namensband im [Mischpult](/de/getting-started/play/#spuren-mischen). Ohne Auswahl zeigt
sie die erste Spur.

- **Spur:** Name, Kurzname und Farbe der Spur und eine Taste, um die Spur zu entfernen
  (Rückgängig holt sie zurück). Das Instrument wird angezeigt.
- **Pegel und Panorama:** Fader, Pan-Regler, Mute und Solo der Spur, dieselben Bedienelemente wie
  auf ihrem Kanalzug im Mischpult.
- **Klang:** was die Spur spielt: Automatisch, ein eingebauter Klang oder ein Instrument-Plugin
  mit eigenem Fenster ([Einen Klang für eine Spur wählen](/de/how-to/choose-a-sound/)).
- **Effekte (Inserts):** die Plugins der Spur.
- **Stimmung** (Gitarren und Bässe): die Tonhöhe jeder Saite mit Tasten für einen Halbton hoch
  oder runter, die höchste Saite hinzufügen oder entfernen, und der Kapodaster. Wähle, ob die
  Noten ihre **Bünde** oder ihre **Tonhöhen** behalten (sie werden neu gegriffen; lässt sich eine
  Note auf der neuen Stimmung nicht spielen, ändert sich nichts). Noten auf einer entfernten
  Saite werden gelöscht.

## Auswahl

Mit dem Cursor in den Noten zeigt eine dritte Gruppe die Einzelheiten von Cursor oder Auswahl:

- **Schläge:** Notenwert, Punkte, Tuplet, Dynamik und Pause. Bei einer Auswahl zeigt ein Wert,
  der abweicht, *gemischt*; ein gewählter Wert gilt für alle gewählten Schläge. Am Ende des
  Abschnitts wählt **Akkord** den Akkord über dem Schlag aus den Akkorden der Spur, benennt einen
  neuen aus den Noten des Schlags und bearbeitet ihn: Name, erster Bund, ein Bund pro Saite und
  ob das Diagramm gezeigt wird ([Akkorddiagramme](/de/how-to/chord-diagrams/)). **Liedtext** hat
  die Zeile (1 bis 5), die Silbe des Schlags darin und ein Feld, um einen Text einzufügen und ab
  hier auf die Noten zu verteilen ([Liedtext](/de/how-to/lyrics/)).
- **Noten:** die Effekte (Palm Mute, Ausklingen, tote Note, Geisternote, Vibrato, Hammer-on oder
  Pull-off, Tapping, gebunden, Staccato, Tenuto, Bending, Akzent, Slide, Flageolett), jeder als
  Kontrollkästchen, das *gemischt* sein kann.
- **Takt:** ganz oben **Taktart dieser Spur** (eine eigene Taktart der Spur über einige Takte,
  [Verschiedene Taktarten pro Spur](/de/how-to/polymeter/)), dann Taktart, Tonart, Tempo, Abschnittsname und -buchstabe, Wiederholungen und
  Klammern, Sprungmarken und Sprünge ([Wiederholungen, Klammern und
  Sprünge](/de/how-to/repeats-and-jumps/)), doppelter Taktstrich und Triolen-Feeling des
  Takts am Cursor. Eine neue Takt- oder Tonart gilt für die
  Takte bis zur nächsten Änderung davon, oder nur für diesen Takt, wenn du es so wählst. Die
  Bearbeitungspalette hat Takt- und Tonart und eine Abschnittstaste für denselben Takt.
- **Groove:** Swing und Groove-Vorlage des Abschnitts, zu dem der Takt am Cursor gehört: ein
  Kästchen zum Einschalten, das Raster (Achteln oder Sechzehnteln), der Swing (Regler und Zahl, 50
  bis 75 %), die Vorlage und ihre Stärke. Ein Groove ersetzt beim Abspielen das Triolen-Feeling
  der Takte des Abschnitts, und der Bereich **Takt** sagt das
  ([Swing und Grooves](/de/how-to/swing-and-grooves/)).

Die Spielweise einer Spur erscheint später in der Gruppe Spur.

### Bendings und Whammy-Bar

Die Liste **Bending** im Bereich **Noten** setzt ein Bending mit einer Auswahl: *Bending* (hoch
und gehalten), *Bending und Release* (hoch, gehalten, wieder herunter), *Pre-Bend* (schon
gezogen angeschlagen), *Pre-Bend und Release* (gezogen angeschlagen, gehalten, dann
heruntergelassen) und *Release* (gezogen angeschlagen und sofort heruntergelassen). Eine zweite
Liste, **Bending-Weite (Töne)**, stellt ein, wie weit: ¼, ½, 1, 1½, 2 oder 3 Töne. Die Liste
zeigt die Vorgabe, die die Note hat; eine Kurve, die zu keiner passt, etwa aus einer
Guitar-Pro-Datei, heißt *Eigene Kurve* und behält ihre Form, bis du eine andere Vorgabe wählst.
*Keine* entfernt das Bending. Das Kontrollkästchen **Ganzton-Bending** (und die Taste
<kbd>B</kbd> in der [Palette](/de/how-to/enter-tab/#die-bearbeitungspalette)) setzt weiterhin
ein Bending von einem Ganzton und lässt ein vorhandenes unverändert. **Bending bearbeiten…**
(oder <kbd>Umschalt</kbd>+<kbd>B</kbd>) öffnet den [Bending-Editor](/de/how-to/edit-bends/), in
dem du die Kurve Punkt für Punkt formst.

Der Bereich **Schläge** hat dasselbe für den Whammy-Bar, der zum ganzen Schlag gehört und alle
seine Noten bewegt: *Dive* (nach unten, am Ende gehalten), *Dip* (nach unten und wieder hoch),
*Halten* (unten gehalten) und *Release* (von unten zurück zur Ruhe), mit einer Weite von ½ bis
2½ Tönen. Dives und Dips gehen nach unten. **Whammy-Bar bearbeiten…** öffnet denselben Editor
für den Whammy-Bar des Schlags. Beides wird in den Noten gezeichnet und gespielt
([Techniken, die du hörst](/de/getting-started/play/#techniken-die-du-hörst)).

<kbd>Esc</kbd> führt zurück zu den Noten. Wie jeden Bereich kannst du den Inspektor
[verschieben, als Reiter anordnen, schweben lassen oder in einem eigenen Fenster
öffnen](/de/getting-started/panels/).
