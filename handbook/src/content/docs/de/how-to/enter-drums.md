---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Schlagzeug eingeben
description: Schlagzeugnoten mit ihren General-MIDI-Nummern tippen.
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
- **Umschalt+Klick** setzt einen lauten Schlag (f) mit Akzent.
- Das **Mausrad** über einem gesetzten Feld oder <kbd>Bild auf</kbd> und <kbd>Bild ab</kbd> auf
  einem fokussierten Feld ändern die Lautstärke von ppp bis fff; die Farbe des Felds zeigt sie.
- Die Pfeiltasten wechseln zwischen den Feldern, <kbd>Eingabe</kbd> drückt
  eines, <kbd>Esc</kbd> geht zurück zur Partitur.
- **Schritt** wählt das Raster: Sechzehntel, Achtel, Zweiunddreißigstel oder die Triolenraster
  1/12 und 1/24. **Takte** zeigt einen, zwei oder vier Takte. Schläge, die nicht auf dem
  gewählten Raster liegen (eine Triole auf dem Sechzehntelraster), werden nicht gezeigt; der
  Bereich zählt sie.

Ein Schlag auf einem Schritt, den eine längere Pause oder Note überdeckt, teilt sie; ein
gelöschter Schlag fügt die Pausen daneben wieder zusammen (bis zur Viertelpause). Nur der Schlag,
den du berührst, ändert sich; Änderungen von Bandkollegen im selben Takt bleiben erhalten. Jeder
Schlag hat seine eigene Lautstärke, im [Reiter Note](/de/getting-started/inspector/#der-reiter-note) als Dynamik der
Note zu sehen.
