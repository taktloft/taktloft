---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Speichern und Wiederherstellen
description: Songs speichern, was Taktloft während der Arbeit festhält und was nach einem Absturz zurückkommt.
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
eigenen Ordner. Hält Taktloft oder der Computer unerwartet an, bringt der nächste Start jeden
Song zurück, der offen war, jeden in seinem Tab und mit seinen ungespeicherten Änderungen, dazu
die Ansicht, wie du sie verlassen hast: Seiten- oder horizontale Ansicht, Zoom, Scrollposition,
Cursor und gezeigte Spuren. Eine Meldung nennt die Songs, deren Änderungen zurückgekommen sind.
Speichere, um die Änderungen zu behalten; die Dateien auf der Platte bleiben bis dahin, wie sie
waren.

Schließt du Taktloft selbst, öffnet der nächste Start dieselben Songs wieder aus ihren Dateien,
in denselben Tabs; ein neuer Song, den du nie verändert hast, kommt leer zurück.
Journal und Sitzung liegen im Ordner für die Daten der App: unter Windows
`%APPDATA%\de.strassan.taktloft\session`, unter Linux `~/.local/share/de.strassan.taktloft/session`,
unter macOS `~/Library/Application Support/de.strassan.taktloft/session`. Fehlt die Datei eines
Songs und gibt es keine Änderungen zurückzuholen, nennt eine Meldung den Song. Ein Song, der auf
der Kommandozeile angegeben ist, öffnet sich in einem weiteren Tab.

## Dateien aus neueren Versionen

Ein Song, den eine neuere Version von Taktloft gespeichert hat, kann Dinge enthalten, die diese
Version nicht kennt. Taktloft sagt das dann und öffnet ihn nicht, statt etwas zu verlieren.
Aktualisiere Taktloft, um ihn zu öffnen.

Siehe auch: [Dateiformate](/de/reference/file-formats/), [Tastenkürzel](/de/reference/keyboard-shortcuts/).
