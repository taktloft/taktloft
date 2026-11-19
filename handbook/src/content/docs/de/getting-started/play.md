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
- Der Regler neben **Metronom** stellt die Lautstärke der Klicks ein, von stumm bis +6 dB;
  ein Doppelklick setzt ihn auf 0 dB zurück. Der Pegel gehört dir, nicht dem Song: Taktloft
  merkt ihn sich für alle Songs.

Die Einstellungen gelten ab dem nächsten Druck auf **Abspielen**; die Lautstärke des Metronoms
ist sofort zu hören.

Beginnst du mitten in einer gehaltenen Note (eine lange Note, ein Haltebogen, eine Note, die
ausklingt), hörst du sie ab dem Startpunkt, etwas leiser, je länger sie schon klingt. Dasselbe
gilt für den Anfang einer Schleife und für das Ende des Einzählers.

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

Öffne die Spurenliste mit dem Bereich **Spuren** (Menü **Ansicht** oder <kbd>F9</kbd>). Unter dem Namen jeder Spur steht ihr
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

Öffnest du einen Song zum ersten Mal, startet jede Spur mit der Lautstärke und dem Panorama
aus der Guitar-Pro-Datei. Taktloft merkt sich deine Mischpult-Einstellungen für jede Songdatei:
Öffnest du dieselbe Datei wieder, ist die Mischung so, wie du sie verlassen hast. Sie liegen im
Einstellungsordner von Taktloft auf deinem Rechner (nicht in der Songdatei, die Taktloft nicht
verändert); ein anderer Rechner oder eine Datei, die du inzwischen in Guitar Pro geändert hast,
beginnt wieder mit den Werten aus der Datei.

## Plugins (Effekte) hinzufügen

Jede Spur und der Master können VST3- und CLAP-Effekt-Plugins (einen Hall, einen EQ, einen
Kompressor, einen anderen Verstärker) hinter ihrem Klang laufen lassen. Drück **FX** im Streifen
einer Spur oder neben der Master-Lautstärke, um die Plugin-Liste zu öffnen:

- **Plugin hinzufügen …** öffnet eine Suche über die Plugins auf deinem Rechner. Tipp einen Teil
  des Namens und drück <kbd>Enter</kbd>, um den ersten Treffer hinzuzufügen, oder wähl einen mit
  den Pfeiltasten oder der Maus. Eine Spur hat Platz für acht.
- **Bypass** überspringt ein Plugin, ohne es zu entfernen. **↑** und **↓** ändern die
  Reihenfolge; die Plugins laufen von oben nach unten, vor Lautstärke und Panorama der Spur.
  **×** entfernt ein Plugin.
- **Fenster** zeigt das eigene Fenster des Plugins mit seinen Reglern, falls es eins hat.
  Plugin-Fenster öffnen sich getrennt vom Taktloft-Fenster. Schließ eins mit seinem eigenen
  Schließen-Knopf.
- <kbd>Esc</kbd> schließt die Suche, dann die Liste.

Du kannst Plugins hinzufügen, entfernen, umsortieren und umgehen, während der Song spielt; die
Änderung ist sofort zu hören. Ein Hall oder Echo klingt nach **Pause** noch kurz nach.

**Die Plugins werden mit dem Song gemerkt**, wie das Mischpult: Reihenfolge, Bypass und ihre
eigenen Einstellungen (was du in ihrem Fenster gedreht hast) kommen zurück, wenn du dieselbe
Songdatei wieder öffnest. Gespeichert wird, wenn du die Liste änderst, **Pause** drückst,
einen anderen Song öffnest oder Taktloft schließt. Ein Plugin, das nicht mehr installiert ist,
wird weggelassen, und eine Meldung nennt es; Taktloft behält seine Einstellungen, sodass es
wieder da ist, wenn du das Plugin neu installierst.

**Wo Taktloft sucht.** In den Standardordnern: unter Windows `C:\Program Files\Common
Files\VST3` und `…\CLAP` sowie `%LOCALAPPDATA%\Programs\Common\VST3` und `…\CLAP`; unter
Linux `~/.vst3`, `~/.clap`, `/usr/lib/vst3`, `/usr/lib/clap` und dasselbe unter
`/usr/local/lib`. Taktloft durchsucht sie, wenn du zum ersten Mal **Plugin hinzufügen …**
öffnest, und merkt sich die Liste; drück **Erneut suchen**, nachdem du ein Plugin installiert
hast. Für weitere Ordner nimm sie (getrennt wie bei `PATH`) in die Umgebungsvariable
`TAKTLOFT_PLUGIN_PATH`, bevor du Taktloft startest, oder setz `CLAP_PATH` für CLAP.

:::caution
- Plugins laufen innerhalb von Taktloft. Ein Plugin, das abstürzt, reißt Taktloft mit; speicher
  nichts Wichtiges darin. (Plugins in einem eigenen Prozess zu betreiben ist geplant.)
- Taktloft gleicht die Verzögerung eines Plugins noch nicht aus. Meldet ein Plugin eine Latenz
  (manche Limiter und linearphasige EQs), steht sie im Tooltip der Liste; die Spur klingt dann
  entsprechend später als die anderen.
- Angeboten werden nur Effekte; Synthesizer und Sampler lassen sich nicht einfügen.
:::

## Klang

Gitarren- und Bassspuren spielen mit Taktlofts eigenem Gitarrenklang: Jede Saite wird
nachgebildet, und der Tonabnehmer folgt dem in der Guitar-Pro-Datei gespeicherten. E-Gitarren und
E-Bässe spielen dann durch einen eingebauten Verstärker mit Lautsprecherbox, ausgewählt nach
dem in der Datei gespeicherten Klang (Verstärker und Effektpedale, sonst das Instrument):
clean, Crunch, High Gain oder Bass. Eine verzerrte Stimme klingt also verzerrt, eine saubere
bleibt sauber. Akustik- und Nylongitarren spielen ohne Verstärker. Alle anderen Instrumente spielen mit General-MIDI-Klängen
aus der freien SoundFont *MuseScore General*, die mit den Installern kommt. Effekt-Plugins lassen sich
hinzufügen ([Plugins hinzufügen](#plugins-effekte-hinzufügen)). Hast du Taktloft aus dem Quellcode gebaut, bring die SoundFont zuerst an ihren Platz;
siehe [Taktloft installieren](/de/getting-started/install/#klänge).

:::note
Änderungen, die du am Song vornimmst, während er spielt, sind ab der Stelle zu hören, an der
die Musik gerade ist, ohne dass sie anhält. Noten, die in diesem Moment klingen, beginnen von
dort neu.
:::
