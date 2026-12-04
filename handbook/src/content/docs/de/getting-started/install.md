---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Taktloft installieren
description: Taktloft unter Windows oder Linux installieren oder aus dem Quellcode bauen.
sidebar:
  order: 1
source: 366b580db7e9
---

Taktloft gibt es als Installer für Windows und als `.deb`-Paket oder AppImage für Linux. Die
Klänge sind dabei: Jeder Installer enthält die SoundFont *MuseScore General* und das *Taktloft
Rock Kit*, ein gesampeltes Schlagzeug, Songs spielen also gleich nach der Installation. Eine öffentliche Download-Seite gibt es noch nicht; bis zur
ersten Version werden die Installer nur zum Testen weitergegeben. Du kannst Taktloft jederzeit
[aus dem Quellcode bauen](#aus-dem-quellcode-bauen).

## Windows

Starte das Setup-Programm (`Taktloft_…_x64-setup.exe`). Es installiert Taktloft nur für dein
Benutzerkonto, fragt deshalb nicht nach Administratorrechten, und trägt Taktloft ins
Startmenü ein. Fehlt die WebView2-Laufzeit (sie ist Teil von Windows 10 und 11), lädt das
Setup-Programm sie herunter. Seine Willkommensseite hat ein Kästchen **Surge XT herunterladen
(Synthesizer, etwa 300 MB)**, angehakt: Dann wird der kostenlose Synthesizer Surge XT am Ende der
Installation in Taktlofts eigenen Plugin-Ordner geladen. Nimm den Haken weg, um das auszulassen
([Kostenlose Instrumente installieren](/de/how-to/install-free-instruments/)).

Die Installer sind noch nicht signiert, deshalb warnt Windows eventuell, es habe „den PC
geschützt“. Klicke auf **Weitere Informationen** und dann auf **Trotzdem ausführen**.
Entfernen kannst du Taktloft unter **Einstellungen → Apps → Installierte Apps**. Das
Deinstallationsprogramm fragt, ob es auch die Anwendungsdaten löschen soll: deine zuletzt
geöffneten Dateien, was Taktloft sich für jeden Song merkt (Mixer, Plugins und ihre
Einstellungen) und die Instrumente, die es heruntergeladen hat (Surge XT). Lass das Häkchen weg,
um sie für eine spätere Installation zu behalten.

## Linux

**Debian, Ubuntu und Verwandte:** Installiere das `.deb`-Paket mit apt, das auch die nötigen
Bibliotheken mitinstalliert:

```sh
sudo apt install ./Taktloft_…_amd64.deb
```

Starte Taktloft über das Anwendungsmenü oder mit `taktloft-desktop` im Terminal. Es
öffnet sich mit seiner [Startseite](/de/getting-started/first-song/#die-startseite).
Das Paket macht Taktloft außerdem zur App für `.tlft`-Dateien: Ein Doppelklick auf einen Song im
Dateimanager öffnet ihn. `sudo apt remove taktloft` entfernt es wieder.

Beim ersten Start fragt Taktloft, ob es den kostenlosen Synthesizer Surge XT (etwa 350 MB) in
seinen eigenen Plugin-Ordner laden soll: **Herunterladen**, **Jetzt nicht** oder **Nicht mehr
fragen** ([Kostenlose Instrumente installieren](/de/how-to/install-free-instruments/)). Das
AppImage fragt genauso.

**Andere Distributionen:** Das AppImage läuft ohne Installation. Mach es ausführbar und
starte es:

```sh
chmod +x Taktloft_…_amd64.AppImage
./Taktloft_…_amd64.AppImage
```

Startet es nicht, fehlt deinem System vielleicht FUSE 2 (unter Ubuntu 22.04 und neuer: `sudo
apt install libfuse2`).

**Ton unter Linux:** Taktloft spielt über ALSA, das auf den meisten Desktops in PipeWire oder
PulseAudio mündet, in Blöcken von 1024 Frames (etwa 21 ms bei 48 kHz). Damit nichts aussetzt,
bittet es über *rtkit* (Paket `rtkit`), das die meisten Desktops schon laufen haben, um
Echtzeit-Priorität für seine Audio-Threads; du musst dafür keiner Gruppe beitreten und keine
Grenzen ändern. Lehnt das System ab, spielt Taktloft trotzdem, mit normaler Priorität, und auf
einem ausgelasteten Rechner kann der Ton dann aussetzen.

## Klänge prüfen

Starte Taktloft mit `--check-sounds`, um zu sehen, welche SoundFont und welches Schlagzeug-Kit
es verwendet und ob sie sich laden lassen: Es gibt die Dateien, die Ladezeiten und die Größe
des Kits aus und beendet sich, ohne ein Fenster zu öffnen (fehlt eines von beiden, meldet es
einen Fehler).

```sh
taktloft-desktop --check-sounds
```

Beim AppImage schreibst du `--check-sounds` hinter seinen Namen. Unter Windows hat Taktloft
kein Konsolenfenster für die Ausgabe: Hänge `--report klaenge.txt` an und lies danach diese
Datei.

Um mit einer anderen SoundFont zu spielen, starte Taktloft mit `--soundfont
pfad/zur/datei.sf3` oder setze die Umgebungsvariable `TAKTLOFT_SOUNDFONT` auf die Datei.
Lizenz und Danksagungen von *MuseScore General* (frei, MIT-Lizenz) liegen daneben, in
`sounds/MuseScore_General_License.md`.

Das Schlagzeug-Kit, `Taktloft_Rock_Kit.zip`, wird genauso gesucht: `--kit pfad/zum/kit.zip`,
die Umgebungsvariable `TAKTLOFT_KIT` oder der Ordner `sounds`. Es ist aus *MuldjordKit3* von
Lars Muldjord gemacht und steht unter der Lizenz CC BY 4.0, siehe
[Danksagungen und Lizenzen](/de/reference/credits/). In dieser Version spielt das Schlagzeug
noch die SoundFont; das Kit wird geladen und liegt für die nächste Version bereit.

## Aus dem Quellcode bauen

### Was du brauchst

- Eine aktuelle stabile [Rust](https://rustup.rs/)-Toolchain.
- [Node.js](https://nodejs.org/) 22.12 oder neuer, mit npm.
- **Unter Windows:** die C++-Build-Tools von Visual Studio (der Rust-Installer bietet sie an).
  Die WebView2-Laufzeit ist in Windows 10 und 11 schon enthalten.
- **Unter Linux:** die Entwicklungspakete für ALSA, D-Bus, WebKitGTK und GTK 3. Unter Debian und
  Ubuntu:

  ```sh
  sudo apt install libasound2-dev libdbus-1-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev
  ```

### Bauen

Im Ordner mit dem Quellcode von Taktloft erledigt das Build-Skript alle Schritte in der
richtigen Reihenfolge: Es baut die Oberfläche, lädt die SoundFont und das Schlagzeug-Kit, falls
sie fehlen, und baut dann die App.

```sh
./build.sh desktop          # Linux
.\build.ps1 desktop         # Windows (PowerShell)
```

Die App liegt dann in `target/release/`: `taktloft-desktop` (unter Windows
`taktloft-desktop.exe`), mit ihren Klängen daneben in `target/release/sounds/`. Weiter geht es
mit [deinem ersten Song](/de/getting-started/first-song/).

`./build.sh --help` zeigt, was es sonst noch bauen kann, zum Beispiel `installer` (die
Installer, mit den Klängen darin) oder `handbook` (dieses Handbuch). Wenn Windows das Skript
nicht ausführen will, starte es mit `powershell -ExecutionPolicy Bypass -File build.ps1 desktop`.

### Klänge

Das Skript lädt die SoundFont, etwa 38 MB, vom Server von MuseScore und das Schlagzeug-Kit,
etwa 16 MB, mit der GitHub-CLI `gh` aus den Releases des Projekts und prüft beide Dateien. Das
passiert nur einmal; danach nimmt es die Kopien in `apps/desktop/sounds/`. Unter Windows
braucht es Git Bash, das mit Git für Windows kommt.

Ohne `gh` (oder ohne Zugriff) baust du das Kit selbst: Lade *MuldjordKit3* von
[DrumGizmo.org](https://drumgizmo.org/wiki/doku.php?id=kits:muldjordkit), führe dann
`cargo run --release -p kitbuild -- --zip MuldjordKit3.zip --out Taktloft_Rock_Kit.zip` aus und
setze `TAKTLOFT_KIT_SOURCE` auf das Ergebnis, bevor du das Build-Skript startest. `--no-kit`
überspringt das Kit; die App läuft dann ohne.

Du kannst `MuseScore_General.sf3` auch von Hand vom
[Download-Server von MuseScore](https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/)
laden und in einen Ordner `sounds` neben der App legen oder sie mit `--soundfont` bzw.
`TAKTLOFT_SOUNDFONT` angeben.

### Installer

`./build.sh installer` (Linux: `.deb` und AppImage) oder `.\build.ps1 installer` (Windows:
Setup-Programm) baut Installer, die die App und ihre Klänge enthalten. Sie landen in
`target/release/bundle/`. Mehr dazu in `apps/desktop/README.md` im Quellcode.
