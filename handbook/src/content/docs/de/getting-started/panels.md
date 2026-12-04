---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Die Bereiche anordnen
description: Die Bereiche um die Partitur ein- und ausblenden, verschieben und abreißen.
sidebar:
  order: 4
source: 86ba9673574e
---

Das Fenster von Taktloft hat zwei Ansichten: **Studio**, mit allen Bereichen rund um die Partitur,
und **Fokus**, nur mit der Partitur (siehe [die Fokus-Ansicht](#die-fokus-ansicht) unten). Im
Studio:

- Die **Titelleiste** oben enthält die Tabs deiner offenen Songs, den Namen des Songs (zugleich das
  [Suchfeld](/de/getting-started/search/), <kbd>Strg</kbd>+<kbd>K</kbd>), den
  Schalter **Studio | Fokus**, den Knopf für das Farbschema (Sonne oder Mond) und die
  Einstellungen (Zahnrad).
- Darunter die **Transportleiste**: Öffnen und Speichern, Rückgängig und Wiederholen, der
  runde Knopf **Abspielen**, eine Anzeige mit Takt, Tempo, Taktart und Tonart am Cursor,
  **Schleife**, **Metronom**, **Einzähler** und das Tempo, und rechts das Menü **Ansicht**,
  **Seitenansicht** und der Zoom.
- Die **Leiste** am linken Rand hat einen Knopf für jeden Bereich: Er leuchtet, solange der
  Bereich zu sehen ist. Ein Klick zeigt den Bereich (oder holt seinen Reiter nach vorne), ein
  Klick auf einen leuchtenden Knopf blendet ihn aus. In einem schmalen Fenster macht die
  Leiste der Partitur Platz; das Menü Ansicht und die Tasten unten erreichen weiterhin jeden
  Bereich.
- Die Partitur in der Mitte, mit den **Bereichen** darum herum. Standardmäßig:

- Der Bereich **Bearbeiten** links, wie in Guitar Pro (<kbd>F6</kbd>, oder <kbd>F2</kbd> für seinen Reiter Note):
  was die gewählten Noten haben, der Takt, die gewählte Spur und der Song, in vier Reitern
  ([der Bereich Bearbeiten](/de/getting-started/inspector/)), samt Spurenliste. Die Spurnamen
  stehen links neben den Noten ([Spurnamen](/de/getting-started/views/#spurnamen)).
- Die **Spurübersicht** unten (<kbd>F9</kbd>), siehe unten, mit dem
  [**Mischpult**](/de/getting-started/play/#spuren-mischen) als zweitem Reiter (<kbd>F8</kbd>).
- Das **Schlagzeug-Raster** und der Bereich **Automation** (<kbd>F4</kbd>) sind zunächst nicht
  sichtbar; öffne sie mit ihren Tasten oder über das Menü Ansicht, dann liegen sie ebenfalls als
  Reiter beim Mischpult ([Schlagzeug eingeben](/de/how-to/enter-drums/),
  [Automation](/de/how-to/automation/)).

Die Partitur bleibt immer in der Mitte und immer im Hauptfenster. Alles andere kannst du nach
Wunsch anordnen; Taktloft merkt sich die Anordnung.

## Die Spurübersicht

Wie das Spurenfeld von Guitar Pro zeigt die **Spurübersicht** jede Spur in einer Zeile, mit
einem Raster der Takte des Songs: Ein Takt ist eine Kachel in der Farbe der Spur, wo die Spur
spielt, und eine schlichte graue Kachel, wo sie pausiert. Das Raster füllt die Breite des
Bereichs. Darüber stehen die Abschnitte (Intro, Strophe, …) und die Taktnummern. Der Takt mit
dem Cursor ist umrandet, und während der Song spielt, markiert eine bernsteinfarbene Linie den
Takt, der gerade klingt.

Klick auf einen Takt, um den Cursor dorthin zu setzen, auf diese Spur: Die Noten scrollen zu
diesem Takt und zum Notensystem der Spur. Ein Klick auf den Namen einer Spur springt zu dieser
Spur in dem Takt, in dem der Cursor steht, und zeigt ihre Einstellungen im Bereich Bearbeiten. Ist die
Spur in den Noten ausgeblendet, wird sie wieder eingeblendet.

Um Takte auszuwählen, ziehe über sie, auch über mehrere Spuren, oder klicke einen Takt an und
dann mit <kbd>Umschalt</kbd> einen anderen. Das ist dieselbe Auswahl wie in den Noten (dort wird
sie ebenfalls gezeigt): <kbd>L</kbd> spielt sie in der Schleife, <kbd>Strg</kbd>+<kbd>C</kbd>
kopiert sie und so weiter. Ein Klick ohne <kbd>Umschalt</kbd> hebt sie auf.

Das Auge links in jeder Zeile blendet die Spur in den Noten ein oder aus, wie die Spurliste im
Bereich Bearbeiten. Mindestens eine Spur bleibt sichtbar. Ausgeblendete Spuren sind in der Übersicht
abgedunkelt.

Jede Zeile hat auch ein kleines Mischpult: **M** (stumm), **S** (solo), einen Lautstärkeregler
(ein Doppelklick setzt ihn auf 0 dB) und, während der Song spielt, eine Pegelanzeige (grün,
bernsteinfarben bei hohem Pegel, rot kurz vor dem Übersteuern). Es sind dieselben Einstellungen
wie im [Mischpult](/de/getting-started/play/#spuren-mischen).

## Ein- und ausblenden

Klicke den Knopf des Bereichs in der Leiste links, oder öffne das Menü **Ansicht** in der
Transportleiste. Jeder Bereich hat ein Häkchen; wähle ihn, um
ihn ein- oder auszublenden. Bereiche haben auch eine Taste (Funktionstasten, damit sie auf jeder
Tastaturbelegung funktionieren):

| Bereich | Taste |
|---|---|
| Bearbeiten | <kbd>F6</kbd>; <kbd>F2</kbd> zeigt seinen Reiter Note |
| Mischpult | <kbd>F8</kbd> |
| Spurübersicht | <kbd>F9</kbd> |
| Automation | <kbd>F4</kbd> |
| Einstellungen | <kbd>Strg</kbd>+<kbd>,</kbd> |

Eine Taste zeigt den Bereich und setzt den Fokus hinein. Ist der Bereich sichtbar, der Fokus aber
woanders, setzt die Taste den Fokus dorthin. Drückst du sie noch einmal, während der Fokus im
Bereich ist, verschwindet er wieder, und der Fokus geht zurück zur Partitur. In einem Bereich
führt auch <kbd>Esc</kbd> zurück zur Partitur. <kbd>Strg</kbd>+<kbd>F6</kbd> setzt den Fokus von
den Noten weiter zu jedem sichtbaren Bereich, <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>F6</kbd>
geht zurück. In den [Einstellungen](/de/getting-started/settings/#tastenkürzel) kannst du den
Bereichen andere Tasten geben.

## Einen Bereich verschieben

Mit der Maus ziehst du den Reiter eines Bereichs. Eine farbige Fläche zeigt, wohin er kommt; wo
keine erscheint, kann er nicht hin, und beim Loslassen passiert nichts.

- **An der Partitur:** Lässt du ihn nahe am linken, rechten, oberen oder unteren Rand der Partitur
  los, dockt er an dieser Seite an. Sind dort schon Bereiche, kommt er als Reiter dazu.
- **Als Reiter:** Lässt du ihn auf der Reiterleiste eines anderen Bereichs los, neben dessen
  Titel, oder in seiner Mitte, teilen sich beide den Platz als Reiter (zum Beispiel der Bereich
  Bearbeiten und die Spurübersicht an einer Stelle).
- **Einen Bereich teilen:** Lässt du ihn nahe am Rand eines anderen Bereichs los, bekommt jeder
  die Hälfte des Platzes. Links und rechts der Partitur stehen höchstens zwei Bereiche
  **übereinander**, oben und unten höchstens zwei **nebeneinander**. Ein dritter kommt als
  Reiter dazu.
- **In ein eigenes Fenster:** Zieh den Reiter aus dem Fenster von Taktloft hinaus und lass ihn
  dort los: Der Bereich öffnet sich allein in einem eigenen Fenster an dieser Stelle (die
  Bereiche, mit denen er Reiter teilte, bleiben). Ziehst du den leeren Teil einer Reiterleiste,
  kommen alle ihre Reiter mit.

Die Partitur selbst lässt sich nicht verschieben, und auf ihre Mitte kann nichts abgelegt werden.

**Größe ändern:** Zieh die Linie zwischen zwei Flächen. Wo sich zwei Linien treffen (ein T oder
ein Kreuz), leuchtet unter dem Zeiger ein kleines Quadrat auf und der Zeiger wird zum
Vierfachpfeil: Ziehst du es, änderst du die Größen in beiden Richtungen zugleich. Wird ein
Bereich verschoben, behalten die anderen ihre Größe, und die Partitur bekommt den Platz, der übrig
bleibt.

Mit der Tastatur nutzt du das Menü **Ansicht**. Unter der Liste der Bereiche gilt **Verschieben
nach** für den Bereich, den du zuletzt benutzt hast:

- **Links**, **Rechts**, **Unten**, **Oben** dockt ihn an diesem Rand der Partitur an.
- **Schwebend im Fenster** hebt ihn als kleines Fenster über die Partitur, das du ziehen und in der
  Größe ändern kannst.
- **Eigenes Fenster** öffnet ihn in einem eigenen Fenster (siehe unten).
- **Fenster mit *Bereichen***, eins für jedes offene eigene Fenster, verschiebt ihn als Reiter
  in dieses Fenster.

Mit einem Rechtsklick auf den Reiter eines Bereichs bekommst du dieselben Möglichkeiten und
**Ausblenden**.

## Eigene Fenster

Ein eigenes Fenster kann mehrere Bereiche aufnehmen: Zieh den Reiter eines anderen Bereichs aus
dem Hauptfenster hinein und lass ihn auf dem Titel oder in der Mitte eines Bereichs los (ein
Reiter) oder nahe an einem seiner Ränder (eine Teilung), bis zu zwei mal zwei Bereiche. Zurück
holst du einen Bereich mit **Verschieben nach** (**Links**, **Rechts**, ...) oder indem du das
Fenster schließt. Mit der Tastatur geht das über
**Ansicht** → **Verschieben nach** → **Fenster mit *Bereichen***.

Ein Bereich in einem eigenen Fenster bleibt Teil von Taktloft: Er funktioniert wie vorher, folgt
dem hellen oder dunklen Design und der Größe der Oberfläche, und die Funktionstasten gehen auch
dort. Schließt du das Fenster, kehrt der Bereich dorthin zurück, wo er herkam. Lässt sich ein
Fenster nicht öffnen (zum Beispiel wegen eines Pop-up-Blockers), schwebt der Bereich stattdessen
im Hauptfenster, und eine Meldung sagt es dir.

Startest du Taktloft neu, kommen Bereiche, die in eigenen Fenstern waren, dorthin zurück, wo sie
vorher angedockt waren, als hättest du ihre Fenster geschlossen; öffne sie wieder in eigenen
Fenstern, wenn du sie dort haben willst. Schließt du das Hauptfenster, schließen sich auch die
Bereichsfenster.

Eigene Fenster funktionieren im Browser und in der Desktop-App unter Windows und Linux, auch das
Hinein- und Herausziehen von Bereichen. Kann das System das Fenster nicht erstellen, schwebt der
Bereich stattdessen im Hauptfenster, wie oben beschrieben.

## Die Fokus-Ansicht

Zum Üben und für schnelle Änderungen wechselst du zu **Fokus**: mit dem Schalter
**Studio | Fokus** in der Titelleiste, **Ansicht** → **Fokus-Ansicht** oder <kbd>F7</kbd>. Die
Die Partitur füllt das Fenster, und die Transportleiste behält, was du zum Üben brauchst: Abspielen,
die Anzeige, **Schleife**, **Metronom**, **Einzähler**, das Tempo, Rückgängig, die Ansicht und
den Zoom. Zwei kleine Leisten schweben über der Partitur:

- **Spuren**, oben rechts: Klicke eine Spur an, um nur sie zu sehen, oder **Alle Spuren**.
- Unten die üblichen Notenwerte (Halbe bis Sechzehntel), Punktierung, Triole, Pause und
  Haltebogen, dazu Palm Mute, Let Ring, Hammer-on/Pull-off, Slide, Bend und Vibrato. Sie
  funktionieren wie der [Reiter Note](/de/getting-started/inspector/#der-reiter-note), heben
  hervor, was die Note hat, und die Tasten wirken weiter in den Noten. **Mehr…** öffnet den
  ganzen Reiter Note über den Noten; <kbd>Esc</kbd> schließt ihn.

Die Bereiche behalten ihre Plätze. Drücke <kbd>F7</kbd> oder wähle **Studio**, um sie
zurückzuholen. Zeigst du einen Bereich (mit seiner Taste, etwa <kbd>F8</kbd> für das
Mischpult, oder über das Menü Ansicht), kehrt Taktloft von selbst zu Studio zurück. Taktloft
merkt sich die Ansicht für das nächste Mal.

## Dein eigener Standard und eine Anordnung für jeden Song

Eine Anordnung besteht aus den Bereichen, der [Größe der Oberfläche](/de/getting-started/settings/#größe-der-oberfläche)
und dem Zoom der Noten. Taktloft hält sie an drei Stellen:

- **Taktlofts eigener Standard** ist, womit ein neues Profil startet: der Bereich Bearbeiten
  links, Spurübersicht und Mischpult unten, Oberfläche und Noten bei 100 %.
- **Dein Standard.** Ordne die Bereiche an, stelle Größe und Zoom ein und wähle dann
  **Ansicht** → **Anordnung als meinen Standard speichern**. Jeder Song, der noch keine eigene
  Anordnung hat (ein neuer Song, eine Datei, die du zum ersten Mal öffnest), startet so.
  **Ansicht** → **Meinen Standard vergessen** (sichtbar, solange du einen hast) nimmt ihn zurück
  und kehrt zu Taktlofts eigenem Standard zurück.
- **Die eigene Anordnung jedes Songs.** Taktloft merkt sich die Anordnung, in der du einen Song
  verlassen hast (zu einem anderen gewechselt, seinen Tab oder Taktloft geschlossen), und holt
  sie zurück, wenn du zum Song zurückwechselst oder dieselbe Datei wieder öffnest. Sie wird für
  dich auf diesem Computer gespeichert, nach dem Namen der Datei, und gehört nicht zum Song: Wer
  eine Datei weitergibt, gibt keine Anordnung weiter. Über einen Neustart hinweg merkt sich
  Taktloft nur Songs mit einer Datei; ein neuer Song behält seine Anordnung, solange sein Tab
  offen ist. Beim Wechseln zwischen offenen Songs werden die Bereiche nur neu aufgebaut, wenn
  sie anders angeordnet sind; die Fokus-Ansicht und eigene Fenster bleiben unberührt (die
  Bereiche des Songs kommen zurück, wenn die Fokus-Ansicht endet). Die Größen der Bereiche eines
  Songs kommen beim Öffnen zurück.

## Zurücksetzen

**Ansicht** → **Anordnung zurücksetzen** bringt Bereiche, Größe der Oberfläche und Zoom auf
deinen Standard zurück, oder auf Taktlofts eigenen, wenn du keinen gespeichert hast. Taktloft tut
das auch von selbst, einmal, wenn eine neue Version die Standardanordnung so ändert, dass deine
gespeicherte nicht mehr passt.
