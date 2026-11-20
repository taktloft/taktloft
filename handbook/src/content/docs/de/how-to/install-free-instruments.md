---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Kostenlose Instrumente installieren
description: Surge XT (und andere kostenlose Synthesizer) unter Windows und Linux installieren und Schlagzeug-Plugins mit Taktloft nutzen.
---

Taktloft spielt Schlagzeug mit dem eigenen Kit und alles andere mit General-MIDI-Klängen. Für
Synthesizer, Orgeln, Klaviere und andere Schlagzeuge installiere ein VST3- oder CLAP-Instrument
und wähle es als Klang der Spur. Taktloft bringt keine mit: Du lädst sie bei ihren Herstellern.

Gitarren und Bässe spielen auf Taktlofts eigener Gitarren-Engine, solange du nichts anderes
wählst; sie ist für sie gemacht. Behalte sie für Gitarren- und Bassstimmen und nimm Plugins für
Synthesizer-Stimmen.

## Surge XT

*Surge XT* ist ein kostenloser Open-Source-Synthesizer mit einer großen Sammlung von Klängen.

1. Lade ihn von der Surge-XT-Website ([surge-synthesizer.github.io](https://surge-synthesizer.github.io/))
   oder von der Release-Seite auf GitHub und wähle die Version für dein System.
2. **Windows:** Starte den Installer und lass VST3 und CLAP installieren. Der Installer legt das
   VST3 in den Standardordner `C:\Program Files\Common Files\VST3` und das CLAP in
   `C:\Program Files\Common Files\CLAP`.
3. **Linux:** Der Download „nur Plugins“ ist ein Archiv mit `Surge XT.vst3` und `Surge XT.clap`
   (und `Surge XT Effects` in beiden Formaten). Kopiere `Surge XT.vst3` nach `~/.vst3` und
   `Surge XT.clap` nach `~/.clap` (leg die Ordner an, falls sie fehlen). Bietet deine
   Distribution Surge XT als Paket an, installiert es sie unter `/usr/lib/vst3` und
   `/usr/lib/clap`.
4. Öffne in Taktloft den Abschnitt **Klang** einer Spur, wähle **Instrument-Plugin …** und drück
   **Erneut suchen**. Taktloft findet Plugins in diesen Standardordnern; für andere Ordner trag
   sie in die Umgebungsvariable `TAKTLOFT_PLUGIN_PATH` ein (siehe [Plugins
   hinzufügen](/de/getting-started/play/#plugins-effekte-hinzufügen)).
5. Tipp *surge* in die Suche und drück <kbd>Eingabe</kbd>. Die Spur spielt jetzt Surge XT.
   **Fenster zeigen** öffnet seinen Editor, in dem du einen Klang wählst. Nimm das CLAP oder das
   VST3: Sie klingen gleich.

Was du in seinem Fenster wählst, wird mit dem Song gespeichert.

## Andere kostenlose Instrumente

Auch diese sind kostenlos und Open Source, mit Downloads für Windows und Linux auf ihren
eigenen Seiten (schau auf der Seite des Projekts, welche Formate es anbietet; nicht alle bieten
beide):

- **Dexed**, ein FM-Synthesizer, der DX7-Klänge lädt.
- **OB-Xf**, ein subtraktiver Synthesizer im Stil des Oberheim OB-X (er setzt OB-Xd fort).
- **Odin 2**, ein polyphoner Synthesizer.

Installiere sie wie Surge XT: Leg die VST3- oder CLAP-Datei in den Standardordner (oder nutze
ihren Installer), drück **Erneut suchen** und wähle das Plugin als Klang der Spur.

## Schlagzeug-Plugins

Kommerzielle Schlagzeug-Plugins wie EZdrummer, Superior Drummer oder Addictive Drums
funktionieren als Klang einer Schlagzeugspur. Installiere das Plugin so, wie sein Hersteller es
beschreibt, sorge dafür, dass es in einem der VST3- oder CLAP-Ordner oben landet, drück
**Erneut suchen** und wähle es für die Schlagzeugspur (Schlagzeug-Plugins stehen auf
Schlagzeugspuren zuerst).

Taktloft sendet General-MIDI-Schlagzeugnoten auf Kanal 10, das Plugin sollte also seine
General-MIDI-Belegung nutzen. Noten, die es nicht belegt, bleiben stumm, und ein anders belegtes
Kit spielt die falschen Trommeln. Was du prüfen solltest:

- Die MIDI-Belegung („Mapping“) des Plugins ist General MIDI (oft „GM“ genannt).
- Kick, Snare und Hi-Hat erklingen auf den richtigen Pads, wenn du den Song spielst. Wenn nicht,
  belege die Pads nach den Noten in [Das Schlagzeug](/de/reference/drum-kit/) um (Spalte
  „General-MIDI-Note“).
- Halboffene Hi-Hats und Rimshots erreichen das Plugin als normale Hi-Hat und Snare, und
  Abdämpfungen von Becken werden nicht gesendet.

:::note
Taktloft bringt diese Instrumente nicht mit: Lizenzen, Namen und Klangbibliotheken gehören den
Herstellern. Ob Surge XT mit Taktloft ausgeliefert werden darf, ist noch offen.
:::
