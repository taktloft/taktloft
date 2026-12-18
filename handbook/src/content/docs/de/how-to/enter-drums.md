---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Schlagzeug eingeben
description: Schlagzeugnoten mit ihren General-MIDI-Nummern tippen.
source: 688f8b0ea517
---

## Schlagzeugnummern tippen

Auf einer Schlagzeugzeile sind die Ziffern General-MIDI-Schlagzeugnummern, keine Bünde:
<kbd>3</kbd> <kbd>6</kbd> ist die Bassdrum (36), <kbd>3</kbd> <kbd>8</kbd> die Snare,
<kbd>4</kbd> <kbd>2</kbd> die geschlossene Hi-Hat. Tippe beide Ziffern innerhalb von etwa einer
halben Sekunde. Eine Nummer, die nicht im Schlagzeug des Songs liegt, wird mit einer Meldung
abgelehnt. <kbd>↑</kbd> <kbd>↓</kbd> gehen durch die Noten des Schlags, von oben nach unten.
<kbd>Entf</kbd> löscht die Note unter dem Cursor.

Alle anderen Tasten wirken wie bei Saiten: [Tabulatur eingeben](/de/how-to/enter-tab/). Um einen
Groove aus Teilen zu bauen, kopiere ein Muster und [verschmelze](/de/how-to/copy-and-paste/#einfügemodi)
es. Mit [Inhalte einfügen](/de/how-to/copy-and-paste/#inhalte-einfügen) kannst du nur einzelne
Instrumente einfügen (etwa Bassdrum und Snare), Takte mit einem Muster füllen und ein
Instrument umbelegen, zum Beispiel die geschlossene Hi-Hat auf das Ride.

## Das Schlagzeug-Raster

Der Bereich **Schlagzeug-Raster** (Menü **Ansicht** oder <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>D</kbd>)
zeigt eine Schlagzeugspur als Raster: eine Reihe pro Schlagzeugklang, eine Spalte pro Schritt
des Takts. Er liegt unten als Reiter beim Mixer und erscheint von selbst, wenn der Cursor zum
ersten Mal auf eine Schlagzeugzeile kommt. Er folgt dem Takt des Cursors.

Welche Schlagzeugspur er zeigt, wählt er selbst. Hat der Song nur eine Schlagzeugspur, gibt es
nichts zu wählen: Das Raster zeigt sie (und nennt ihren Namen), auf welcher Spur der Cursor auch
steht. Bei mehreren Schlagzeugspuren listet ein Auswahlmenü **Spur** sie mit Namen. Es beginnt
bei der Spur des Cursors, wenn sie eine Schlagzeugspur ist, sonst bei der ersten. Wählst du
eine Spur, springt der Cursor der Partitur auf sie, in dem Takt, in dem er steht, und die
Partitur scrollt dorthin. Kommt der Cursor in der Partitur auf eine andere Schlagzeugspur,
folgt das Auswahlmenü. Ein Song ohne Schlagzeugspur zeigt einen Hinweis: Füge im
[Reiter Song des Bereichs Bearbeiten](/de/getting-started/inspector/#der-reiter-song) mit **Spur hinzufügen** eine hinzu.

- **Klicke** ein Feld, um einen Schlag zu setzen (mf), klicke ein gesetztes Feld, um ihn zu
  löschen. Die Partitur ändert sich sofort, jeder Klick ist ein Rückgängig-Schritt.
- **Umschalt+Klick** auf das fokussierte Feld setzt einen lauten Schlag (f) mit Akzent.
- Das **Mausrad** scrollt vertikal. Halte <kbd>Umschalt</kbd> zum horizontalen Scrollen
  oder <kbd>Strg</kbd> zum Zoomen am Mauszeiger. Ein Klick auf die Prozentzahl setzt den Zoom zurück.
- Im Instrumentenmenü kannst du ein VST3- oder CLAP-Instrument wählen. Taktloft sendet
  General-MIDI-Schlagzeugnoten. Das erste Stereopaar liegt auf der Instrumentenspur. Weitere
  Ausgänge erscheinen rechts daneben als blaue Kanäle im Mixer. Weise die Sounds im Instrument
  den gewünschten Ausgängen zu. Wähle die Kanäle mit Umschalt aus und lege sie per Rechtsklick
  auf einen gemeinsamen Bus. **Timing** und **Humanize**
  verändern Wiedergabe und Mixexport für die gesamte Schlagzeugspur. Die Noten bleiben erhalten.
- <kbd>Alt</kbd> und **Mausrad** über einem gesetzten Feld oder <kbd>Bild auf</kbd> und <kbd>Bild ab</kbd> auf
  einem fokussierten Feld ändern die Lautstärke von ppp bis fff; die Farbe des Felds zeigt sie.
- Die Pfeiltasten wechseln zwischen den Feldern, <kbd>Eingabe</kbd> drückt
  eines, <kbd>Esc</kbd> geht zurück zur Partitur.
- Die automatische **Auflösung** folgt dem Zoom. Du kannst gerade Werte von 1/1 bis 1/64
  oder Triolen von 1/2t bis 1/64t wählen. Bei ausgeschaltetem **Snap** gilt die feinste
  schreibbare Unterteilung. Die Rasterweite ändert die Position der Schläge nicht.
  Jeder Schlag erscheint als Raute. Beim Herauszoomen können sich die Rauten überdecken.
  Ein Klick auf ein belegtes Feld löscht alle Schläge darin. Nur Noten
  in anderen N-tolen (Quintolen, Septolen …) werden nicht gezeigt; der Bereich zählt sie als
  neben dem Raster.

Ein Schlag auf einem Schritt, den eine längere Pause oder Note überdeckt, teilt sie; ein
gelöschter Schlag fügt die Pausen daneben wieder zusammen (bis zur Viertelpause). Nur der Schlag,
den du berührst, ändert sich; Änderungen von Bandkollegen im selben Takt bleiben erhalten. Jeder
Schlag hat seine eigene Lautstärke, im [Reiter Note](/de/getting-started/inspector/#der-reiter-note) als Dynamik der
Note zu sehen.

### Triolen-Schläge

Ein Schlag (eine Viertel) lässt sich in **3 Felder** (Achteltriolen) oder **6 Felder**
(Sechzehnteltriolen) teilen. Er behält die Breite eines geraden Schlags, so bleiben die Schläge
über alle Reihen und mit dem Lineal in einer Linie. Das Lineal zeigt über einem Triolen-Schlag
eine Klammer **3** oder **6**, seine Felder sind getönt.

- Wähle einen oder mehrere Schläge (Klick auf eine Schlagnummer im Lineal oder Felder auswählen)
  und drücke <kbd>T</kbd>: Die Schläge werden Achteltriolen, oder wieder gerade, wenn sie schon
  Triolen sind. **Triole** in der Werkzeugleiste oder ein Rechtsklick ins Raster öffnet ein Menü
  mit Achteltriolen, Sechzehnteltriolen und gerade. Jedes Umschalten ist ein Rückgängig-Schritt.
- Im Song wird nichts zusätzlich gespeichert: Ein Schlag ist ein Triolen-Schlag, wenn die Noten
  der Schlagzeugspur darin eine Triole sind. Ein umgeschalteter Schlag ohne Note gilt nur in
  dieser Sitzung, seine Klammer ist **gestrichelt**; der erste Schlag schreibt die Triole.
- Ein Schlag in einem Triolen-Schlag schreibt eine ganze Triolengruppe in seine Stimme, die den
  Schlag füllt; innerhalb der Gruppe dauert ein Schlag bis zum nächsten.
- **Zurück auf gerade:** Schläge am Anfang des Schlags bleiben, die anderen rücken auf das
  nächste gerade Feld, und eine Meldung sagt, wie viele. Kämen zwei auf dasselbe Feld, wird das
  Umschalten mit einer Meldung abgelehnt. Rückgängig holt die Triole zurück.
- Triolen, die schon im Song stehen (aus Guitar Pro oder in der Partitur eingegeben), erscheinen
  von selbst als Triolen-Schläge. Takte in Achteln (6/8, 12/8 …) bleiben gerade.

**Das ganze Raster in Triolen.** Die Schritte **1/12** und **1/24** zeigen jeden Schlag als Achtel-
bzw. Sechzehnteltriolen. Ein Schlag mit geraden Noten bleibt dort gerade und zeigt seine Noten
auf geraden Feldern.
