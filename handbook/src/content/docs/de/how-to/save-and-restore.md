---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Speichern und Wiederherstellen
description: Songs speichern, was Taktloft während der Arbeit festhält und was nach einem Absturz zurückkommt.
source: 86ba9673574e
---

## Einen Song speichern

Drücke <kbd>Strg</kbd>+<kbd>S</kbd> oder klicke auf **Speichern** (den Knopf mit der Diskette in
der Transportleiste). Ein Song mit Taktloft-Datei wird
in diese Datei gespeichert. Ein Song ohne eine (eine geöffnete Guitar-Pro-Datei, ein neuer Song
oder der Demo-Song) fragt zuerst nach einem Namen; die Datei bekommt die Endung `.tlft`.
<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>S</kbd> oder **Speichern unter …** (der Knopf mit zwei Disketten) speichert unter einem
neuen Namen.

Eine Taktloft-Datei enthält alles: die Noten mit ihrem Verlauf, das Mischpult, die Plugins mit
ihren Einstellungen und den Klang jeder Spur. Beim Speichern kannst du weitertippen.

**Eine Guitar-Pro-Datei wird nie verändert.** Speicherst du einen Song, den du aus einer solchen
geöffnet hast, entsteht eine `.tlft`-Datei; das Original bleibt, wie es ist. Plugins und
Mischpult, die du für einen Guitar-Pro-Song vor dieser Version eingerichtet hast, werden beim
erneuten Öffnen einmal übernommen.

Ein Song mit ungespeicherten Änderungen hat einen Punkt hinter dem Namen in der Titelleiste,
auf seinem Tab und im Fenstertitel.

## Schließen mit ungespeicherten Änderungen

Schließt du den Tab eines Songs oder das Fenster, während ein Song ungespeicherte Änderungen hat,
fragt Taktloft: **Speichern**, **Änderungen verwerfen** oder **Abbrechen** (weiterarbeiten).
Beim Schließen des Fensters fragt es nacheinander bei jedem solchen Song. Einen anderen Song zu
öffnen fragt nie: Er bekommt einen eigenen Tab ([An mehreren Songs
arbeiten](/de/how-to/several-songs/)).

## Nach einem Absturz oder Neustart

Während du arbeitest, schreibt Taktloft deine Änderungen kurz nach dem Tippen in ein Journal im
eigenen Ordner. Der nächste Start, ob du Taktloft geschlossen hast oder ob es oder der Computer
unerwartet angehalten hat, zeigt die [Startseite](/de/getting-started/first-song/#die-startseite).
Ihr Knopf **Letzte Sitzung wiederherstellen** nennt die Songs, die offen waren (und welche davon
ungespeicherte Änderungen haben), und bringt jeden zurück, jeden in seinem Tab und mit seinen
ungespeicherten Änderungen, dazu die Ansicht, wie du sie verlassen hast: Seiten- oder horizontale
Ansicht, Zoom, Scrollposition, Cursor und gezeigte Spuren (die Bereiche kommen in der Anordnung
jedes Songs zurück, [mehr](/de/getting-started/panels/#dein-eigener-standard-und-eine-anordnung-für-jeden-song)).
Eine Meldung nennt die Songs, deren
Änderungen zurückgekommen sind. Speichere, um die Änderungen zu behalten; die Dateien auf der
Platte bleiben bis dahin, wie sie waren.

Songs ohne ungespeicherte Änderungen kommen aus ihren Dateien zurück; ein neuer Song, den du nie
verändert hast, kommt leer zurück. Fängst du mit etwas anderem an (einem neuen Song, einer Datei,
dem Demo-Song), bleibt die letzte Sitzung im Angebot, bei diesem Start und den nächsten, bis du
sie wiederherstellst: Ungespeicherte Änderungen gehen nie verloren, nur weil du sie nicht
zurückgeholt hast.
Journal und Sitzung liegen im Ordner für die Daten der App: unter Windows
`%APPDATA%\de.strassan.taktloft\session`, unter Linux `~/.local/share/de.strassan.taktloft/session`,
unter macOS `~/Library/Application Support/de.strassan.taktloft/session`. Fehlt die Datei eines
Songs und gibt es keine Änderungen zurückzuholen, nennt eine Meldung den Song, wenn du
wiederherstellst. Ein Song, der auf der Kommandozeile angegeben ist (oder aus dem Dateimanager
geöffnet wird), öffnet sich sofort, ohne Startseite; die letzte Sitzung wartet für später auf der
Startseite.

Die Liste der zuletzt geöffneten Songs auf der Startseite liegt im Einstellungsordner der App
(`recent.json`): unter Windows `%APPDATA%\de.strassan.taktloft`, unter Linux
`~/.config/de.strassan.taktloft`, unter macOS `~/Library/Application Support/de.strassan.taktloft`.
Sie enthält die letzten zwölf Songs, die du geöffnet oder gespeichert hast.

## Dateien aus neueren Versionen

Ein Song, den eine neuere Version von Taktloft gespeichert hat, kann Dinge enthalten, die diese
Version nicht kennt. Taktloft sagt das dann und öffnet ihn nicht, statt etwas zu verlieren.
Aktualisiere Taktloft, um ihn zu öffnen.

Siehe auch: [Dateiformate](/de/reference/file-formats/), [Tastenkürzel](/de/reference/keyboard-shortcuts/).
