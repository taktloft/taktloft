---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Die Bereiche anordnen
description: Die Bereiche um die Noten ein- und ausblenden, verschieben und abreißen.
sidebar:
  order: 4
---

Das Fenster von Taktloft ist wie das von Guitar Pro aufgebaut: die Werkzeugleiste oben, die
Noten in der Mitte und **Bereiche** darum herum. Standardmäßig:

- Das **Schlagzeug-Raster** liegt als Reiter beim Mischpult unten ([Schlagzeug eingeben](/de/how-to/enter-drums/)).
- Die **Bearbeitungspalette** links (<kbd>F2</kbd>): Notenwerte, Effekte und Taktsymbole zum
  Bearbeiten, in Gruppen ([Tabulatur eingeben](/de/how-to/enter-tab/)).
- Der **Inspektor** rechts (<kbd>F6</kbd>): der [Song und die gewählte
  Spur](/de/getting-started/inspector/), samt Spurenliste.
- Das [**Mischpult**](/de/getting-started/play/#spuren-mischen) unten (<kbd>F8</kbd>).
- Die **Spurübersicht** liegt als Reiter beim Mischpult (<kbd>F9</kbd>), siehe unten.

Die Noten bleiben immer in der Mitte und immer im Hauptfenster. Alles andere kannst du nach
Wunsch anordnen; Taktloft merkt sich die Anordnung.

## Die Spurübersicht

Wie das Spurenfeld von Guitar Pro zeigt die **Spurübersicht** jede Spur in einer Zeile, mit
einem Raster der Takte des Songs: Ein Takt ist in der Farbe der Spur gefüllt, wo die Spur
spielt, und leer, wo sie pausiert. Über dem Raster stehen die Abschnitte (Intro, Strophe, …)
und die Taktnummern. Der Takt mit dem Cursor ist umrandet, und während der Song spielt,
leuchtet der Takt, der gerade klingt.

Klick auf einen Takt, um den Cursor dorthin zu setzen, auf diese Spur. Jede Zeile hat auch ein
kleines Mischpult: **M** (stumm), **S** (solo) und einen Lautstärkeregler (ein Doppelklick setzt
ihn auf 0 dB). Es sind dieselben Einstellungen wie im
[Mischpult](/de/getting-started/play/#spuren-mischen); ein Klick auf den Namen einer Spur zeigt
ihre Einstellungen im Inspektor.

## Ein- und ausblenden

Öffne das Menü **Ansicht** in der Werkzeugleiste. Jeder Bereich hat ein Häkchen; wähle ihn, um
ihn ein- oder auszublenden. Bereiche haben auch eine Taste (Funktionstasten, damit sie auf jeder
Tastaturbelegung funktionieren):

| Bereich | Taste |
|---|---|
| Bearbeitungspalette | <kbd>F2</kbd> |
| Inspektor | <kbd>F6</kbd> |
| Mischpult | <kbd>F8</kbd> |
| Spurübersicht | <kbd>F9</kbd> |

Eine Taste zeigt den Bereich und setzt den Fokus hinein. Ist der Bereich sichtbar, der Fokus aber
woanders, setzt die Taste den Fokus dorthin. Drückst du sie noch einmal, während der Fokus im
Bereich ist, verschwindet er wieder, und der Fokus geht zurück zu den Noten. In einem Bereich
führt auch <kbd>Esc</kbd> zurück zu den Noten. <kbd>Strg</kbd>+<kbd>F6</kbd> setzt den Fokus von
den Noten weiter zu jedem sichtbaren Bereich, <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>F6</kbd>
geht zurück.

## Einen Bereich verschieben

Mit der Maus ziehst du den Reiter eines Bereichs und lässt ihn am linken, rechten, oberen oder
unteren Rand der Noten oder eines anderen Bereichs los: Eine farbige Fläche zeigt, wohin er
kommt. Lässt du ihn in der Mitte eines anderen Bereichs los, teilen sich beide den Platz als
Reiter (zum Beispiel Palette und Inspektor an einer Stelle). Zieh die Linie zwischen zwei Flächen, um ihre Größe zu ändern. Die Noten selbst lassen
sich nicht verschieben, und auf ihre Mitte kann nichts abgelegt werden.

Mit der Tastatur nutzt du das Menü **Ansicht**. Unter der Liste der Bereiche gilt **Verschieben
nach** für den Bereich, den du zuletzt benutzt hast:

- **Links**, **Rechts**, **Unten**, **Oben** dockt ihn an diesem Rand der Noten an.
- **Schwebend im Fenster** hebt ihn als kleines Fenster über die Noten, das du ziehen und in der
  Größe ändern kannst.
- **Eigenes Fenster** öffnet ihn in einem eigenen Fenster (siehe unten).

Mit einem Rechtsklick auf den Reiter eines Bereichs bekommst du dieselben Möglichkeiten und
**Ausblenden**.

## Eigene Fenster

Ein Bereich in einem eigenen Fenster bleibt Teil von Taktloft: Er funktioniert wie vorher, folgt
dem hellen oder dunklen Design und der Größe der Oberfläche, und die Funktionstasten gehen auch
dort. Schließt du das Fenster, kehrt der Bereich dorthin zurück, wo er herkam. Lässt sich ein
Fenster nicht öffnen (zum Beispiel wegen eines Pop-up-Blockers), schwebt der Bereich stattdessen
im Hauptfenster, und eine Meldung sagt es dir.

Startest du Taktloft neu, kommen Bereiche, die in eigenen Fenstern waren, schwebend im
Hauptfenster zurück; öffne sie wieder in eigenen Fenstern, wenn du sie dort haben willst. Schließt
du das Hauptfenster, schließen sich auch die Bereichsfenster.

Eigene Fenster funktionieren im Browser und in der Desktop-App. In der Desktop-App sind sie in
dieser Version neu und unter Linux geprüft; unter Windows sind sie noch nicht bestätigt. Kann das
System das Fenster nicht erstellen, schwebt der Bereich stattdessen im Hauptfenster, wie oben
beschrieben.

## Zurücksetzen

**Ansicht** → **Anordnung zurücksetzen** bringt jeden Bereich an seinen Standardplatz. Taktloft
tut das auch von selbst, einmal, wenn eine neue Version die Standardanordnung so ändert, dass
deine gespeicherte nicht mehr passt.
