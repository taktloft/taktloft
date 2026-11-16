---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Taktloft installieren
description: Taktloft unter Windows oder Linux aus dem Quellcode bauen.
sidebar:
  order: 1
---

Fertige Downloads gibt es noch nicht. Bis zur ersten Version baust du Taktloft aus dem
Quellcode.

## Was du brauchst

- Eine aktuelle stabile [Rust](https://rustup.rs/)-Toolchain.
- [Node.js](https://nodejs.org/) 22.12 oder neuer, mit npm.
- **Unter Windows:** die C++-Build-Tools von Visual Studio (der Rust-Installer bietet sie an).
  Die WebView2-Laufzeit ist in Windows 10 und 11 schon enthalten.
- **Unter Linux:** die Entwicklungspakete für ALSA, WebKitGTK und GTK 3. Unter Debian und
  Ubuntu:

  ```sh
  sudo apt install libasound2-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev
  ```

## Bauen

Im Ordner mit dem Quellcode von Taktloft zuerst die Oberfläche bauen, dann die App:

```sh
cd ui && npm ci && npm run build && cd ..
cargo build --release
```

Die App liegt dann in `target/release/`: `taktloft-desktop` (unter Windows
`taktloft-desktop.exe`). Weiter geht es mit [deinem ersten Song](/de/getting-started/first-song/).

## Klänge

Um [Songs abzuspielen](/de/getting-started/play/), braucht Taktloft die SoundFont *MuseScore
General* (frei, MIT-Lizenz, etwa 38 MB). Lade `MuseScore_General.sf3` vom
[Download-Server von MuseScore](https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/)
herunter und lege sie in einen Ordner `sounds` neben der App, sodass die App
`target/release/sounds/MuseScore_General.sf3` findet. Liegt sie woanders, starte die App mit
`--soundfont pfad/zu/MuseScore_General.sf3` oder setze die Umgebungsvariable
`TAKTLOFT_SOUNDFONT` auf die Datei.
