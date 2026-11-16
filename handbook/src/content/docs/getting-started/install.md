---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Install Taktloft
description: Build Taktloft from source on Windows or Linux.
sidebar:
  order: 1
---

There are no ready-made downloads yet. Until the first release, you build Taktloft from its
source code.

## What you need

- A current stable [Rust](https://rustup.rs/) toolchain.
- [Node.js](https://nodejs.org/) 22.12 or newer, with npm.
- **On Windows:** the C++ build tools of Visual Studio (Rust's installer offers them). The
  WebView2 runtime is already part of Windows 10 and 11.
- **On Linux:** the development packages for ALSA, WebKitGTK and GTK 3. On Debian and Ubuntu:

  ```sh
  sudo apt install libasound2-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev
  ```

## Build

In the folder with Taktloft's source code, first build the user interface, then the app:

```sh
cd ui && npm ci && npm run build && cd ..
cargo build --release
```

The app is now in `target/release/`: `taktloft-desktop` (`taktloft-desktop.exe` on
Windows). Next: [open your first song](/getting-started/first-song/).

## Sounds

To [play songs](/getting-started/play/), Taktloft needs the *MuseScore General* SoundFont
(free, MIT licence, about 38 MB). Download `MuseScore_General.sf3` from
[MuseScore's download server](https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/)
and put it into a folder `sounds` next to the app, so the app finds
`target/release/sounds/MuseScore_General.sf3`. Elsewhere, start the app with
`--soundfont path/to/MuseScore_General.sf3`, or set the environment variable
`TAKTLOFT_SOUNDFONT` to the file.
