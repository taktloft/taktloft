---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Einen Song abspielen
description: Einen Song anhören, mit Metronom, Einzähler und langsameren Tempi.
sidebar:
  order: 3
---

## Starten und anhalten

Drücke die <kbd>Leertaste</kbd> oder den Knopf **Abspielen**. Taktloft spielt ab dem Takt,
in dem der Cursor steht; ohne Cursor ab dem ersten Takt auf dem Bildschirm. Eine orange
Linie folgt der Musik, und die Ansicht scrollt mit. Noch einmal die <kbd>Leertaste</kbd>
oder **Pause** hält an.

Taktloft spielt den Song so, wie er notiert ist: Wiederholungen, erste und zweite Klammer,
*D.C.*, *D.S.*, *al Coda* und *al Fine* werden befolgt, und Tempowechsel, auch allmähliche,
sind zu hören. Die Statusleiste unten zeigt, welcher Takt gerade spielt.

## Üben

Neben dem Knopf **Abspielen**:

- **Tempo:** 25 % bis 150 % des notierten Tempos. Die Tonhöhe bleibt gleich.
- **Metronom:** ein Klick auf jeden Schlag, lauter auf dem ersten Schlag jedes Takts.
- **Einzähler:** ein Takt Klicks, bevor die Musik beginnt.

Die Einstellungen gelten ab dem nächsten Druck auf **Abspielen**.

## Eine Stelle wiederholen

So übst du ein paar Takte immer wieder:

1. Klicke in den ersten Takt, halte <kbd>Umschalt</kbd> und klicke in den letzten. Oder halte
   <kbd>Umschalt</kbd> und gehe mit den Pfeiltasten weiter. Die gewählten Takte werden blau.
2. Drücke **Schleife** oder <kbd>L</kbd>. Die Takte werden orange.
3. Drücke die <kbd>Leertaste</kbd>. Taktloft spielt die Takte und beginnt wieder beim ersten,
   bis du anhältst.

Ohne Auswahl wiederholt **Schleife** den Takt des Cursors. Ein zweiter Druck auf **Schleife**
spielt wieder normal weiter; <kbd>Esc</kbd> hebt die Auswahl auf. Schaltest du die Schleife
während des Abspielens ein oder aus, beginnt es neu beim ersten Takt der Schleife.

## Spuren mischen

Öffne die Spurenliste mit dem Knopf **Spuren**. Unter dem Namen jeder Spur steht ihr
Mischpult-Streifen:

- **M** (Mute) schaltet die Spur stumm. **S** (Solo) spielt nur die Solo-Spuren; mehrere Spuren
  können gleichzeitig Solo sein. Eine Spur, die stumm und Solo ist, ist zu hören. Das Metronom
  wird von Solo nicht beeinflusst.
- Der lange Regler ist die **Lautstärke** der Spur in Dezibel, von −∞ bis +6 dB. Der kurze
  Regler ist das **Panorama**, von ganz links bis ganz rechts.
- Unten in der Liste stellt die **Gesamtlautstärke** den Pegel von allem zusammen ein.

**Doppelklicke** einen Regler, um ihn zurückzusetzen (Lautstärke auf 0 dB, Panorama auf die
Mitte). Mit der Tastatur erreichst du Knöpfe und Regler mit <kbd>Tab</kbd> und bewegst einen
Regler mit den Pfeiltasten; bei fokussierter Spurenliste schalten <kbd>M</kbd> und <kbd>S</kbd>
die aktive Spur stumm und auf Solo. Änderungen sind sofort zu hören, auch während der Song
läuft, und bleiben bei einem weiteren **Abspielen** erhalten. Stummschalten oder Solo ändert
nicht, welche Spuren die Partitur zeigt.

Beim Öffnen eines Songs startet jede Spur mit der Lautstärke und dem Panorama aus der
Guitar-Pro-Datei; das Mischpult beginnt mit jedem geöffneten Song neu. Die Einstellungen werden
noch nicht mit dem Song gespeichert.

## Klang

Gitarren- und Bassspuren spielen mit Taktlofts eigenem Gitarrenklang: Jede Saite wird
nachgebildet, und der Tonabnehmer folgt dem in der Guitar-Pro-Datei gespeicherten. E-Gitarren und
E-Bässe spielen dann durch einen eingebauten Verstärker mit Lautsprecherbox, ausgewählt nach
dem in der Datei gespeicherten Klang (Verstärker und Effektpedale, sonst das Instrument):
clean, Crunch, High Gain oder Bass. Eine verzerrte Stimme klingt also verzerrt, eine saubere
bleibt sauber. Akustik- und Nylongitarren spielen ohne Verstärker. Alle anderen Instrumente spielen mit General-MIDI-Klängen
aus der freien SoundFont *MuseScore General*, die mit den Installern kommt. Plugins kommen
später. Hast du Taktloft aus dem Quellcode gebaut, bring die SoundFont zuerst an ihren Platz;
siehe [Taktloft installieren](/de/getting-started/install/#klänge).

:::note
Eine Note, die vor dem Takt begonnen hat, ab dem du spielst, bleibt bis zur nächsten Note
stumm: Taktloft holt gehaltene Noten noch nicht nach. Änderungen während des Abspielens sind
ab dem nächsten **Abspielen** zu hören.
:::
