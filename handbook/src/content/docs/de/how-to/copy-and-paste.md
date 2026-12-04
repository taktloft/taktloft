---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Kopieren und Einfügen
description: Auswählen, kopieren, ausschneiden, überschreibend einfügen, einschieben oder verschmelzen, Inhalte einfügen (Rhythmus, Tonhöhen, Effekte, Dynamik, Schlagzeug-Instrumente, mehrere Spuren, andere Stimmungen), Takte füllen und Takte verdoppeln.
source: cad1551ceac6
---

## Auswählen

- <kbd>Umschalt</kbd>+<kbd>←</kbd> <kbd>→</kbd> erweitern die Auswahl um einen Schlag,
  <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>←</kbd> <kbd>→</kbd> um einen Takt,
  <kbd>Umschalt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> auf das Notensystem darüber oder darunter.
- Ein Rechteck aufziehen oder Umschalt+Klick ([Maus](/de/how-to/edit-with-the-mouse/)).
- <kbd>Alt</kbd>+Ziehen wählt nur die Noten im Rechteck
  ([einzelne Noten](/de/how-to/edit-with-the-mouse/#einzelne-noten-auswählen)); kopiert behalten
  sie den Rhythmus ihrer Schläge, die anderen Noten bleiben weg.
- <kbd>Strg</kbd>+<kbd>A</kbd> wählt den ganzen Song, <kbd>Esc</kbd> hebt die Auswahl auf.

Die Auswahl wird auf den Notensystemen gezeigt, die sie umfasst. Die Schleife nutzt ihre Takte
([Schleife](/de/getting-started/play/)).

## Kopieren, Ausschneiden und Einfügen

<kbd>Strg</kbd>+<kbd>C</kbd> kopiert die Auswahl, <kbd>Strg</kbd>+<kbd>X</kbd> schneidet sie
aus (der Inhalt wird zu Pausen), <kbd>Strg</kbd>+<kbd>V</kbd> fügt am Cursor ein. Das erste
kopierte Notensystem geht auf das Notensystem des Cursors, die weiteren auf die Notensysteme darunter.
Schlagzeug lässt sich nicht auf Saiten oder Noten einfügen und umgekehrt; diese Notensysteme werden
mit einer Meldung übersprungen. Zwischen zwei Saiteninstrumenten bleiben die Bünde unverändert
(Saite und Bund bleiben), auch wenn die Stimmung abweicht; Noten auf einer Saite, die das Ziel
nicht hat, etwa Saite 5 auf einem Bass mit vier Saiten, entfallen, und Taktloft sagt, wie
viele. Ein Notensystem mit Saiten und eines mit Tasten werden nach der Tonhöhe umgewandelt.
[Inhalte einfügen](#inhalte-einfügen) kann stattdessen die Tonhöhe beibehalten.

Taktloft legt die Noten auch als ASCII-Tabulatur in die Zwischenablage des Systems, sodass du
sie in einen Text einfügen kannst. Das Einfügen zurück in Taktloft nutzt die exakte Kopie. Hast
du seitdem etwas anderes kopiert (einen Text in einem anderen Programm), liegt das in der
Zwischenablage, und <kbd>Strg</kbd>+<kbd>V</kbd> meldet, dass es nichts einzufügen gibt:
ASCII-Tabulatur liest Taktloft noch nicht.

## Einfügemodi

- **Überschreiben** (<kbd>Strg</kbd>+<kbd>V</kbd>): Die eingefügten Noten ersetzen, was in
  ihrer Zeitspanne liegt.
- **Einschieben** (<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>V</kbd>): Ganze Takte werden vor dem
  Takt des Cursors in allen Spuren eingefügt, mit Taktarten und Tempowechseln (und [Automation](/de/how-to/automation/#kopieren-einfügen-und-arrangieren)); alles andere
  wird vor dem Schlag des Cursors eingeschoben und schiebt den Rest nach rechts.
- **Verschmelzen** (<kbd>Strg</kbd>+<kbd>M</kbd>): Die eingefügten Noten werden mit den
  vorhandenen kombiniert. Kopiere ein Hi-Hat-Muster aus Achteln und verschmelze es mit einem
  Groove aus Bassdrum und Snare in Vierteln, dann hast du einen Takt mit allen dreien; Bassdrum
  und Snare behalten ihre Plätze. Lassen sich die Rhythmen nicht zusammen schreiben, kommen die
  eingefügten Schläge in eine freie Stimme, und Taktloft sagt es.

Ganze Takte nehmen auch die [Automation](/de/how-to/automation/#kopieren-einfügen-und-arrangieren)-Punkte
in ihnen mit (Lautstärke und Panorama der kopierten Spuren und die Gesamtlautstärke).
Überschreiben ersetzt die Punkte in den eingefügten Takten der Spuren, für die die Kopie Punkte
hat; Einschieben fügt sie hinzu (die Punkte nach den eingefügten Takten wandern mit ihren Takten);
Verschmelzen behält die vorhandenen Punkte und ergänzt die neuen. Beim Einfügen in andere Spuren
geht jede Spur an die Spur, in die ihre Noten gehen. Ein Teil eines Takts nimmt keine Automation
mit.

Ein Einfügen ist ein Rückgängig-Schritt.

## Inhalte einfügen

<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>M</kbd> (auch **▾** neben Einfügen im Reiter Note
des Bereichs Bearbeiten) öffnet einen Dialog mit allem, was ein einfaches Einfügen nicht sagen kann.
<kbd>Tab</kbd> springt durch die Felder, <kbd>Eingabe</kbd> fügt ein, <kbd>Esc</kbd> bricht ab.
Taktloft merkt sich deine Wahl, bis du das Fenster schließt.

- **Modus:** Überschreiben, Einschieben oder Verschmelzen, wie oben.
- **Was eingefügt wird.** *Alles* ist das einfache Einfügen. Die anderen schreiben über die
  vorhandenen Noten, an Ort und Stelle, und ignorieren den Modus und die Eigenschaften der Takte:
  - **Nur den Rhythmus:** die Notenwerte und Pausen der Kopie, mit deinen Noten. Die Noten, die
    im Ziel klingen, gehen der Reihe nach auf die klingenden Schläge der Kopie und beginnen von
    vorn, wenn die Kopie mehr hat; eine Note, die in der Kopie mit einem Haltebogen an die davor gebunden ist,
    daran gebunden. Eine Pause der Kopie ist eine Pause. Ein Ziel ohne Noten wird zu Pausen.
  - **Nur Tonhöhen und Bünde:** die Noten der Kopie auf dem eigenen Rhythmus des Ziels, der
    Reihe nach. Das Ziel behält Notenwerte, Pausen, Effekte und Dynamik; die Noten der Kopie
    beginnen von vorn, wenn das Ziel mehr Schläge hat.
  - **Nur Effekte und Artikulationen:** die Noteneffekte (Palm Mute, Bendings, Slides, Akzente
    und so weiter) und die Schlagmarken (Anschläge, Tremolo-Picking, Slap) der Kopie, auf die
    Noten des Ziels gesetzt, die im selben Moment beginnen. Eine Note übernimmt die Effekte der
    Note der Kopie auf derselben Saite (oder Tonhöhe); bei Saiten und Tonhöhen gilt sonst die
    Note an derselben Stelle im Akkord. Bünde, Rhythmus und Dynamik bleiben.
  - **Nur die Dynamik:** die Dynamik des Schlags und die Dynamik der einzelnen Noten, ebenso.
- **So oft einfügen** setzt die Kopie so oft hintereinander, in einem Rückgängig-Schritt.
  **So viele Takte füllen** wiederholt die Kopie, bis so viele Takte voll sind, ab dem Takt des
  Cursors, und schneidet sie am Ende ab: Eine Kopie aus zwei Takten, die fünf Takte füllt, endet
  nach ihrem ersten Takt. Beim Einschieben fügt eine Kopie aus ganzen Takten genau so viele Takte
  ein. Eine Kopie, die nur ein Teil eines Takts ist, wird bis zum Ende des letzten Takts
  wiederholt.
- **In diese Spuren einfügen:** die angekreuzten Spuren, der Reihe nach. Vorgabe sind die Spur
  des Cursors und so viele danach, wie die Kopie Notensysteme hat, wie beim einfachen Einfügen. Eine
  Kopie mit einem Notensystem geht in jede angekreuzte Spur zugleich (auffächern); eine mit mehreren
  gibt ihr erstes Notensystem an die erste angekreuzte Spur, die zweite an die zweite und so weiter.
- **Schlagzeug-Instrumente** (bei einer Schlagzeug-Kopie). Die Instrumente der Kopie stehen in
  einer Liste: Nimm das Häkchen weg, um eines auszulassen. Verschmelzen hält jedes Instrument
  getrennt, ein Hi-Hat-Muster auf einem Groove aus Bassdrum und Snare kommt also hinzu. Beim
  Überschreiben mit ausgelassenen Instrumenten werden nur die eingefügten Instrumente dort
  geleert, wo sie landen: Füge ein Bassdrum-Muster mit nur der Bassdrum an und Hi-Hat und Snare
  des Ziels bleiben. Der Pfeil rechts von jedem Instrument **belegt es um**, auf ein anderes
  Instrument des Sets, etwa die geschlossene Hi-Hat auf das Ride.
- **Bei anderer Stimmung und anderem Instrument** (bei Saiten und Tasten). *Bünde beibehalten*
  ist die Vorgabe. *Tonhöhe beibehalten* sucht für jede Note auf der Stimmung des Ziels Saite
  und Bund: den niedrigsten Bund, der in Reichweite der Hand bei den Noten davor liegt, Akkorde
  auf verschiedenen Saiten. Eine Note, die die Saiten des Ziels nicht erreichen, zu tief oder zu
  hoch, rückt um ganze Oktaven in den Bereich, und Taktloft sagt, wie viele es verschoben hat.
  **Um Oktaven verschieben** verschiebt vorher alle Tonhöhen, zum Beispiel eine Oktave tiefer
  für ein Gitarrenriff auf dem Bass. Eine Note mit Haltebogen bleibt auf ihrer Saite.

Schlagzeug und Melodieinstrumente tauschen nie Noten aus. Abschnitte über alle Spuren
beschreibt [Verdoppeln](#verdoppeln).

## Verdoppeln

<kbd>Strg</kbd>+<kbd>D</kbd> kopiert die gewählten Takte in allen Spuren direkt hinter den
letzten von ihnen, mit Taktarten, Tempowechseln und Abschnittsmarken. Ohne Auswahl verdoppelt
es den Takt des Cursors.
