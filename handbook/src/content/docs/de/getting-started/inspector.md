---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Der Bereich Bearbeiten
description: Der Bereich links mit allem zur Note, zum Takt, zur Spur und zum Song.
sidebar:
  order: 5
source: ba7dcbfdbd0c
---

Der Bereich **Bearbeiten** (Menü **Ansicht** oder <kbd>F6</kbd>) liegt links neben den Noten, wie in Guitar Pro.
Er hat alles, was du einstellen kannst: was die gewählten Noten haben, Taktart und
Wiederholungen des Takts, Klang und Stimmung der Spur und die Angaben zum Song. Früher waren das
zwei Bereiche, die Bearbeitungspalette und der Inspektor; jetzt hat jede Einstellung einen Ort.

## Die vier Reiter

Die Reiter oben teilen den Bereich nach Ebenen:

| Reiter | Was er zeigt | Taste |
|---|---|---|
| **Note** | Notenwerte, Stimme, Anschlag, Dynamik und Spieltechniken der gewählten Noten und ihre Details | <kbd>Umschalt</kbd>+<kbd>F1</kbd> |
| **Takt** | Takte einfügen, löschen und verdoppeln, Takt- und Tonart, Tempo, Abschnitt, Wiederholungen und Sprünge | <kbd>Umschalt</kbd>+<kbd>F2</kbd> |
| **Spur** | Name, Farbe, Pegel, Klang, Effekte, Notation und Stimmung der gewählten Spur | <kbd>Umschalt</kbd>+<kbd>F3</kbd> |
| **Song** | Die Angaben zum Song, sein Stylesheet, seine Spuren, eine Spur hinzufügen, die Master-Effekte | <kbd>Umschalt</kbd>+<kbd>F4</kbd> |

Diese Tasten zeigen den Reiter und lassen den Fokus, wo er ist, so dass du in den Noten
weitertippen kannst. <kbd>F2</kbd> zeigt den Reiter **Note** und setzt den Fokus hinein; noch
einmal gedrückt blendet es den Bereich dort aus. In den Reitern selbst wechseln <kbd>←</kbd> und
<kbd>→</kbd>.

**Der Reiter folgt dem Cursor.** Klickst du eine Note an, zeigt der Bereich den Reiter
**Note**; wählst du ganze Takte, den Reiter **Takt**. Solange der Cursor auf derselben Ebene
bleibt, bleibt der Reiter, wo du ihn hingestellt hast: Du kannst den Reiter **Spur** offen
lassen, während du von Note zu Note gehst.

Unter den Reitern steht, wo du bist: *Guitar 1 › Takt 3 › Stimme 1*, oder bei einer Auswahl
*Takte 3–5 · 18 Schläge · 40 Noten*.

## Der Reiter Note

Der Reiter Note besteht aus Gruppen von Kacheln. Eine Kachel zeigt **was die gewählten Noten
haben** in der Akzentfarbe (sie sieht gedrückt aus): den Notenwert des Schlags, seine Stimme,
seine Dynamik, jede Spieltechnik, die er hat. Haben nur einige der gewählten Noten etwas, hat
seine Kachel einen **gestrichelten Rand** (*gemischt*); ein Klick gibt es allen, ein zweiter
nimmt es allen. Am Endplatz eines Takts zeigt der Reiter die Geisterpause dort: Ihr Notenwert
ist der, den der nächste Schlag bekommt ([Tabulatur eingeben](/de/how-to/enter-tab/)).

Von oben nach unten:

- **Aktionen:** **+ Schlag** und **− Schlag** (einen Schlag vor dem Cursor einfügen, den Schlag
  löschen), Kopieren, Ausschneiden und Einfügen; **▾** zeigt die anderen Arten einzufügen
  (einfügend, zusammenführend, Einfügen spezial). Rückgängig und Wiederherstellen sind in der
  Werkzeugleiste.
- **Notenwerte:** ganze bis Vierundsechzigstel, dann Punktierung, doppelte Punktierung, Triole,
  Quintole und Septole, Pause und Haltebogen. **−** und **+** neben der Überschrift machen die
  Note kürzer oder länger.
- **Stimme** 1 bis 4 und **Anschlag**: Plektrumanschlag, Strum (Brush) oder Arpeggio, jeweils
  ab oder auf, in der Partitur gezeigt ([Anschläge](/de/how-to/enter-tab/#anschläge)).
- **Dynamik:** *ppp* bis *fff*, in der Partitur dort gezeigt, wo sie sich ändert, und die
  Gabeln **Crescendo** und **Decrescendo** über den gewählten Schlägen
  ([Dynamik](/de/how-to/enter-tab/#dynamik),
  [Crescendo und Decrescendo](/de/how-to/enter-tab/#crescendo-und-decrescendo)).
- **Spieltechnik:** Palm Mute, Ausklingen, Dead Note, Ghost Note, Hammer-on oder Pull-off, Slide,
  Bending, Vibrato, Akzent, Flageolett und Tremolo-Picking. **Mehr…** öffnet die übrigen an Ort
  und Stelle: Tapping, Staccato, Tenuto, starker Akzent, künstliches und Pinch-Flageolett,
  Legato-Slide, Pre-Bend, Release, Whammy-Bar-Dive und -Dip. **Weniger…** schließt sie wieder;
  Taktloft merkt sich, was offen ist.
- **Tonhöhe:** die Noten eine Saite nach oben oder unten, einen Halbton oder eine Oktave
  verschieben ([Noten verschieben und transponieren](/de/how-to/enter-tab/#noten-verschieben-und-transponieren)).
- **Details:** was zu einer Spieltechnik gehört, die die Note hat, nur wenn es zählt: die Art
  eines Slides (*Shift* oder *Legato*), eines Akzents (*Akzent* oder *Stark*) und eines
  Flageoletts (*natürlich*, *künstlich*, *Pinch*), und das Bending (unten). Dann drei
  zugeklappte Zeilen, jede mit ihrem Wert rechts: **Whammy Bar**, **Akkord** und **Liedtext**.
  Klick eine an, um sie zu öffnen.

Jede Kachel hat auch eine Taste in den Noten (zeig auf eine Kachel, um sie zu sehen); wer sie
kennt, braucht den Bereich selten.

### Bendings und Whammy Bar

Die Liste **Bending** setzt ein Bending mit einer Auswahl: *Bending* (hoch und gehalten),
*Bending und Release* (hoch, gehalten, wieder herunter), *Pre-Bend* (schon gezogen
angeschlagen), *Pre-Bend und Release* (gezogen angeschlagen, gehalten, dann heruntergelassen) und
*Release* (gezogen angeschlagen und sofort heruntergelassen). Eine zweite Liste,
**Bending-Weite (Töne)**, stellt ein, wie weit: ¼, ½, 1, 1½, 2 oder 3 Töne. Die Liste zeigt die
Vorgabe, die die Note hat; eine Kurve, die zu keiner passt, etwa aus einer Guitar-Pro-Datei,
heißt *Eigene Kurve* und behält ihre Form, bis du eine andere Vorgabe wählst. *Keine* entfernt
das Bending. Die Kachel **Bending** (und die Taste <kbd>B</kbd>) setzt weiterhin ein Bending von
einem Ganzton und lässt ein vorhandenes unverändert. **Bending bearbeiten…** (oder
<kbd>Umschalt</kbd>+<kbd>B</kbd>) öffnet den [Bending-Editor](/de/how-to/edit-bends/), in dem du
die Kurve Punkt für Punkt formst.

Die zugeklappte Zeile **Whammy Bar** hat dasselbe für den Whammy Bar, der zum ganzen Schlag
gehört und alle seine Noten bewegt: *Dive* (nach unten, am Ende gehalten), *Dip* (nach unten und
wieder hoch), *Halten* (unten gehalten) und *Release* (von unten zurück zur Ruhe), mit einer
Weite von ½ bis 2½ Tönen. **Whammy-Bar bearbeiten…** öffnet denselben Editor für den Whammy-Bar
des Schlags. Beides wird in den Noten gezeichnet und gespielt
([Techniken, die du hörst](/de/getting-started/play/#techniken-die-du-hörst)).

### Akkord und Liedtext

**Akkord** wählt den Akkord über dem Schlag aus den Akkorden der Spur, benennt einen neuen aus
den Noten des Schlags und bearbeitet ihn: Name, erster Bund, ein Bund pro Saite und ob das
Diagramm gezeigt wird ([Akkorddiagramme](/de/how-to/chord-diagrams/)). **Liedtext** hat die
Zeile (1 bis 5), die Silbe des Schlags darin und ein Feld, um einen Text einzufügen und ab hier
auf die Noten zu verteilen ([Liedtext](/de/how-to/lyrics/)).

## Der Reiter Takt

- **Aktionen:** **Einf.** fügt einen Takt vor dem des Cursors ein, **Entf.** löscht ihn,
  **Dupl.** verdoppelt den Takt oder die gewählten Takte.
- Die **Taktart** des Takts (zwei Felder und **Vorlagen** mit den gängigen), die **Tonart** und
  Moll, und **Eine Änderung gilt**: bis zur nächsten Änderung davon oder nur für diesen Takt.
- **Tempo** (× entfernt einen Tempowechsel am Takt) und **Tempotext**, der vor der
  [Tempoangabe](/de/how-to/automation/#tempoangaben-in-der-partitur) steht („Allegro“);
  **Abschnittsname** und -buchstabe (leerer Name und Buchstabe entfernen den Abschnitt).
- **Wiederholungen und Volten**, Sprungmarken und Sprünge ([Wiederholungen, Volten und
  Sprünge](/de/how-to/repeats-and-jumps/)), Doppelstrich und **Triolen-Feeling**.
- Zugeklappt: **Groove**, Swing und Groove-Vorlage des Abschnitts, zu dem der Takt gehört: ein
  Kästchen zum Einschalten, das Raster (Achteln oder Sechzehnteln), der Swing (Regler und Zahl, 50
  bis 75 %), die Vorlage und ihre Stärke. Ein Groove ersetzt beim Abspielen das Triolen-Feeling
  der Takte des Abschnitts, und die Felder des Takts sagen das
  ([Swing und Grooves](/de/how-to/swing-and-grooves/)).
- Zugeklappt: **Taktart dieser Spur**, eine eigene Taktart der Spur über einige Takte
  ([Verschiedene Taktarten pro Spur](/de/how-to/polymeter/)).

## Der Reiter Spur

Der Reiter gilt der gewählten Spur; zeig darauf, um ihren Namen zu sehen. Wähle eine Spur, indem
du sie in der Liste des Reiters **Song** anklickst, ihren Namen links neben den Noten
([Spurnamen](/de/getting-started/views/#spurnamen)) oder ihr Namensband im
[Mischpult](/de/getting-started/play/#spuren-mischen). Ohne Auswahl zeigt er die Spur des
Cursors. Seine Abschnitte lassen sich auf- und zuklappen (klick auf den Namen eines Abschnitts
oder drück <kbd>Eingabe</kbd> darauf); Taktloft merkt sich, welche offen sind.

- **Spur:** Name, Kurzname und Farbe der Spur und eine Taste, um die Spur zu entfernen
  (Rückgängig holt sie zurück). Das Instrument wird angezeigt.
- **Pegel und Panorama:** Fader, Pan-Regler, Mute und Solo der Spur, dieselben Bedienelemente wie
  auf ihrem Kanalzug im Mischpult.
- **Klang:** was die Spur spielt: Automatisch, ein eingebauter Klang oder ein Instrument-Plugin
  mit eigenem Fenster ([Einen Klang für eine Spur wählen](/de/how-to/choose-a-sound/)).
- **Effekte (Inserts):** die Plugins der Spur.
- **Notation** (nicht bei Schlagzeug): bei Gitarren und Bässen, ob die Spur **Notenschrift**,
  **Tabulatur** oder beides zeigt (die Notenschrift über der Tabulatur), wie in Guitar Pro; das
  letzte angehakte Kästchen lässt sich nicht abwählen. Beim Klavier und anderen Spuren ohne
  Saiten **Notensysteme**: **Ein System** oder **Klaviersystem**. Klaviersystem fügt unter dem
  ersten ein zweites, leeres System mit Bassschlüssel hinzu, mit ihm durch eine geschweifte
  Klammer und die Taktstriche verbunden (Noten zwischen beiden verschieben
  <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>↑</kbd> und <kbd>↓</kbd>:
  [Noten ins andere System legen](/de/how-to/enter-tab/#noten-ins-andere-system-legen)); Ein System schiebt die Noten des
  zweiten Systems ins erste und entfernt es. Jede Änderung ist ein Schritt für Rückgängig. Takt
  für Takt kommen die Noten des zweiten Systems zu den Schlägen des ersten, wenn beide denselben
  Rhythmus haben, sonst bekommen sie eine eigene Stimme; ist in einem Takt keine Stimme mehr
  frei, nennt Taktloft den Takt und ändert nichts. Guitar-Pro-Dateien bringen die Wahl jeder
  Spur mit.
- **Stimmung** (Gitarren und Bässe): die Tonhöhe jeder Saite mit Tasten für einen Halbton hoch
  oder runter, die höchste Saite hinzufügen oder entfernen, und der Kapodaster. Wähle, ob die
  Noten ihre **Bünde** oder ihre **Tonhöhen** behalten (sie werden neu gegriffen; lässt sich eine
  Note auf der neuen Stimmung nicht spielen, ändert sich nichts). Noten auf einer entfernten
  Saite werden gelöscht.

## Der Reiter Song

- **Informationen:** Titel, Untertitel, Interpret, Album, Copyright und wer die Tabs geschrieben
  hat. Ändere ein Feld und drück <kbd>Eingabe</kbd> oder verlass es; jede Änderung ist ein
  Schritt zum Rückgängigmachen.
- **Stylesheet** (zugeklappt): Papier, Ränder, Systemgröße, Kopf- und Fußzeile und die
  Notationsschalter, mit deiner eigenen Vorgabe ([Das Stylesheet](/de/how-to/stylesheet/)).
- **Spuren:** die Liste der Spuren. Klick auf eine Spur, um nur diese zu zeigen;
  <kbd>Strg</kbd>+Klick und <kbd>Umschalt</kbd>+Klick fügen weitere hinzu. Siehe [Spuren
  auswählen](/de/getting-started/first-song/#spuren-auswählen). Die Spur, die du anklickst, ist
  auch die, die der Reiter **Spur** zeigt.
- **Spur hinzufügen:** eine neue Gitarren-, Bass-, Schlagzeug- oder Klavierspur.
- **Master-Effekte:** die Plugins auf dem Master ([Plugins
  hinzufügen](/de/getting-started/play/#plugins-effekte-hinzufügen)).

## Mit der Tastatur

Jede Gruppe von Kacheln ist ein Halt für <kbd>Tab</kbd>: <kbd>Tab</kbd> und
<kbd>Umschalt</kbd>+<kbd>Tab</kbd> gehen von Gruppe zu Gruppe, die Pfeiltasten (und
<kbd>Pos1</kbd>, <kbd>Ende</kbd>) zwischen den Kacheln einer Gruppe, und <kbd>Eingabe</kbd>
drückt eine (<kbd>Leertaste</kbd> spielt wie überall den Song). Screenreader lesen eine gedrückte
Kachel als „gedrückt“ und eine gemischte als „gemischt“. <kbd>Esc</kbd> führt zurück zu den
Noten. Wie jeden Bereich kannst du den Bereich Bearbeiten [verschieben, als Reiter anordnen,
schweben lassen oder in einem eigenen Fenster öffnen](/de/getting-started/panels/).

In der [Fokus-Ansicht](/de/getting-started/panels/#die-fokus-ansicht) hat die schwebende
Bearbeitungsleiste die gängigen Kacheln; ihr **Mehr…** öffnet den Reiter Note über den Noten,
und <kbd>Esc</kbd> schließt ihn.
