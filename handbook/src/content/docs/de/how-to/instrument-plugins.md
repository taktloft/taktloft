---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Ein Instrument-Plugin spielen
description: Einen Synthesizer, ein Klavier oder ein Drum-Plugin einer anderen Firma als Sound einer Spur nutzen.
source: e78257f86607
---

Ein **Plugin** ist ein Programm, das in Taktloft läuft, zum Beispiel ein Synthesizer. Taktloft nutzt VST3- und CLAP-Plugins, die auf deinem
Computer installiert sind. Wenn du noch keins hast, [installiere zuerst ein kostenloses](/de/how-to/install-free-instruments/).

1. Klicke auf den Namen der Spur.
2. Geh im Bereich **Bearbeiten** im Reiter **Spur** (<kbd>Umschalt</kbd>+<kbd>F3</kbd>) zu **Sound**.
3. Klicke auf **Instrument-Plugin …**, tippe einen Teil des Namens und klicke auf das Plugin.
4. Klicke auf **Fenster zeigen**, um im Plugin einen Sound zu wählen.

Wenn ein installiertes Plugin in der Liste fehlt, klicke auf **Erneut suchen**.

Wenn du ein Plugin wählst, während der Song spielt, fängt die Musik beim selben Takt neu an.

Das Plugin und seine Einstellungen sind mit dem Song gespeichert. Auf einem Computer ohne das Plugin spielt die Spur ihren normalen Sound. Die
Einstellungen bleiben im Song.

## Drum-Plugins

Plugins wie EZdrummer, Superior Drummer oder Addictive Drums funktionieren auf einer Drumspur. Wenn du die falschen Trommeln hörst:

1. Öffne im Fenster des Plugins die Liste der MIDI-Maps. Eine Map sagt, welche Note welche Trommel spielt.
2. Wähle die Map, die **General MIDI** oder **GM** heißt.
3. Wenn noch Trommeln falsch sind, ändere ihre Noten auf die aus der
   [Liste des Drumsets](/de/reference/drum-kit/).

Eine halb offene Hi-Hat spielt das Plugin als normale Hi-Hat, einen Rimshot als normale Snare. Ein abgestopptes Becken klingt weiter.

## Bendings, Slides und Crescendos

Taktloft schickt sie an das Plugin, aber nicht jedes Plugin spielt sie:

- **Bendings sind zu klein:** Stell im Plugin den Pitch-Bend-Bereich auf 12 Halbtöne.
- **Crescendos auf langen Noten und Fades machen nichts:** Verbinde im Plugin *Expression* (MIDI CC 11) mit der Lautstärke.

Eigene Sounds für Spieltechniken wie Palm Mutes [gehen noch nicht](https://github.com/taktloft/taktloft/issues/237).

## Wenn ein Plugin abstürzt

Unter Windows verstummt nur dieses Instrument. Wähle das Plugin noch einmal, um es neu zu laden. Auf anderen Systemen kann ein Absturz
Taktloft schließen. [Speichere](/de/how-to/save-and-restore/) also, bevor du ein neues Plugin ausprobierst.
