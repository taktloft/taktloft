---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: "Automation: Lautstärke, Panorama und Tempo im Zeitverlauf"
description: "Eine Spur einblenden, das Panorama wandern lassen, am Ende langsamer werden: Lautstärke, Panorama und Tempo als Kurven über den Song zeichnen."
source: 4e4704482f6e
---

**Automation** verändert eine Einstellung, während der Song läuft: eine Gitarre, die über vier
Takte eingeblendet wird, ein Keyboard, das von links nach rechts wandert, ein Ritardando am
Schluss. Du zeichnest sie als Kurve im **Automationsbereich**, eine Spur pro Einstellung.
Guitar-Pro-Dateien, die solche Änderungen schon enthalten, bringen sie als Spuren mit
([Umsteigen von Guitar Pro](/de/coming-from-guitar-pro/)).

## Den Bereich öffnen

Drücke <kbd>F4</kbd> oder wähle **Automation** im Menü **Ansicht**. Er liegt als Reiter beim
Mischpult am unteren Rand ([die Bereiche](/de/getting-started/panels/)). Oben sind die Takte des
Songs nummeriert, darüber stehen die Abschnittsnamen; der Takt mit dem Cursor ist umrandet, und
während der Song spielt, markiert eine Linie den Takt, der gerade klingt. Der Bereich hat eine
eigene Zeitleiste und einen eigenen Zoom: mit den Knöpfen **+** und **−** oder
<kbd>Strg</kbd>+Mausrad. Er scrollt dem Cursor nach. (Seine Takte stehen nicht auf einer Linie
mit den Spalten der Partitur.)

## Die Spuren

Der Bereich zeigt eine Spur nur, wenn sie etwas zu zeigen hat:

- **Tempo**, sobald der Song ein Tempo hat (hat er, wenn du es nicht entfernt hast).
- **Gesamtlautstärke**, die Lautstärke des ganzen Songs.
- **Lautstärke** und **Panorama** jeder Spur.

Wähle **Spur** → **Spur hinzufügen …** und eine Spur, um sie zu zeigen; sie erscheint leer. Im
Song gespeichert wird sie erst, wenn sie einen Punkt hat. Das **×** am linken Ende einer Spur
entfernt sie mit ihren Punkten (Rückgängig holt sie zurück).

Eine Lautstärkespur ist in Dezibel (−60 ist stumm, +6 das Maximum) und wird zum Regler der Spur im
Mischpult **addiert**: 0 dB in der Spur heißt „wie der Regler sagt“, der Regler bleibt also deine
Grundeinstellung. Eine Panoramaspur (−100 links … 100 rechts) **ersetzt** das Panorama des Reglers,
solange der Song spielt. Vor dem ersten Punkt einer Spur und nach dem letzten bleibt der Wert
stehen.

## Punkte zeichnen

- **Klicke auf freie Fläche** in einer Spur, um einen Punkt zu setzen. Er rastet auf dem Raster
  ein, das du unter **Einrasten auf** gewählt hast (Takt, Schlag, Achtel, Sechzehntel oder aus);
  mit <kbd>Umschalt</kbd> setzt du ihn frei.
- **Ziehe** einen Punkt, um ihn in Zeit und Wert zu verschieben. Wert und Takt werden beim Ziehen
  angezeigt; geschrieben wird erst beim Loslassen, das ist ein einziger Rückgängig-Schritt. Mit
  <kbd>Strg</kbd> oder <kbd>Alt</kbd> änderst du den Wert in feinen Schritten, mit
  <kbd>Umschalt</kbd> ignorierst du das Raster. Mehrere Punkte wählst du mit
  <kbd>Strg</kbd>+Klick oder <kbd>Umschalt</kbd>+Klick; sie bewegen sich gemeinsam.
- <kbd>Entf</kbd> oder <kbd>Rücktaste</kbd> löscht die gewählten Punkte.
- Zahlen tippst du so ein: Wähle einen Punkt, dann erscheinen Wert, Takt und Schlag in der
  Werkzeugleiste. Ein Doppelklick auf einen Punkt springt ins Wertfeld.

Jede Änderung ist ein Rückgängig-Schritt: <kbd>Strg</kbd>+<kbd>Z</kbd> funktioniert auch im Bereich.

## Die Kurve zwischen den Punkten

Jeder Punkt hat eine **Form**: die Kurve **von diesem Punkt zum nächsten**. Wähle einen Punkt und
die Form in der Werkzeugleiste, oder klicke den Punkt mit der rechten Maustaste an:

| Form | Was sie tut |
|---|---|
| **Sprung** | Hält den Wert und springt beim nächsten Punkt. |
| **Linear** | Eine Gerade. Bei der Lautstärke ist das eine gleichmäßige Blende: gleich viele Dezibel pro Sekunde. |
| **Exponentiell** | Erst langsam, am Ende schnell. |
| **S-Kurve** | An beiden Enden sanft. |

Die Form des letzten Punkts hat keine Wirkung. Liegen zwei Punkte an derselben Stelle, springt der
Wert dort.

## Die Tempospur

Die Tempospur zeigt die Tempowechsel des Songs und kennt nur **Sprung** (das Tempo wechselt beim
nächsten Punkt) und **Linear** (eine allmähliche Änderung, **Accelerando** oder **Ritardando**,
bis zum nächsten Punkt). Klicke, um einen Tempowechsel zu setzen; das Feld BPM ist das Tempo in
Schlägen pro Minute. Der erste Tempowechsel am Anfang des Songs kann seinen Wert ändern, aber
nicht seine Stelle. Tempopunkte lassen sich wie die der anderen Spuren gemeinsam auswählen und bearbeiten (siehe
unten). Es ist dasselbe Tempo, das du im
[Reiter Takt des Bereichs Bearbeiten](/de/getting-started/inspector/#der-reiter-takt) für einen Takt eintragen kannst, der aber nur den
Taktanfang erreicht; die Spur reicht auch in einen Takt hinein.

## Tempoangaben in der Partitur

Jeder Tempowechsel steht über dem System an seinem Takt oder Schlag, wie in Guitar Pro: der
Schlag als Note und wie viele pro Minute (♩ = 120, ♩. = 80 für punktierte Viertel), hinter dem
Text des Tempos, wenn es einen hat („Moderate ♩ = 120“). Eine allmähliche Änderung trägt
**accel.**, wenn das nächste Tempo schneller ist, und **rit.**, wenn es langsamer ist.

Der Text ist das Feld **Tempotext** im
[Reiter Takt des Bereichs Bearbeiten](/de/getting-started/inspector/#der-reiter-takt): Er gehört
zum Tempowechsel am Anfang des Takts, in dem der Cursor steht; ein Text an einem Takt ohne
Tempowechsel setzt dort einen, mit dem geltenden Tempo. Guitar-Pro-Dateien bringen ihre
Tempotexte mit (Guitar Pro 5 bis 8). **Tempo ausblenden** im Stylesheet blendet die Angaben aus
([Stylesheet](/de/how-to/stylesheet/#notation)).

## Mehrere Punkte auswählen

In jeder Spur, auch in der Tempospur, nimmt <kbd>Umschalt</kbd>+Klick oder <kbd>Strg</kbd>+Klick
einen Punkt in die Auswahl auf oder heraus. Ziehst du einen der gewählten Punkte, bewegen sich
alle, in Zeit und Wert; die Pfeiltasten und die Formtasten wirken auf alle, und <kbd>Entf</kbd>
löscht alle. Das Verschieben oder Löschen mehrerer Punkte ist ein einziger Rückgängig-Schritt. In
der Tempospur bleibt der erste Tempowechsel beim Verschieben am Anfang des Songs, und der Song
behält mindestens einen Tempowechsel.

## Mit der Tastatur

Mit <kbd>Tab</kbd> springst du von Punkt zu Punkt und von Spur zu Spur. Auf einem Punkt verschieben
<kbd>←</kbd> und <kbd>→</kbd> ihn um einen Rasterschritt, <kbd>↑</kbd> und <kbd>↓</kbd> ändern den
Wert um einen Schritt (mit <kbd>Strg</kbd> um einen feinen), <kbd>Entf</kbd> löscht ihn. Auf einer
Spur (nicht auf einem Punkt) setzt <kbd>Eingabe</kbd> einen Punkt am Takt des Cursors.
<kbd>Esc</kbd> kehrt zur Partitur zurück.

## Kopieren, Einfügen und Arrangieren

Automation reist mit der Musik. Beim Kopieren **ganzer Takte** nimmst du die Punkte in ihnen mit:
die der kopierten Spuren und der Gesamtlautstärke. Beim Einfügen landen sie in den Spuren, in die
du einfügst: **Überschreiben** ersetzt die Punkte in den eingefügten Takten (nur in den Spuren,
für die die Kopie Punkte hat), **Einschieben** fügt sie hinzu und verschiebt die folgenden Punkte
mit ihren Takten, **Verschmelzen** behält, was da ist, und ergänzt. Ein Teil eines Takts nimmt
keine mit, ebenso wenig „Einfügen speziell“. [Einen Abschnitt zu verdoppeln](/de/how-to/arrange-sections/)
kopiert auch seine Punkte, und beim Verschieben gehen sie mit. Beim Löschen von Takten werden die
Punkte darin verborgen; Rückgängig holt sie zurück.

## Gut zu wissen

- Beim Spielen ändern sich Lautstärke und Panorama etwa alle 20 Millisekunden, das klingt glatt;
  ein Sprung dauert etwa 10 Millisekunden. Es ist nicht sample-genau, was ein Regler auch nicht
  braucht.
- Die Regler und Pan-Regler im [Mischpult](/de/getting-started/play/#spuren-mischen) folgen den
  Spuren (mit **A** markiert). Ein Takt, der zweimal gespielt wird (Wiederholung), zeigt den Wert
  der Spur an seiner Stelle; das weicht von dem Gehörten nur dort ab, wo eine Blende vom einen
  Durchgang in den nächsten läuft.
- Solch einen Regler oder Pan-Regler kannst du jederzeit bewegen, auch während der Song spielt.
  Solange du den Regler hältst, zeigt er deine Grundeinstellung; lässt du los, zeigt er wieder
  die Spur zur neuen Grundeinstellung addiert. Der Pan-Regler setzt das Panorama des Kanals,
  das wieder gilt, sobald die Panoramaspur entfernt ist. Die Automationsspur selbst bleibt
  unverändert.
- Plugin-Parameter lassen sich noch nicht automatisieren.
