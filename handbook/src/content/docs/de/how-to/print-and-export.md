---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Drucken und exportieren
description: Einen Song drucken oder als PDF, MusicXML, Guitar Pro oder MIDI speichern.
source: db5f0180d9ea
---

Um einen Song zu drucken oder für ein anderes Programm zu speichern, drücke <kbd>Strg</kbd>+<kbd>P</kbd>. Oder klicke auf den Knopf mit dem Pfeil nach oben. Wähle dann links ein Format:

| Format | Wofür |
|---|---|
| **Drucken** | Die Partitur drucken |
| **PDF** | Die Partitur verschicken oder auf dem Tablet lesen |
| **MusicXML** | Die Noten in einem anderen Notenprogramm öffnen, zum Beispiel MuseScore oder Dorico |
| **Guitar Pro** (experimentell) | Den Song in Guitar Pro 7 oder 8 öffnen |
| **MIDI** | Die Noten in einem Musikprogramm (DAW) nutzen |
| **Audio** | Eine Aufnahme des Songs, siehe [Audio exportieren](/de/how-to/export-audio/) |

## Drucken

Um sofort den ganzen Song zu drucken, drücke <kbd>Strg</kbd>+<kbd>P</kbd> und dann <kbd>Eingabe</kbd>. So wählst du aus, was du druckst:

1. Drücke <kbd>Strg</kbd>+<kbd>P</kbd>.
2. Hake unter **Spuren** die Spuren an, die du willst.
3. Wähle unter **Gedruckt wird** [die Partitur, die Einzelstimmen oder beides](#partitur-und-einzelstimmen).
4. Optional: Tippe unter **Seiten**, welche du willst, zum Beispiel `1-3, 5`.
5. Klicke auf **Drucken…**. Das Druckfenster deines Computers öffnet sich.
6. Wähle den Drucker und drucke.

Rechts siehst du die Seiten, bevor du druckst. Wenn das Druckfenster nach der Größe fragt, wähle 100&nbsp;% und keine Ränder. Die Seiten haben schon Ränder.

Papier, Ränder und den Inhalt der Seiten änderst du unter [**Seite und Stil…**](/de/how-to/stylesheet/). Seiten sind immer schwarz auf weiß.

## Als PDF speichern

1. Drücke <kbd>Strg</kbd>+<kbd>P</kbd> und wähle **PDF**.
2. Hake unter **Spuren** die Spuren an, die du willst.
3. Wähle unter **Dateien** [die Partitur, die Einzelstimmen oder beides](#partitur-und-einzelstimmen).
4. Klicke auf **PDF speichern…** und wähle einen Namen. Bei mehreren Dateien wählst du einen Ordner.

Wenn es eine Datei schon gibt, fragt Taktloft, bevor es sie ersetzt.

## Partitur und Einzelstimmen

Die **Partitur** zeigt alle Spuren untereinander. Eine **Einzelstimme** zeigt nur eine Spur, für einen Musiker. Der Name der Spur steht auf der ersten Seite.

| Beim Drucken | Bei Dateien | Was du bekommst |
|---|---|---|
| **Die Partitur mit allen** | **Eine Datei mit allen** | Die Partitur |
| **Jede Spur für sich** | **Eine Datei pro Spur** | Eine Einzelstimme für jeden |
| **Beides** | **Beides: die Partitur und jede Stimme** | Die Partitur und alle Einzelstimmen |

Die Spuren, die du hier anhakst, müssen nicht die sein, die du in der Partitur siehst.

## Als MusicXML speichern

1. Drücke <kbd>Strg</kbd>+<kbd>P</kbd> und wähle **MusicXML**.
2. Wähle die Spuren und die Dateien.
3. Wähle unter **Systeme von Gitarre und Bass**, was in die Datei kommt: **Noten**, **Tabulatur** oder **Wie im Song**.
4. Klicke auf **MusicXML speichern…**.

**Komprimiert (.mxl)** macht eine kleinere Datei. Die meisten Programme können sie öffnen.

In der Datei stehen die Noten mit ihren Bünden, dazu Spieltechniken, Akkorde, Songtext, Wiederholungen und das Tempo. Effekte, Plugins, Mute, Solo und der Stil der Seiten fehlen. Wenn
etwas aus deinem Song nicht in die Datei passt, sagt dir das Fenster das vorher:

| In deinem Song | In der Datei |
|---|---|
| [Eine eigene Taktart für eine Spur](/de/how-to/polymeter/) | Die Noten sind an den Taktstrichen des Songs geteilt |
| Pinch Harmonics, getappte und andere künstliche Flageoletts | Künstliche Flageoletts |
| Triller über mehr als einen Ganzton | Triller mit einem Ganzton |
| Allmähliche Tempowechsel | Das Tempo am Anfang und am Ende |
| Noten nach dem Ende eines vollen Takts | Fehlen |
| Grooves, **Let Ring beenden**, die Dauer des Strummings, Kurven für Lautstärke und Pan | Fehlen |
| Oktavzeichen einer Spur, die nur Tabs zeigt | Fehlen |

## Als Guitar-Pro-Datei speichern

1. Drücke <kbd>Strg</kbd>+<kbd>P</kbd> und wähle **Guitar Pro**.
2. Wähle die Spuren und die Dateien.
3. Klicke auf **Guitar Pro speichern…**.

Das macht eine `.gp`-Datei für Guitar Pro 7 und 8. Es ist **experimentell**. Prüfe die Datei in Guitar Pro und behalte deinen Song auch als Taktloft-Datei.

In der Datei stehen die Noten, Spieltechniken, Akkorde, Songtext, Wiederholungen, das Tempo, die Sounds und der Mixer. Wenn der Song aus einer Datei von Guitar Pro 7 oder 8 kommt, bleibt die Musik gleich. Wenn etwas aus deinem Song nicht hineinpasst, sagt dir
das Fenster das vorher:

| In deinem Song | In der Datei |
|---|---|
| [Eine eigene Taktart für eine Spur](/de/how-to/polymeter/) | Die Noten sind an den Taktstrichen des Songs geteilt |
| Noten eines Schlags mit verschiedener Dynamik | Alle so laut wie die lauteste |
| Bendings und Whammy Bar mit zwei Höhen in der Mitte | Eine Höhe in der Mitte |
| Gebogene Kurven für Lautstärke und Pan | Gerade Linien |
| Mehr Lautstärke, als Guitar Pro kennt | Das Maximum von Guitar Pro |
| Manche Akkorddiagramme | Ein anderer erster Bund oder andere Finger |
| Plugins, gewählte Sounds und die Gesamtlautstärke | Fehlen |
| Grooves, **Let Ring beenden**, Klavierpedal und Fingersätze fürs Klavier | Fehlen |
| Noten nach dem Ende eines vollen Takts oder ohne Saite oder Trommel | Fehlen |

Der Stil der Seiten, **Humanize** und deine Reihenfolge der Zeilen im Drum-Grid sind nie in der Datei. Eine Spur ohne Saiten, zum Beispiel ein Klavier, bekommt ein Tuning, weil
Guitar Pro eins braucht.

## Als MIDI speichern

1. Drücke <kbd>Strg</kbd>+<kbd>P</kbd> und wähle **MIDI**.
2. Wähle die Spuren und die Dateien.
3. Klicke auf **MIDI speichern…**.

Eine MIDI-Datei enthält, was du hörst, und nicht, was geschrieben steht:

- **Wiederholungen** sind ausgespielt. Die Datei ist also so lang wie der Song.
- **Bendings, Slides und Vibrato** ändern die Tonhöhe der Noten.
- **Strumming, Vorschlagsnoten und Triller** sind einzelne Noten. Noten mit Palm Mute sind kurz, Ghost Notes und Dead Notes leise.
- **Drums** liegen auf Kanal 10.
- **Stumme Spuren** sind auch in der Datei.

Tempo, Taktarten, Tonarten, Abschnittsnamen und Songtext sind in der Datei. Bünde, Akkordnamen, Effekte und Plugins nicht.

## Die Datei öffnen

Klicke nach dem Speichern auf **Datei öffnen** oder **Ordner öffnen**. Wenn du Taktloft im Browser nutzt, liegen die Dateien in deinen Downloads.

## Gut zu wissen

- Taktloft merkt sich für jeden Song das Format, die Spuren und die Optionen.
- Wenn auf den Seiten ein `?` steht, fehlt den Schriften dieser [Buchstabe oder dieses Zeichen](/de/how-to/text-and-free-time/#buchstaben-und-zeichen).
- Seiten als Bilder zu speichern, geht noch nicht ([#153](https://github.com/taktloft/taktloft/issues/153)).
