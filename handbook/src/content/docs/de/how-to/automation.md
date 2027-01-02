---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Automation
description: Eine Spur einblenden, von links nach rechts bewegen oder den Song langsamer machen, mit Kurven über den Takten.
source: e17016f0462b
---

**Automation** bewegt einen Regler für dich, während der Song spielt. Du zeichnest eine Kurve, und ein Regler folgt ihr, zum Beispiel die Lautstärke. So blendest du
eine Gitarre über vier Takte ein.

Zeichnen kannst du an zwei Stellen:

- **Über der Partitur** siehst du Noten und Kurve zusammen. Das ist gut für Lautstärke, Pan und die Einstellungen von **Plugins** (Instrumente und
  Effekte, die du selbst installierst).
- **Im Bereich „Automation“** änderst du auch das Tempo und die Lautstärke des ganzen Songs und tippst genaue Werte.

## Eine Spur einblenden

1. Drücke <kbd>Umschalt</kbd>+<kbd>A</kbd>. Die Noten werden grau, und jede Spur zeigt ihre Lautstärke über den Takten.
2. Wähle oben **Gerade** statt **Stift**.
3. Zieh auf der Spur vom unteren Rand des ersten Takts nach oben zur gestrichelten Linie, ein paar Takte weiter.
4. Drücke noch einmal <kbd>Umschalt</kbd>+<kbd>A</kbd>, um zu den Noten zurückzugehen.
5. Drücke die <kbd>Leertaste</kbd> und hör es dir an.

Die gestrichelte Linie ist 0&nbsp;dB, der untere Rand ist Stille. Mit <kbd>Strg</kbd>+<kbd>Z</kbd> nimmst du die Kurve zurück.

## Über der Partitur zeichnen

- **Werkzeuge:** Der **Stift** zeichnet frei. **Gerade**, **Stufe**, **Exp**, **Log** und **S-Kurve** verbinden zwei Punkte. **Sinus**, **Sägezahn**,
  **Dreieck** und **Rechteck** machen Wellen. Der **Radierer** löscht Punkte.
- **Raster:** Solange **Snap** an ist, springen Punkte auf das Raster. Das Raster wählst du in der Liste daneben.
- **Genauer Wert:** Klicke mit rechts auf einen Punkt und tippe den Wert.

Unter dem Namen der Spur wählst du, was die Kurve ändert: **Lautstärkeregler** oder **Pan**. Bei Pan ist die mittlere Linie die Mitte.

### Die Einstellung eines Plugins ändern

1. Öffne die Liste unter dem Namen der Spur und wähle **+ Hinzufügen …**.
2. Öffne das Plugin und wähle die Einstellung.
3. Klicke auf **← Hinzufügen** und dann auf **Fertig**.

Das geht mit Instrumenten und Effekten im Format VST3. Wenn die Einstellung ein Schalter ist, springt die Kurve zwischen an und aus.

## Der Bereich „Automation“

Wähle im Menü **Ansicht** den Eintrag **Automation** (<kbd>F4</kbd> oder <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>A</kbd>). Jede Lautstärke, jeder Pan und
jedes Tempo, das sich ändert, hat eine **Zeile** mit seiner Kurve. Kurven von Plugins gibt es nur über der Partitur.

1. Öffne für eine neue Zeile **Zeile hinzufügen …** und wähle die Spur und **Lautstärke** oder **Pan**. Für den ganzen Song wähle **Gesamtlautstärke**.
2. Klicke in die Zeile, um einen Punkt zu setzen. Zieh ihn, um ihn zu verschieben.
3. Klicke auf einen Punkt, um ihn auszuwählen. Oben im Bereich kannst du jetzt Wert, Takt und Schlag tippen.

Die Zeile für das Tempo ist immer die erste. Um eine andere Zeile mit allen Punkten zu entfernen, klicke auf **×**.

| Was du willst | So geht es |
|---|---|
| Einen Punkt zwischen die Rasterlinien setzen | Halte <kbd>Umschalt</kbd>, oder stell **Einrasten auf** auf **Aus** |
| Den Wert fein ändern | Halte <kbd>Alt</kbd> und zieh |
| Mehrere Punkte auswählen | Klicke sie mit <kbd>Strg</kbd> an |
| Die ausgewählten Punkte löschen | <kbd>Entf</kbd> |
| Zoomen | **+** und **−**, oder <kbd>Strg</kbd> und das Mausrad |

Auf der Tastatur springst du mit <kbd>Tab</kbd> von Punkt zu Punkt. Die Pfeiltasten verschieben den Punkt. <kbd>Eingabe</kbd> auf einer Zeile setzt einen Punkt
in den Takt des Cursors. Mit <kbd>Esc</kbd> kommst du zurück zur Partitur.

### Die Kurve wählen

Klicke mit rechts auf einen Punkt und wähle, wie der Wert zum nächsten Punkt kommt:

| Kurve | Was sie macht |
|---|---|
| **Sprung** | Bleibt gleich und springt dann |
| **Linear** | Ändert sich gleichmäßig. Das ist der übliche Fade |
| **Exponentiell** | Fängt langsam an und endet schnell |
| **S-Kurve** | Fängt sanft an und endet sanft |

## Das Tempo ändern

1. Klicke in der Zeile **Tempo** an die Stelle, an der sich das Tempo ändern soll.
2. Tippe oben im Bereich unter **BPM** (Schläge pro Minute) das neue Tempo.

Dann wählst du, wie sich das Tempo ändert:

- **Zum neuen Tempo springen:** Wähle für den Punkt **Sprung**.
- **Nach und nach langsamer oder schneller:** Wähle **Linear**. Das Tempo geht dann gleichmäßig zum nächsten Punkt.

Das Tempo eines Takts stellst du auch im Bereich **Bearbeiten** im [Reiter Takt](/de/getting-started/inspector/#der-reiter-takt) ein.

### Tempoangaben in der Partitur

Die Partitur zeigt jeden Tempowechsel als Note und Zahl, zum Beispiel ♩ = 120. Bei einem langsamen Wechsel steht *accel.*, wenn es schneller wird, und
*rit.*, wenn es langsamer wird.

Ein Wort wie *Moderato* tippst du im [Reiter Takt](/de/getting-started/inspector/#der-reiter-takt) neben **Tempo**. Ausblenden kannst du die Angaben unter
[Seite und Stil](/de/how-to/stylesheet/#notation).

## Automation und der Mixer

Ein Regler mit Kurve hat im [Mixer](/de/getting-started/mixer/) ein **A** und bewegt sich, während der Song spielt.

- **Lautstärke:** Die Kurve kommt zum Fader dazu. Mit dem Fader machst du also weiter die ganze Spur lauter oder leiser.
- **Pan:** Die Kurve ersetzt den Pan-Regler. Er wirkt wieder, wenn du die Kurve entfernst.

## Kopieren, einfügen und anordnen

Wenn du ganze Takte kopierst, kommen ihre Kurven mit. Das gilt auch, wenn du einen [Abschnitt](/de/how-to/arrange-sections/) verschiebst oder
verdoppelst. Wenn du nur einen Teil eines Takts kopierst oder [Inhalte einfügen](/de/how-to/paste-special/) nimmst, bekommst du die Noten ohne die
Kurven.

Die Kurven von Plugins wandern nicht mit den Takten. Zeichne sie an der neuen Stelle neu.
