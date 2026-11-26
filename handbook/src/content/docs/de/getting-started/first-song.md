---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Einen Song öffnen und ändern
description: Eine Guitar-Pro-Datei öffnen, sich darin bewegen und eine Note ändern.
sidebar:
  order: 2
---

## Einen Song öffnen

Drücke <kbd>Strg</kbd>+<kbd>O</kbd> oder klicke links in der Transportleiste auf den Ordner-Knopf und
wähle einen Taktloft-Song (`.tlft`) oder eine Guitar-Pro-Datei (`.gp5`, `.gpx` oder `.gp`). Du kannst eine Datei auch auf das
Taktloft-Fenster ziehen. Der Knopf **Zuletzt** daneben listet die zuletzt geöffneten Songs (die
letzten acht, die es noch gibt; nur in der Desktop-App). Der Song öffnet sich in einem eigenen
Tab neben den Songs, die du offen hast, und die Wiedergabe stoppt. Lässt sich eine Datei nicht
öffnen, sagt eine Meldung warum, und dein bisheriger Song bleibt vorne. Tabs, neue Songs und das
Wechseln zwischen Songs erklärt [An mehreren Songs arbeiten](/de/how-to/several-songs/).

Du kannst Taktloft auch gleich mit der Song-Datei starten:

```sh
taktloft-desktop "Mein Song.gp"
```

Ohne Datei zeigt Taktloft einen kurzen Demo-Song. Welche Dateien Taktloft öffnen kann, steht
unter [Dateiformate](/de/reference/file-formats/).

## Spuren auswählen

Die Liste der **Spuren** steht im **Inspektor** rechts, unter **Song** (Menü **Ansicht** oder
<kbd>F6</kbd>; siehe [den Inspektor](/de/getting-started/inspector/)).

- **Klicke** eine Spur an, um nur diese Spur zu zeigen.
- <kbd>Strg</kbd>+Klick fügt eine Spur hinzu oder nimmt sie wieder weg. <kbd>Umschalt</kbd>+Klick
  fügt alle Spuren von der zuletzt angeklickten bis hierher hinzu.
- **Alle zeigen** bringt alle Spuren zurück.

Nur die gewählten Spuren werden gezeichnet. Die Wiedergabe spielt alle Spuren, außer du
schaltest im [Mischpult](/de/getting-started/play/#spuren-mischen) welche stumm oder auf Solo.
Taktloft merkt sich, wo der Inspektor ist und ob er offen ist. In der Liste gehen <kbd>↑</kbd> <kbd>↓</kbd> und
<kbd>Eingabe</kbd> (mit denselben <kbd>Strg</kbd>- und <kbd>Umschalt</kbd>-Varianten;
die <kbd>Leertaste</kbd> spielt ab, wie überall); <kbd>Esc</kbd> führt zurück zur Partitur.

Der Song erscheint in einer langen waagrechten Zeile. Jede Spur mit Tabulatur zeigt die Tabs,
Notenschrift und Schlagzeug werden ebenfalls gezeichnet. Dazu kommen Wiederholungszeichen mit
„×3“, Klammern („1.“, „2.“), Sprünge (Segno, Coda, D.C., D.S., Fine), Haltebögen und Bindebögen,
Hammer-ons und Pull-offs („H“, „P“ über der Tab), Slides, Triolen- und andere
Tuplet-Klammern, Vorschlagnoten, Bendings („full“, „½“), Vibrato, Palm Mute (P.M.), Let Ring,
Flageoletts, tote Noten (x), Geisternoten in Klammern und Akzente. Außerdem gezeichnet:
Tremolopicking (Balken am Notenhals, auch an den Rhythmushälsen der Tab), Triller („tr“), Slap,
Pop und Tap („S“, „P“, „T“), Einblenden, Ausblenden und Lautstärke-Swells (als Gabel) und die
Ausschläge des Tremolohebels mit ihrer Größe („-full“) und Akkordnamen mit ihren
Griffbrettdiagrammen über dem ersten System ([Akkorddiagramme](/de/how-to/chord-diagrams/)) und
Liedtext unter dem System ([Liedtext](/de/how-to/lyrics/)). Noch nicht gezeichnet: Fermaten,
breites Vibrato, Wah-Wah, Fingersatz und Rasgueado; Taktloft überspringt
auch, was die Dateien dazu speichern. Zeichen überdecken sich nicht: Hilfslinien bekommen Platz
über und unter dem System, Beschriftungen einer Zeile rücken auseinander, und der Name eines
Abschnitts wird gekürzt, wenn bald der nächste beginnt. Mit den Zoom-Knöpfen oder
<kbd>Strg</kbd>+<kbd>+</kbd> und <kbd>Strg</kbd>+<kbd>-</kbd> wird alles größer oder kleiner.
Der Knopf oben wechselt zwischen hellem und dunklem Design; Taktloft startet in dem, das dein
System verwendet.

## Eine Note ändern

1. **Klicke eine Note** in der Tabulatur an. Ein Cursor markiert sie.
2. **Tippe die neue Bundnummer.** Für einen zweistelligen Bund tippst du beide Ziffern rasch
   hintereinander (innerhalb etwa einer halben Sekunde): <kbd>1</kbd> <kbd>2</kbd> ergibt
   Bund 12. Bünde gehen bis 30.
3. **Weiter** mit den Pfeiltasten: <kbd>←</kbd> und <kbd>→</kbd> gehen zum vorigen oder
   nächsten Schlag, <kbd>↑</kbd> und <kbd>↓</kbd> zur Saite darüber oder darunter. Mit
   <kbd>Strg</kbd> springen <kbd>←</kbd> und <kbd>→</kbd> einen ganzen Takt.
4. Eine Zahl auf einer leeren Saite fügt dort eine Note ein. <kbd>Entf</kbd> oder
   <kbd>Rücktaste</kbd> löscht die Note unter dem Cursor.

Vertippt? <kbd>Strg</kbd>+<kbd>Z</kbd> macht es rückgängig, <kbd>Strg</kbd>+<kbd>Y</kbd> oder
<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>Z</kbd> stellt es wieder her. Die Knöpfe
**Rückgängig** und **Wiederholen** tun dasselbe.

:::note
Speichern mit <kbd>Strg</kbd>+<kbd>S</kbd>: Ein Guitar-Pro-Song wird als Taktloft-Datei gespeichert,
das Original bleibt unverändert ([Speichern und Wiederherstellen](/de/how-to/save-and-restore/)).
Mehr zu Noten, Notenwerten, Pausen, Bindungen und Effekten: [Tabulatur eingeben](/de/how-to/enter-tab/).
Alle Tastenkürzel stehen in der [Tastenkürzel-Referenz](/de/reference/keyboard-shortcuts/).
:::

Weiter: [den Song abspielen](/de/getting-started/play/).
