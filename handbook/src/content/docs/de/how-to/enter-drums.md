---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Drums eingeben
description: Einen Beat im Drum-Grid klicken, mit Buchstaben eingeben oder mit Drum-Nummern tippen.
source: 0786ac4b7d29
---

Drums schreibst du im **Drum-Grid**. Dort gibt es eine **Zeile** pro Trommel und eine Kachel pro Schritt. Klicke auf eine
Kachel, und du hast einen Hit.

## Dein erster Beat

1. Wenn der Song noch keine Drums hat, [füge eine Spur hinzu](/de/how-to/add-a-track/) und wähle *Drumset*.
2. Öffne das **Drum-Grid** (<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>D</kbd>).
3. Klicke in der Zeile **Bassdrum** auf die Kacheln der Schläge 1 und 3. Jeder Hit ist eine Raute.
4. Klicke in der Zeile **Snare** auf die Schläge 2 und 4.
5. Klicke auf **Malen** (<kbd>P</kbd>) und zieh über die Zeile **Hi-Hat**. Du bekommst einen Hit an jeder Linie, über die du ziehst.
6. Drücke die <kbd>Leertaste</kbd> zum Anhören.

Klicke auf einen Hit, um ihn zu löschen, oder drücke <kbd>Strg</kbd>+<kbd>Z</kbd>.

Wie du den Beat in den nächsten Takten wiederholst, steht unter
[Drum-Patterns kopieren und ändern](/de/how-to/edit-drum-patterns/).

## Wählen, was die Maus macht

| Modus | Klicken | Ziehen |
| --- | --- | --- |
| **Auswählen** (<kbd>V</kbd>) | bewegt den Cursor | wählt Kacheln aus |
| **Einzeln** (<kbd>N</kbd>) | setzt oder löscht einen Hit | wählt Kacheln aus |
| **Malen** (<kbd>P</kbd>) | setzt oder löscht einen Hit | setzt viele Hits, oder löscht sie, wenn du auf einem Hit anfängst |

Um einen Modus nur kurz zu benutzen, halte seine Taste gedrückt.

## Akzente, Ghost Notes und Velocity

- **Akzent:** Halte <kbd>Umschalt</kbd> gedrückt und klicke. Noch einmal, und der Hit ist wieder normal.
- **Ghost Note** (ein sehr leiser Hit): Halte <kbd>Alt</kbd> gedrückt und klicke. Wenn dein Linux-Desktop <kbd>Alt</kbd>+Klick selbst
  braucht, drücke <kbd>Alt</kbd>+<kbd>Eingabe</kbd>.
- **Neue Hits:** Die Knöpfe **ppp** (sehr leise) bis **fff** (sehr laut) bestimmen ihre **Velocity**. Sie sagt, wie hart die
  Trommel angeschlagen wird.
- **Vorhandene Hits:** Halte in **Einzeln** oder **Auswählen** <kbd>Alt</kbd> gedrückt und zieh den Hit nach oben oder unten.

Je größer die Raute, desto lauter der Hit.

## Feinere Schritte und Triolen

**Auflösung** bestimmt, wie lang ein Schritt ist. **Automatisch** folgt dem Zoom: Für feinere Schritte zoomst du mit
<kbd>Strg</kbd>+Mausrad hinein. Deine Noten bleiben dabei, wie sie sind.

Wenn du weit herausgezoomt bist, können in einer Kachel mehrere Hits liegen. Ein Klick löscht sie alle. Zoome also zuerst
hinein.

### Triolen auf einem Schlag

1. Klicke oben im Grid auf die Zahl eines Schlags. Der Schlag ist ausgewählt.
2. Drücke <kbd>T</kbd>, oder klicke auf **Triole** und wähle **Achteltriolen (3)**. Der Schlag hat drei Kacheln.
3. Setz einen Hit in den Schlag. Ohne Hit ist die Triole weg, wenn du den Song das nächste Mal öffnest.

Mit <kbd>T</kbd> kommst du wieder zurück. Hits dazwischen rücken auf die nächste Kachel.

- Für sechs Kacheln in einem Schlag klicke auf **Triole** und wähle **Sechzehnteltriolen (6)**.
- Für einen ganzen Song in Triolen, zum Beispiel einen Shuffle, stell **Auflösung** auf **1/8t** oder **1/16t**.
- Triolen auf einem Schlag gehen in Takten, die in Vierteln zählen, wie 4/4. In 6/8 oder 12/8 gehen sie nicht.

## Drums mit der Tastatur eingeben

Mit den Pfeiltasten gehst du von Kachel zu Kachel. Ein Buchstabe setzt oder löscht an dieser Stelle einen Hit, egal in welcher
Zeile du bist:

| Taste | Trommel | Taste | Trommel |
| --- | --- | --- | --- |
| <kbd>K</kbd> | Bassdrum | <kbd>U</kbd> | Hohes Tom |
| <kbd>S</kbd> | Snare | <kbd>I</kbd> | Mittleres Tom |
| <kbd>H</kbd> | geschlossene Hi-Hat | <kbd>O</kbd> | Standtom |
| <kbd>J</kbd> | offene Hi-Hat | <kbd>C</kbd> | Crash |
| <kbd>R</kbd> | Ride | | |

- Mit <kbd>Umschalt</kbd> bekommst du einen Akzent, mit <kbd>Alt</kbd> eine Ghost Note.
- <kbd>Eingabe</kbd> setzt oder löscht einen Hit in der Zeile, in der du bist.
- <kbd>1</kbd> bis <kbd>8</kbd> setzen die Velocity von ppp bis fff. <kbd>Bild auf</kbd> und <kbd>Bild ab</kbd> ändern sie um
  eine Stufe.
- <kbd>Strg</kbd>+<kbd>←</kbd> <kbd>→</kbd> springen um einen Takt.
- <kbd>Esc</kbd> geht zurück zur Partitur.

## Drum-Nummern in der Partitur tippen

Du kannst Drums auch in der Partitur schreiben. Jede Trommel hat dort eine Nummer aus **General MIDI**, einer genormten Liste
von Sounds. 36 ist die Bassdrum, 38 die Snare, 42 die geschlossene Hi-Hat. Im Drum-Grid steht die Nummer neben jedem Namen.

Setz den Cursor auf das Drum-System und tippe beide Ziffern schnell hintereinander: <kbd>3</kbd> <kbd>6</kbd> ist eine
Bassdrum. Wenn das Drumset die Nummer nicht hat, sagt dir das eine Meldung. Alle anderen Tasten funktionieren wie bei
[Tabs](/de/how-to/enter-tab/).

## Wie die Noten in der Partitur aussehen

- Ein Hit dauert bis zum nächsten. So ist die Partitur nicht voller Pausen.
- Hände und Füße stehen getrennt: Die Hälse der Hände zeigen nach oben, die der Füße nach unten.
- Quintolen und andere seltene N-tolen zeigt das Drum-Grid nicht. Es sagt dir, wie viele es sind. Bearbeite sie in der
  Partitur.

## Den Sound der Drums wählen

Was die Drums spielt, wählst du im Menü oben links neben dem Namen der Spur. Es gibt das **Taktloft Rock Kit**, den
**SoundFont** und [Drum-Plugins](/de/how-to/choose-a-sound/). Der SoundFont ist eine Sammlung gesampelter Instrumente, die zu Taktloft gehört.

Die Lautstärke einzelner Trommeln stellst du so ein:
[Einzelne Trommeln mischen](/de/how-to/buses-and-sends/#einzelne-trommeln-mischen).

Wenn der Song mehrere Drumspuren hat, wählst du die Spur in einem zweiten Menü. Der Cursor geht dann auch dorthin.

Weiter: [Kopiere und ändere Drum-Patterns](/de/how-to/edit-drum-patterns/) oder
[ordne die Zeilen des Drum-Grids an](/de/how-to/drum-grid-lanes/).
