---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Einen Song öffnen und ändern
description: Eine Guitar-Pro-Datei öffnen, sich darin bewegen und eine Note ändern.
sidebar:
  order: 2
---

## Einen Song öffnen

Starte Taktloft mit der Song-Datei:

```sh
taktloft-desktop "Mein Song.gp"
```

Ohne Datei zeigt Taktloft einen kurzen Demo-Song. Welche Dateien Taktloft öffnen kann, steht
unter [Dateiformate](/de/reference/file-formats/).

Der Song erscheint in einer langen waagrechten Zeile. Jede Spur mit Tabulatur zeigt die Tabs,
Notenschrift und Schlagzeug werden ebenfalls gezeichnet. Dazu kommen Wiederholungszeichen mit
„×3“, Klammern („1.“, „2.“), Sprünge (Segno, Coda, D.C., D.S., Fine), Haltebögen und Bindebögen,
Hammer-ons und Pull-offs („H“, „P“ über der Tab), Slides, Triolen- und andere
Tuplet-Klammern, Vorschlagnoten, Bendings („full“, „½“), Vibrato, Palm Mute (P.M.), Let Ring,
Flageoletts, tote Noten (x), Geisternoten in Klammern und Akzente. Noch nicht gezeichnet:
Tremolopicking und einige seltenere Zeichen. Mit den Zoom-Knöpfen oder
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
Änderungen werden noch nicht gespeichert: Speichern kommt mit dem Editor (Meilenstein M2).
Alle Tastenkürzel stehen in der [Tastenkürzel-Referenz](/de/reference/keyboard-shortcuts/).
:::

Weiter: [den Song abspielen](/de/getting-started/play/).
