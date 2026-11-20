---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Einen Klang für eine Spur wählen
description: Eine Spur mit Taktlofts eigenen Klängen oder einem Instrument-Plugin spielen und das Fenster des Plugins öffnen.
---

Jede Spur hat einen Klang. Taktloft wählt einen, wenn du einen Song öffnest, und du kannst ihn
für jede Spur ändern.

## Wo

Wähle die Spur (klick sie in der Spurliste des [Inspektors](/de/getting-started/inspector/) an
oder ihr Namensband im [Mischpult](/de/getting-started/play/#spuren-mischen)), öffne den
Abschnitt **Klang** in der Spurgruppe des Inspektors und wähle eine der Optionen. Welche du
siehst, hängt von der Spur ab:

- **Automatisch** (die Voreinstellung) zeigt, was gerade spielt. Eine Gitarre oder ein Bass
  spielt mit Taktlofts Gitarrenklang durch den Verstärker, den ihr Klang verlangt. Eine
  Schlagzeugspur spielt das *Taktloft Rock Kit*, wenn das Kit die Trommeln hat, die die Spur
  benutzt; Percussion mit Congas, Kuhglocken und Ähnlichem bleibt beim General-MIDI-Klang. Alles
  andere spielt den General-MIDI-Klang.
- **Taktloft-Gitarre mit Verstärker** und **Taktloft-Gitarre, clean (ohne Verstärker)**, für
  Gitarren und Bässe.
- **Taktloft Rock Kit**, für Schlagzeugspuren. Fehlen dem Kit einige Trommeln der Spur, sagt der
  Abschnitt, wie viele es hat; die übrigen bleiben stumm.
- **General-MIDI-Klang (MuseScore General)**, für jede Spur: der Weg zurück, wenn du ihn
  vorziehst oder ein anderer Klang zu einer Spur nicht passt.
- **Instrument-Plugin …** öffnet eine Suche über die VST3- und CLAP-Instrumente auf deinem
  Computer. Tipp einen Teil des Namens und drück <kbd>Eingabe</kbd> für den ersten Treffer, oder
  wähle mit den Pfeiltasten oder der Maus. Auf einer Schlagzeugspur stehen Schlagzeug-Plugins
  zuerst. Ist die Liste leer, installiere zuerst ein Instrument ([Kostenlose Instrumente
  installieren](/de/how-to/install-free-instruments/)) und drück **Erneut suchen**.
  <kbd>Esc</kbd> schließt die Suche.

## Das Fenster eines Plugins

Ein gewähltes Plugin steht unter den Optionen mit **Fenster zeigen**; das öffnet das eigene
Fenster des Plugins mit Reglern und Presets und schließt es wieder. Plugin-Fenster öffnen sich
getrennt vom Taktloft-Fenster.

## Was Taktloft sich merkt

Die Wahl wird mit dem Song gespeichert, wie das Mischpult: Öffnest du dieselbe Songdatei
wieder, spielt jede Spur, was du gewählt hast. Auch die eigenen Einstellungen des Plugins (der
Klang, den du gebaut hast) werden gespeichert, wenn du die Wahl änderst, **Pause** drückst,
einen anderen Song öffnest oder Taktloft schließt.

Nutzt ein Song ein Plugin, das nicht mehr installiert ist, sagt der Abschnitt das, und die Spur
spielt, was „Automatisch“ wählen würde; Taktloft behält die Einstellungen des Plugins, sie sind
wieder da, wenn du es installierst.

Spielt die Musik, wenn du einen Klang änderst, beginnt sie von dem Takt neu, in dem sie war (die
Instrumente werden neu aufgebaut). Ohne Musik nutzt das nächste **Abspielen** den neuen Klang.

## Schlagzeug-Plugins

Taktloft sendet *General-MIDI*-Schlagzeugnoten auf Kanal 10 an ein Schlagzeug-Plugin: Kick auf 35
und 36, Snare auf 38, geschlossene Hi-Hat auf 42 und so weiter. Wähle im Plugin die General-MIDI-
Schlagzeugbelegung (viele Plugins nennen sie „GM“ oder „General MIDI“ im MIDI-Map- oder
Preset-Menü). Die Noten stehen in [Das Schlagzeug](/de/reference/drum-kit/). Halboffene Hi-Hats
und Rimshots spielen als normale Hi-Hat und Snare, und abgedämpfte Becken entfallen, weil General
MIDI dafür keine Noten hat.

Klingt ein Schlagzeug-Plugin falsch, prüf, ob seine Belegung General MIDI entspricht: Ein
anders belegtes Kit spielt zu denselben Noten die falschen Trommeln. Lade die General-MIDI-
Belegung des Plugins oder belege seine Pads nach der Tabelle um.

:::caution
Taktloft gleicht die Verzögerung eines Plugins noch nicht aus, und Plugins laufen innerhalb von
Taktloft: Ein Plugin, das abstürzt, reißt Taktloft mit.
:::
