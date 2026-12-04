---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Kostenlose Instrumente installieren
description: Surge XT von Taktloft in seinen eigenen Plugin-Ordner laden lassen, andere kostenlose Synthesizer installieren und Schlagzeug-Plugins mit Taktloft nutzen.
source: 366b580db7e9
---

Taktloft spielt Schlagzeug mit dem eigenen Kit und alles andere mit General-MIDI-Klängen. Für
Synthesizer, Orgeln, Klaviere und andere Schlagzeuge installiere ein VST3- oder CLAP-Instrument
und wähle es als Klang der Spur. Eines lädt Taktloft für dich herunter, Surge XT; die anderen
lädst du bei ihren Herstellern.

Gitarren und Bässe spielen auf Taktlofts eigener Gitarren-Engine, solange du nichts anderes
wählst; sie ist für sie gemacht. Behalte sie für Gitarren- und Bassstimmen und nimm Plugins für
Synthesizer-Stimmen.

## Surge XT: von Taktloft heruntergeladen

*Surge XT* ist ein kostenloser Open-Source-Synthesizer (GPL-3.0) vom Surge Synth Team, mit
einer großen Sammlung von Klängen. Unter Windows und Linux lädt Taktloft ihn für dich herunter:
Version 1.3.4, das CLAP-Plugin mit seinen Werksklängen und Wavetables, aus dem Release des
Surge-Teams auf GitHub (etwa 300 MB unter Windows und 350 MB unter Linux; auf der Festplatte
belegt er etwa 410 MB). Jede Datei wird mit der Größe und Prüfsumme verglichen, die Taktloft für
sie kennt, bevor etwas entpackt wird.

Er kommt in **Taktlofts eigenen Plugin-Ordner**, nicht in die Plugin-Ordner des Systems. So
sehen andere Musikprogramme ihn nicht, und eine eigene Installation von Surge XT, falls du eine
hast, bleibt, wie sie ist:

- **Windows:** `%APPDATA%\de.strassan.taktloft\plugins\Surge XT`
- **Linux:** `~/.local/share/de.strassan.taktloft/plugins/Surge XT`

Taktloft sucht dort immer nach Plugins, zusätzlich zu den Standardordnern.

### Wann er angeboten wird

- **Windows-Installer:** Die Willkommensseite hat ein Kästchen **Surge XT herunterladen
  (Synthesizer, etwa 300 MB)**, angehakt. Lass es angehakt, und der Installer lädt Surge XT am
  Ende der Installation herunter (die Detailliste zeigt den Fortschritt). Nimm den Haken weg,
  und Taktloft fragt nicht mehr danach. Schlägt der Download fehl, wird die Installation
  trotzdem fertig, und Taktloft fragt beim ersten Start.
- **Erster Start** (Linux, und Windows, wenn der Installer ihn nicht laden konnte): Taktloft
  fragt einmal: **Surge XT herunterladen, einen kostenlosen Synthesizer (etwa 350 MB)?**
  **Herunterladen** startet ihn, mit Fortschrittsbalken und **Abbrechen**. **Jetzt nicht** fragt
  beim nächsten Start von Taktloft wieder; **Nicht mehr fragen** fragt nie wieder.
- **Die Instrumentenauswahl:** Im Abschnitt **Klang** einer Spur listet **Instrument-Plugin …**
  den Eintrag **Surge XT (nicht installiert)**, solange er fehlt. Wähle ihn: Taktloft lädt ihn
  herunter, zeigt den Fortschritt (mit **Abbrechen**), und danach spielt die Spur Surge XT.
- **Ein Song, der ihn nutzt:** Ein mit Surge XT gemachter Song sagt auf einem Computer ohne Surge
  XT im Abschnitt **Klang**, dass er fehlt (die Spur spielt so lange ihren automatischen Klang),
  mit einer Schaltfläche **Surge XT herunterladen**. Sobald er da ist, spielen die Surge-XT-Spuren
  des Songs ihn wieder, mit den im Song gespeicherten Klängen.
- **Einstellungen:** **Kostenlose Instrumente** zeigt, ob Surge XT installiert ist, mit
  **Herunterladen** und **Entfernen**.

Ein abgebrochener oder fehlgeschlagener Download hinterlässt nichts, und die Meldung sagt, was
schiefging (keine Verbindung oder eine Datei, die nicht die erwartete ist). Downloads gehen über
den Proxy, auf den dein System eingestellt ist (die Variable `HTTPS_PROXY` oder die
Proxy-Einstellung von Windows).

### Entfernen

**Einstellungen** → **Kostenlose Instrumente** → **Entfernen** löscht den Ordner. Unter Windows
entfernt ihn auch das Deinstallationsprogramm, wenn du „Anwendungsdaten löschen“ anhakst. Im
Terminal (beim AppImage die Optionen hinter seinen Namen setzen):

```sh
taktloft-desktop --fetch-instrument surge-xt    # herunterladen, mit Fortschritt
taktloft-desktop --remove-instrument surge-xt   # entfernen
```

Beide schreiben, was sie tun, und beenden sich, ohne ein Fenster zu öffnen; Taktloft sucht beim
nächsten Start neu nach Plugins. Unter Windows hat Taktloft kein Konsolenfenster für diese
Ausgabe, nimm dort die Einstellungen.

### Benutzen

Wähle im Abschnitt **Klang** einer Spur **Instrument-Plugin …**, tipp *surge* und drück
<kbd>Eingabe</kbd>. **Fenster zeigen** öffnet seinen Editor, in dem du einen Klang wählst. Was du
in seinem Fenster wählst, wird mit dem Song gespeichert.

### Selbst installieren

Auf anderen Systemen (macOS), oder um die VST3-Version oder andere DAWs zu nutzen, installiere
Surge XT von seiner Website ([surge-synthesizer.github.io](https://surge-synthesizer.github.io/))
oder von der Release-Seite auf GitHub:

- **Windows:** Sein Installer legt das VST3 in `C:\Program Files\Common Files\VST3` und das
  CLAP in `C:\Program Files\Common Files\CLAP`.
- **Linux:** Der Download „nur Plugins“ ist ein Archiv mit `Surge XT.vst3` und `Surge XT.clap`
  (und `Surge XT Effects` in beiden Formaten). Kopiere `Surge XT.vst3` nach `~/.vst3` und
  `Surge XT.clap` nach `~/.clap` (leg die Ordner an, falls sie fehlen). Bietet deine
  Distribution Surge XT als Paket an, installiert es sie unter `/usr/lib/vst3` und
  `/usr/lib/clap`.

Drück danach in der Instrumentenauswahl **Erneut suchen**. Taktloft findet Plugins in diesen
Standardordnern; für andere Ordner trag sie in die Umgebungsvariable `TAKTLOFT_PLUGIN_PATH` ein
(siehe [Plugins hinzufügen](/de/getting-started/play/#plugins-effekte-hinzufügen)). Ein selbst
installiertes Surge XT zählt: Taktloft bietet den Download dann nicht an.

## Andere kostenlose Instrumente

Auch diese sind kostenlos und Open Source, mit Downloads für Windows und Linux auf ihren
eigenen Seiten (schau auf der Seite des Projekts, welche Formate es anbietet; nicht alle bieten
beide):

- **Dexed**, ein FM-Synthesizer, der DX7-Klänge lädt.
- **OB-Xf**, ein subtraktiver Synthesizer im Stil des Oberheim OB-X (er setzt OB-Xd fort).
- **Odin 2**, ein polyphoner Synthesizer.

Installiere sie wie unter [Selbst installieren](#selbst-installieren): Leg die VST3- oder
CLAP-Datei in den Standardordner (oder nutze ihren Installer), drück **Erneut suchen** und wähle
das Plugin als Klang der Spur.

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
Herstellern. Auch Surge XT steckt nicht in den Installern: Taktloft lädt ihn für dich aus dem
Release des Surge-Teams herunter.
:::
