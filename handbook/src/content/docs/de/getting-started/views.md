---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Die zwei Ansichten
description: Einen Song als eine lange Zeile oder in Zeilen untereinander zeigen.
sidebar:
  order: 4
source: 795e3d8ae053
---

Taktloft zeigt einen Song in einer von zwei Ansichten. Wechsle mit dem Knopf
**Seitenansicht** in der Transportleiste oder mit <kbd>V</kbd>; Taktloft merkt sich deine Wahl für das nächste Mal.
Der Takt, an dem du arbeitest, bleibt beim Wechseln im Bild.

## Scrollen

Du scrollst mit dem Mausrad: in der horizontalen Ansicht seitwärts, in der Seitenansicht nach
oben und unten (<kbd>Umschalt</kbd>+Mausrad scrollt in der horizontalen Ansicht nach oben und
unten, <kbd>Strg</kbd>+Mausrad zoomt). Bildlaufleisten am rechten und unteren Rand der Noten
zeigen, wo im Song du bist; sie erscheinen nur, wenn der Song nicht ins Fenster passt. Zieh den
Griff einer Leiste, oder klicke daneben, um fast einen Bildschirm weiterzuspringen. Eine
Leiste, zu der du mit <kbd>Tab</kbd> gegangen bist, nimmt auch die Pfeiltasten,
<kbd>Bild auf</kbd>/<kbd>Bild ab</kbd>, <kbd>Pos1</kbd> und <kbd>Ende</kbd>.

Während der Song spielt, kannst du frei scrollen; siehe [Scrollen beim Abspielen](/de/getting-started/play/#scrollen-beim-abspielen).

## Spurnamen

Eine Spalte am linken Rand der Noten nennt die Spur jedes Notensystems: ihr Instrumentsymbol,
ihren Namen und ihre Art (etwa „Gitarre, 6 Saiten“), mit einem Streifen in der Farbe der Spur.
Eine dünne Linie in derselben Farbe läuft dort quer über die Noten, wo eine Spur beginnt, so
dass Noten- und Tabulatursystem einer Spur leicht von der nächsten zu unterscheiden sind.

- Die Spalte scrollt nicht seitwärts: Die Namen bleiben, wenn du nach rechts scrollst.
- Scrollst du nach unten und der Anfang einer Spur verlässt das Fenster, bleibt ihr Name oben
  im noch sichtbaren Teil der Spur stehen, bis die nächste Spur ihn wegschiebt.
- In der Seitenansicht hat jede Zeile ihre eigenen Namen.
- In der [Fokus-Ansicht](/de/getting-started/panels/#die-fokus-ansicht) zeigt die Spalte nur die
  Symbole; zeig auf eines, um den Namen zu sehen.
- Klicke einen Namen an, um diese Spur zu wählen (der Reiter **Spur** des Bereichs Bearbeiten zeigt sie).

Um die Spalte auszublenden, nimm im Menü **Ansicht** den Haken bei **Spurnamen** weg, oder
schalte in den [Einstellungen](/de/getting-started/settings/#spurnamen-neben-der-partitur)
**Spurnamen neben der Partitur** aus.

## Horizontale Ansicht

Der ganze Song ist eine lange Zeile, die du mit dem Mausrad seitwärts bewegst. Jeder Takt hat
die Breite, die seine Noten brauchen. In dieser Ansicht bearbeitest du und spielst mit: Wenn
du einen Takt änderst, verschieben sich nur die Takte danach.

## Seitenansicht

Der Song wird in Zeilen (Systeme) umbrochen, die die Fensterbreite ausfüllen und untereinander
stehen, wie in einer gedruckten Partitur. Mit dem Mausrad scrollst du.

- Jede Zeile wird gleichmäßig gedehnt, sodass sie am rechten Rand endet; die letzte Zeile
  wird nur ein wenig gedehnt.
- Jede Zeile beginnt mit Schlüssel und Vorzeichen. Die Taktart steht nur dort, wo sie sich
  ändert.
- Volten und Haltebögen, die in der nächsten Zeile weitergehen, laufen dort weiter.
- Taktnummern stehen über jedem Takt, außer das [Stylesheet](/de/how-to/stylesheet/#notation)
  des Songs schaltet sie aus.
- Wenn du das Fenster in der Größe änderst oder zoomst, wird für die neue Breite neu
  umbrochen.
- Ausgewählte und wiederholte Takte werden Zeile für Zeile hervorgehoben, und die bernsteinfarbene
  Linie wandert beim Abspielen von Zeile zu Zeile; die Ansicht scrollt zur gespielten Zeile.

Klicke eine Note an, um den Cursor dorthin zu setzen. Die Pfeiltasten gehen in die nächste
Zeile weiter.

:::note
Die Seitenansicht ist ein fortlaufendes Scrollen. Papierseiten mit Rändern und Seitenumbrüchen
kommen mit dem Drucken.
:::
