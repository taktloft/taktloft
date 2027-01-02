---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Wiederholungen, Klammern und Sprünge schreiben
description: Takte wiederholen, erste und zweite Klammer schreiben und zur Coda oder zurück zum Anfang springen.
source: e27b63b1e40f
---

## Einige Takte wiederholen

1. Setz den Cursor in den ersten Takt des Teils.
2. Klicke im Bereich **Bearbeiten** im Reiter **Takt** (<kbd>Umschalt</kbd>+<kbd>F2</kbd>) unter **Wiederholungen** auf den ersten
   Knopf, **Wiederholungsanfang**.
3. Setz den Cursor in den letzten Takt des Teils und klicke auf den zweiten Knopf, **Wiederholungsende**.
4. Optional: Wenn der Teil öfter als zweimal erklingen soll, ändere **Gespielt (Mal)**. In der Partitur steht dann die Zahl, zum Beispiel ×3.

## Erste und zweite Klammer schreiben

Eine **Klammer** ist ein Takt, der nur in bestimmten Durchgängen erklingt. So schreibst du einen Teil, der beim zweiten Mal anders
endet:

1. Setz den Cursor in den Takt für das erste Ende. Das ist der Takt mit dem Wiederholungsende. Klicke unter **Wiederholungen** auf
   **1.**
2. Setz den Cursor in den Takt danach und klicke auf **2.**

Eine Klammer kann mehrere Takte lang sein. Für mehrere Durchgänge mit derselben Klammer klickst du mehrere Zahlen an. Die Durchgänge 4
bis 8 stehen unter **▾**.

## An eine andere Stelle springen

Die Zeichen stehen im Reiter **Takt** unter **Zeichen und Sprünge**. **Segno**, **Coda** und **Fine** markieren eine Stelle, die anderen
springen dorthin. Mehr Zeichen findest du unter **▾**.

| Zeichen | Was es macht |
|---|---|
| **D.C.** | Springt zurück zum Anfang |
| **D.S.** | Springt zurück zum **Segno** |
| … **al Fine** | Nach dem Sprung endet der Song bei **Fine** |
| … **al Coda** | Nach dem Sprung geht es bei **Zur Coda** weiter zur **Coda** |

Für ein zweites Paar gibt es **Segno Segno** und **Doppel-Coda**. **D.S.S.** springt zurück zum **Segno Segno**. Ein Sprung mit … **al Double Coda** geht bei
**Zur Doppel-Coda** weiter.

Jeder Takt kann einen Sprung haben.

### Beispiel

Setz ein Segno in Takt 2 und **Zur Coda** in Takt 4. Setz **D.S. al Coda** in Takt 6 und die Coda in Takt 8. Taktloft spielt die Takte 1 bis 6,
dann 2 bis 4 und dann von Takt 8 bis zum Ende.

## So wird es gespielt

Beim [Abspielen](/de/getting-started/play/) folgt Taktloft den Zeichen:

- Jeden Sprung führt es einmal aus.
- Nach einem Sprung spielt jede Wiederholung nur einmal, mit der letzten Klammer.
- **Zur Coda** gilt nur nach einem Sprung mit **al Coda**.

## Faulenzer

Ein **Faulenzer** (𝄎) steht statt der Noten in einem Takt und bedeutet: Spiel den Takt davor noch einmal. So schreibst du ihn:

1. Setz den Cursor in den Takt oder wähle mehrere Takte aus.
2. Klicke im Reiter **Takt** unter **Wiederholungen** auf den Faulenzer. Der Knopf daneben wiederholt die zwei Takte davor (𝄏). Sein
   Zeichen steht zwischen zwei Takten.

Das Zeichen ersetzt die Noten des Takts in diesem System. Direkt danach bekommst du sie mit <kbd>Strg</kbd>+<kbd>Z</kbd> zurück.

Um ein Zeichen später zu löschen, klicke noch einmal auf den Knopf. Der Takt ist dann leer. Das Zeichen geht auch weg, wenn du eine Note in den Takt tippst.

Wenn du den wiederholten Takt änderst, spielen die Faulenzer danach die neuen Noten. Wenn du einen Takt mit Faulenzer kopierst, kopierst du die Noten, die er spielt.

Ein Takt mit [eigener Taktart](/de/how-to/polymeter/) kann keinen Faulenzer haben.

### Faulenzer in anderen Programmen

Taktloft liest die Zeichen aus Dateien von Guitar Pro 7 und 8, MuseScore und MusicXML. Es schreibt sie in Guitar-Pro- und
MusicXML-Dateien. In einer MIDI-Datei stehen die Noten ausgeschrieben.
