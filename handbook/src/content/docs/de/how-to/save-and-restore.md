---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Speichern und wiederherstellen
description: Einen Song speichern und deine Arbeit nach einem Absturz oder Neustart zurückholen.
source: 62a936d4c947
---

Speichere einen Song, um ihn in einer Datei zu behalten. Wenn sich Taktloft schließt, bevor du gespeichert hast, bekommst du deine Änderungen
trotzdem zurück.

## Einen Song speichern

1. Klicke auf **Speichern** (<kbd>Strg</kbd>+<kbd>S</kbd>).
2. Wähle beim ersten Mal einen Ordner und einen Namen. Die Datei endet auf `.tlft`.

In der Datei stehen die Noten, der Mix, die Sounds und die Einstellungen deiner
[Plugins](/de/how-to/effect-plugins/). Plugins sind Effekte und Instrumente, die du installierst. Eine Kopie unter einem anderen Namen
machst du mit **Speichern unter …** (<kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>S</kbd>).

Ein Punkt hinter dem Namen des Songs bedeutet, dass er ungespeicherte Änderungen hat.

Wenn du eine Guitar-Pro-Datei geöffnet hast, speichert Taktloft eine neue Datei. Die Guitar-Pro-Datei bleibt, wie sie
ist.

## Einen Song schließen

Wenn ein Song ungespeicherte Änderungen hat, fragt Taktloft beim Schließen, was passieren soll:

- **Speichern** behält die Änderungen.
- **Änderungen verwerfen** schließt den Song ohne sie.
- **Abbrechen** geht zurück zum Song.

## Deine Arbeit zurückholen

Taktloft sichert deine Änderungen, während du arbeitest, auch bevor du speicherst. Nach einem Absturz oder Stromausfall
machst du dort weiter, wo du warst.

1. Starte Taktloft.
2. Klicke auf der [Startseite](/de/how-to/open-a-song/#die-startseite) auf **Letzte Sitzung wiederherstellen**. Alle
   offenen Songs kommen zurück, auch mit ungespeicherten Änderungen.
3. Speichere die Songs, um die Änderungen zu behalten. Bis dahin sind deine Dateien auf dem alten Stand.

Das geht auch, wenn du Taktloft normal geschlossen hast und dabei Songs offen waren.

Sobald du einen anderen Song öffnest, bietet der Knopf nur noch Songs mit ungespeicherten Änderungen an. Die anderen
öffnest du über ihre Dateien.

Nach einem [Update](/de/getting-started/install/#taktloft-aktualisieren) öffnen sich deine Songs von selbst wieder, auch
mit ungespeicherten Änderungen.

## Wenn sich ein Song nicht öffnet

Vielleicht kommt der Song aus einer neueren Version von Taktloft. Dann sagt dir das eine Meldung.
[Aktualisiere Taktloft](/de/getting-started/install/#taktloft-aktualisieren), um ihn zu öffnen.

## Wo Taktloft seine Daten speichert

Für deine Arbeit brauchst du diese Ordner nicht. Sie helfen dir bei einem Backup oder wenn du ein Problem suchst.

| System | Ungespeicherte Änderungen | Liste der letzten Songs |
|---|---|---|
| Windows | `%APPDATA%\de.strassan.taktloft\session` | `%APPDATA%\de.strassan.taktloft\recent.json` |
| Linux | `~/.local/share/de.strassan.taktloft/session` | `~/.config/de.strassan.taktloft/recent.json` |

Siehe auch [Dateiformate](/de/reference/file-formats/).
