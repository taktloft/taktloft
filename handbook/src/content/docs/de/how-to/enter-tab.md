---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Tabulatur mit der Tastatur eingeben
description: Noten, Notenwerte, Pausen, Haltebögen, Stimmen und Effekte tippen und Takte hinzufügen.
source: ba7dcbfdbd0c
---

Taktloft arbeitet wie Guitar Pro: Du setzt den Cursor an die Stelle für eine Note und tippst.
Alle Tastenkürzel dieser Seite stehen in den [Tastenkürzeln](/de/reference/keyboard-shortcuts/);
die Kacheln im [Reiter Note des Bereichs Bearbeiten](/de/getting-started/inspector/#der-reiter-note) tun dasselbe.

## Den Cursor bewegen

Klicke einen Schlag an oder nimm die Pfeiltasten: <kbd>←</kbd> <kbd>→</kbd> gehen um einen
Schlag, <kbd>↑</kbd> <kbd>↓</kbd> um eine Saite und, über die oberste oder unter die unterste
Saite hinaus, zum Notensystem darüber oder darunter. <kbd>Strg</kbd>+<kbd>←</kbd>
<kbd>Strg</kbd>+<kbd>→</kbd> gehen um einen Takt, <kbd>Pos1</kbd> und <kbd>Ende</kbd> an den
Anfang und das Ende des Takts, mit <kbd>Strg</kbd> an den Anfang und das Ende des Songs.

Am **Endplatz**, dem Platz nach dem letzten Schlag eines nicht vollen Takts, steht wie in
Guitar Pro eine blasse **Geisterpause** in den Noten und in der Tabulatur: der Schlag, den
Tippen dort anfügt, mit dem Notenwert, den er bekommt. Tippe einen Bund, um daraus eine Note zu
machen, oder drück <kbd>Enter</kbd>, um sie als Pause zu behalten. Ein leerer Takt besteht nur
aus dem Endplatz. Nach rechts vom letzten Schlag eines vollen Takts geht es im nächsten Takt weiter.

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

<kbd>+</kbd> macht den Notenwert um eine Stufe kürzer, <kbd>-</kbd> um eine Stufe länger, wie
in Guitar Pro; <kbd>+</kbd> und <kbd>-</kbd> des Ziffernblocks gehen auch. Der
Reiter Note hat eine Kachel für jeden Wert von ganz bis vierundsechzigstel. <kbd>.</kbd> fügt eine
Punktierung hinzu, nochmal drücken nimmt sie weg; der Reiter Note hat auch die doppelte Punktierung. Am Endplatz
vor dem Tippen gewählt, gilt der Wert für den nächsten Schlag. Mit einer Auswahl ändert sich der
Wert aller gewählten Schläge.

## Triolen und andere N-tolen

<kbd>Umschalt</kbd>+<kbd>T</kbd> macht eine Triole (drei in der Zeit von zwei); nochmal
drücken entfernt sie. Quintolen und Septolen sind im Reiter Note.

## Pausen und Haltebögen

<kbd>R</kbd> macht den Schlag zur Pause; am Endplatz fügt es eine Pause an, wiederholtes Drücken
füllt also den Takt mit Pausen. <kbd>Enter</kbd> am Endplatz tut dasselbe: Es behält die
Geisterpause, und der Cursor geht zum nächsten Endplatz; auf einem Schlag tut <kbd>Enter</kbd>
nichts. <kbd>T</kbd> bindet die Note an die vorige auf derselben Saite;
auf einer leeren Saite kopiert es diese Note und bindet sie. <kbd>Einfg</kbd> fügt vor dem
Cursor eine Pause ein, <kbd>Umschalt</kbd>+<kbd>Entf</kbd> löscht den Schlag und schließt die
Lücke.

## Stimmen

Ein Takt hat bis zu vier Stimmen. <kbd>Strg</kbd>+<kbd>1</kbd> bis <kbd>Strg</kbd>+<kbd>4</kbd>
schalten den Cursor auf eine Stimme: auf den nächstgelegenen Schlag dieser Stimme oder auf ihren
Endplatz. Dort beginnt Tippen die Stimme.

## Noten verschieben und transponieren

<kbd>Alt</kbd>+<kbd>↑</kbd> und <kbd>Alt</kbd>+<kbd>↓</kbd> legen die Note auf der Saite des
Cursors auf die Saite darüber oder darunter und behalten ihre Tonhöhe: Der Bund ergibt sich aus
der Stimmung (Bund 5 auf der A-Saite wird zur leeren D-Saite), und der Cursor geht mit.
<kbd>Alt</kbd>+<kbd>Umschalt</kbd>+<kbd>↑</kbd> und <kbd>Alt</kbd>+<kbd>Umschalt</kbd>+<kbd>↓</kbd>
transponieren sie einen Halbton höher oder tiefer, <kbd>Alt</kbd>+<kbd>Umschalt</kbd>+<kbd>Bild ↑</kbd>
und <kbd>Alt</kbd>+<kbd>Umschalt</kbd>+<kbd>Bild ↓</kbd> eine Oktave. Eine transponierte Note
bleibt auf ihrer Saite, solange der Bund passt (0 bis 30); sonst kommt sie auf die nächste freie
Saite, die sie spielen kann. Die Tasten sind dieselben wie in Guitar Pro.

Auf einer Saite ohne Note wirken die Tasten auf alle Noten des Schlags, mit einer Auswahl auf
alle gewählten Noten, als ein Rückgängig-Schritt. Kann eine Note nicht dorthin (es gibt die Saite
nicht, der Bund wäre unter 0 oder über 30, oder die Saite ist belegt), ändert sich nichts, und
eine Meldung sagt warum. Schlagzeugnoten haben keine Tonhöhe und bleiben, wie sie sind. Die
Gruppe **Tonhöhe** im Reiter Note hat dieselben Befehle als Kacheln.

## Noten ins andere System legen

Ein Klavier im Klaviersystem (Reiter Spur, **Notation**) hat zwei Notensysteme, verbunden durch
eine geschweifte Klammer und durchgehende Taktstriche: meist oben die rechte und unten die linke
Hand. <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>↑</kbd> und
<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>↓</kbd> legen die Note unter dem Cursor (alle Noten des
Schlags, wenn der Cursor auf keiner steht) ins System darüber oder darunter, zur selben Zeit und
mit derselben Tonhöhe; mit einer Auswahl alle gewählten Noten, als ein Rückgängig-Schritt. Der
Cursor geht mit.

Im anderen System kommt eine Note in den Schlag, der zu ihrer Zeit mit demselben Notenwert
beginnt (eine Pause oder ein Akkord ohne diese Tonhöhe), möglichst in ihrer eigenen Stimme, sonst
in einer anderen. Gibt es keinen, kommt sie in eine leere Stimme, die den Rhythmus der Stimme der
Note als Pausen übernimmt. Geht beides nicht, ändert sich nichts, und eine Meldung nennt den
Takt. Ein Schlag, dessen Noten alle fortgingen, wird zur Pause. Guitar-Pro- und Taktloft-Dateien
behalten das System jeder Note.

## Effekte

Jede Effekttaste schaltet den Effekt an der Note unter dem Cursor oder an allen gewählten Noten
um: <kbd>P</kbd> Palm Mute, <kbd>I</kbd> ausklingen lassen, <kbd>X</kbd> Dead Note, <kbd>G</kbd>
Ghost Note, <kbd>W</kbd> Vibrato, <kbd>H</kbd> Hammer-on oder Pull-off, <kbd>S</kbd> Slide,
<kbd>B</kbd> Bending, <kbd>A</kbd> Akzent, <kbd>O</kbd> Flageolett. Für den ganzen Schlag:
<kbd>K</kbd> Tremolo Picking, <kbd>D</kbd> Abschlag, <kbd>U</kbd> Aufschlag. Haben alle
gewählten Noten den Effekt schon, entfernt die Taste ihn bei allen.
<kbd>B</kbd> setzt ein Bending von einem Ganzton; andere Bendings (Pre-Bend, Release, ¼ bis 3
Töne) und der Whammy Bar stehen in den [Details des Reiters Note](/de/getting-started/inspector/#bendings-und-whammy-bar);
<kbd>Umschalt</kbd>+<kbd>B</kbd> öffnet den [Bending-Editor](/de/how-to/edit-bends/), der ein Bending Punkt für Punkt formt.

## Anschläge

Ein Schlag kann sagen, wie seine Saiten angeschlagen werden, wie in Guitar Pro. Du setzt das in
der Gruppe **Anschlag** im Reiter Note, oder mit <kbd>D</kbd> und <kbd>U</kbd> für einen
Plektrumanschlag:

- **Abschlag** oder **Aufschlag** mit dem Plektrum (<kbd>D</kbd>, <kbd>U</kbd>): das
  Abstrich-Zeichen (⊓) oder das Aufstrich-Zeichen (V) über der Tabulatur, oder über der
  Notenschrift, wenn die Spur keine Tabulatur hat.
- **Strum** (Brush) abwärts oder aufwärts: ein gerader Pfeil links vom Akkord, in der
  Notenschrift und in der Tabulatur. Ein Strum von den tiefen zu den hohen Saiten (abwärts)
  zeigt nach oben, zu den höheren Noten; einer zurück (aufwärts) nach unten. Ein hier gesetzter
  Strum spielt im natürlichen Tempo eines Strums; einer aus Guitar Pro behält seine Länge.
- **Arpeggio** abwärts oder aufwärts: ein gewellter Pfeil, der Akkord langsam gebrochen, Saite
  für Saite.

Ein Klick auf die gedrückte Kachel nimmt den Anschlag wieder weg. Pausen zeigen keinen Anschlag.

## Dynamik

Jeder Schlag hat eine Dynamik, von *ppp* bis *fff*; ein neuer Song beginnt mit *mf*. Sie
bestimmt, wie laut der Schlag spielt, und die Partitur zeigt sie dort, wo sie sich ändert: unter
der Notenschrift (unter der Tabulatur, wenn eine Spur nur Tabulatur zeigt, unter dem
Schlagzeugsystem bei Schlagzeug), wie in Guitar Pro. Pausen haben keine Dynamik: die nächste
Note zeigt, ob sie sich geändert hat.

<kbd>Alt</kbd>+<kbd>Bild auf</kbd> macht den Schlag unter dem Cursor oder alle gewählten
Schläge eine Stufe lauter (*p* zu *mp*, *mf* zu *f*), <kbd>Alt</kbd>+<kbd>Bild ab</kbd> eine
Stufe leiser. Jeder Schlag geht von seiner eigenen Dynamik aus, ein geschriebenes Crescendo
bleibt also eines. Die Kacheln **Dynamik** im Reiter Note setzen für alle dieselbe Dynamik. Das
Stylesheet kann [die Dynamik ausblenden](/de/how-to/stylesheet/#notation); sie spielt
trotzdem.

### Crescendo und Decrescendo

Eine **Gabel** (Hairpin) macht die Musik über mehrere Schläge lauter (Crescendo, sie öffnet
sich) oder leiser (Decrescendo, sie schließt sich). Wähle die Schläge und klicke unter den
Dynamik-Kacheln auf **Crescendo** oder **Decrescendo**; ein Klick auf die gedrückte Kachel nimmt
die Gabel wieder weg. Die Gabel führt zur Dynamik des Schlags nach ihr: schreib *p* auf ihren
ersten Schlag und *f* auf den Schlag danach, dann ist sie ein Crescendo von *p* zu *f*. Sie
steht unter dem System neben der Dynamik und geht über Taktstriche und Zeilenumbrüche weiter.

Die Wiedergabe folgt ihr: jeder Schlag unter der Gabel ist etwas lauter (oder leiser) als der
vorige, und der Schlag nach ihr spielt in der Zieldynamik. Passt die nächste Dynamik nicht zur
Richtung (ein Crescendo zur selben oder einer leiseren Dynamik, oder es kommt keine mehr),
ändert die Gabel die Lautstärke um eine Stufe, zum Beispiel von *mf* zu *f*. Dateien aus Guitar
Pro 6, 7 und 8 bringen ihre Gabeln mit (Dateien aus Guitar Pro 5 haben keine). **Dynamik
ausblenden** im Stylesheet blendet auch die Gabeln aus; sie spielen trotzdem.

## Takte

<kbd>Strg</kbd>+<kbd>Einfg</kbd> fügt vor dem Takt des Cursors einen leeren Takt ein, in allen
Spuren, mit derselben Takt- und Tonart. <kbd>Strg</kbd>+<kbd>Entf</kbd> löscht den Takt des
Cursors oder die gewählten Takte in allen Spuren; der letzte Takt lässt sich nicht löschen.

## Rückgängig und wiederholen

Jeder Befehl ist ein Rückgängig-Schritt, egal wie viele Noten er berührt.
<kbd>Strg</kbd>+<kbd>Z</kbd> macht rückgängig, <kbd>Strg</kbd>+<kbd>Y</kbd> wiederholt.

## Der Bereich Bearbeiten

Der [Reiter Note des Bereichs Bearbeiten](/de/getting-started/inspector/#der-reiter-note)
(<kbd>F2</kbd>, [Bereiche](/de/getting-started/panels/)) hat dieselben Befehle als Kacheln und
zeigt, was die gewählten Noten haben: Notenwert, Stimme, Dynamik und Spieltechniken sind
hervorgehoben. Sein **Mehr…** öffnet die selteneren Spieltechniken an Ort und Stelle. Takte
einfügen, löschen und verdoppeln sowie Takt- und Tonart stehen im
[Reiter Takt](/de/getting-started/inspector/#der-reiter-takt).
