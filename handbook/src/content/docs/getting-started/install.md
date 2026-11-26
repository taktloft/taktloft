---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Install Taktloft
description: Install Taktloft on Windows or Linux, or build it from source.
sidebar:
  order: 1
---

Taktloft comes as an installer for Windows and as a `.deb` package or an AppImage for Linux.
The sounds come with it: every installer contains the *MuseScore General* SoundFont and the
*Taktloft Rock Kit*, a sampled drum kit, so songs play right after installing. There is no public download page yet; until the first release,
the installers are only handed out for testing. You can always
[build Taktloft from source](#build-from-source).

## Windows

Run the setup program (`Taktloft_…_x64-setup.exe`). It installs Taktloft for your user
account only, so it doesn't ask for administrator rights, and adds Taktloft to the Start menu.
If the WebView2 runtime is missing (it is part of Windows 10 and 11), the setup program
downloads it.

The installers aren't signed yet, so Windows may warn that it "protected your PC". Click
**More info**, then **Run anyway**. To remove Taktloft, use **Settings → Apps → Installed
apps**. The uninstaller asks whether to delete the application data as well: your recent
files and what Taktloft remembers for each song (mixer, plugins and their settings). Leave it
unticked to keep them for a later installation.

## Linux

**Debian, Ubuntu and their relatives:** install the `.deb` package with apt, which also
installs the libraries it needs:

```sh
sudo apt install ./Taktloft_…_amd64.deb
```

Start Taktloft from your applications menu, or with `taktloft-desktop` in a terminal. It
opens on its [start page](/getting-started/first-song/#the-start-page).
The package also makes Taktloft the app for `.tlft` files, so double-clicking a song in your
file manager opens it. `sudo apt remove taktloft` removes it again.

**Other distributions:** the AppImage runs without installing. Make it executable and start
it:

```sh
chmod +x Taktloft_…_amd64.AppImage
./Taktloft_…_amd64.AppImage
```

If it doesn't start, your system may lack FUSE 2 (on Ubuntu 22.04 and newer: `sudo apt
install libfuse2`).

## Check the sounds

Start Taktloft with `--check-sounds` to see which SoundFont and which drum kit it uses and
whether they load: it prints the files, the loading times and the size of the kit, then quits
without opening a window (it reports a failure if either is missing).

```sh
taktloft-desktop --check-sounds
```

With the AppImage, put `--check-sounds` after its name. On Windows, Taktloft has no console
window to print to: add `--report sounds.txt` and read that file afterwards.

To play with a different SoundFont, start Taktloft with `--soundfont path/to/file.sf3`, or
set the environment variable `TAKTLOFT_SOUNDFONT` to the file. The licence and credits of
*MuseScore General* (free, MIT licence) are installed next to it, in
`sounds/MuseScore_General_License.md`.

The drum kit, `Taktloft_Rock_Kit.zip`, is looked for the same way: `--kit path/to/kit.zip`,
the environment variable `TAKTLOFT_KIT`, or the folder `sounds`. It is made from
*MuldjordKit3* by Lars Muldjord and shared under the CC BY 4.0 licence; see
[Credits and licences](/reference/credits/). In this version, drums still play the
SoundFont; the kit is loaded and ready for the next version.

## Build from source

### What you need

- A current stable [Rust](https://rustup.rs/) toolchain.
- [Node.js](https://nodejs.org/) 22.12 or newer, with npm.
- **On Windows:** the C++ build tools of Visual Studio (Rust's installer offers them). The
  WebView2 runtime is already part of Windows 10 and 11.
- **On Linux:** the development packages for ALSA, WebKitGTK and GTK 3. On Debian and Ubuntu:

  ```sh
  sudo apt install libasound2-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev
  ```

### Build

In the folder with Taktloft's source code, first build the user interface, then the app:

```sh
cd ui && npm ci && npm run build && cd ..
cargo build --release
```

The app is now in `target/release/`: `taktloft-desktop` (`taktloft-desktop.exe` on
Windows). Next: [open your first song](/getting-started/first-song/).

### Sounds

A build from source doesn't contain the SoundFont or the drum kit. This puts them where the
app finds them, in `target/release/sounds/` (it downloads about 38 MB from MuseScore's server
and the kit, about 16 MB, from the project's releases with the GitHub CLI `gh`, and checks both
files):

```sh
bash apps/desktop/scripts/fetch-sounds.sh
mkdir -p target/release/sounds
cp apps/desktop/sounds/MuseScore_General.sf3 apps/desktop/sounds/Taktloft_Rock_Kit.zip target/release/sounds/
```

Without `gh` (or without access), build the kit yourself: download *MuldjordKit3* from
[DrumGizmo.org](https://drumgizmo.org/wiki/doku.php?id=kits:muldjordkit), then run
`cargo run --release -p kitbuild -- --zip MuldjordKit3.zip --out Taktloft_Rock_Kit.zip` and
set `TAKTLOFT_KIT_SOURCE` to the result before running the script. `--no-kit` skips the kit;
the app then runs without it.

You can also download `MuseScore_General.sf3` by hand from
[MuseScore's download server](https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/),
put it into a folder `sounds` next to the app, or name it with `--soundfont` or
`TAKTLOFT_SOUNDFONT`.

### Installers

To build the installers yourself, see `apps/desktop/README.md` in the source code.
