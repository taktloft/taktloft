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

Each installer comes with a checksum file of the same name ending in `.sha256`. It lets you
check that your download is complete and is the file that was built, which matters as long as
the Windows installer isn't signed. On Windows, with both files in the same folder, this
PowerShell line prints `True` if they match:

```powershell
(Get-FileHash .\Taktloft_…_x64-setup.exe).Hash -eq (Get-Content .\Taktloft_…_x64-setup.exe.sha256).Split(' ')[0]
```

On Linux, with both files in the same folder, `sha256sum -c` prints `OK` if they match:

```sh
sha256sum -c Taktloft_…_amd64.deb.sha256
```

## Windows

Run the setup program (`Taktloft_…_x64-setup.exe`). It installs Taktloft for your user
account only, so it doesn't ask for administrator rights, and adds Taktloft to the Start menu.
If the WebView2 runtime is missing (it is part of Windows 10 and 11), the setup program
downloads it. The setup program downloads nothing else. A Surge XT that an earlier setup
program or Taktloft downloaded into your plugin folder stays where it is, whether you install
a new version over it or not ([Install free instruments](/how-to/install-free-instruments/)).

The installers aren't signed yet, so Windows may warn that it "protected your PC". Click
**More info**, then **Run anyway**. To remove Taktloft, use **Settings → Apps → Installed
apps**. The uninstaller asks whether to delete the application data as well: your recent
files and what Taktloft remembers for each song (mixer, plugins and their settings). Leave it
unticked to keep them for a later installation.

Plugins that Taktloft downloaded stay in your plugin folder by default, because other music
programs may use them. If Taktloft installed any, the uninstaller first shows a page that lists
them, with the box **Also remove the plugins Taktloft downloaded** (unticked) and a list in
which you can select or clear each plugin; only the ones you select are removed, and nothing is
removed if you cancel the uninstallation. A Surge XT you installed yourself is never on the
list. Updates don't show the page.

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

Neither the package nor the AppImage downloads anything, and Taktloft doesn't ask about it
when it starts. If you want the free synthesizer Surge XT, Taktloft downloads it when you ask
(the instrument picker or **Settings**, [Install free
instruments](/how-to/install-free-instruments/)).

**Other distributions:** the AppImage runs without installing. Make it executable and start
it:

```sh
chmod +x Taktloft_…_amd64.AppImage
./Taktloft_…_amd64.AppImage
```

If it doesn't start, your system may lack FUSE 2 (on Ubuntu 22.04 and newer: `sudo apt
install libfuse2`).

**Sound on Linux:** Taktloft plays through ALSA, which on most desktops leads into PipeWire or
PulseAudio, in blocks of 1024 frames (about 21 ms at 48 kHz). For playback without dropouts it
asks for real-time priority for its audio threads, through *rtkit* (package `rtkit`), which
most desktops run already; you don't need to join a group or change any limits. If the
system refuses, Taktloft still plays, at normal priority, where a busy computer can cause
dropouts.

**Graphics on Linux:** Taktloft draws the score with WebGL2, through your graphics driver. If
the driver offers none (it is missing or broken, as it often is in a virtual machine with 3D
acceleration switched on), Taktloft starts again by itself with software rendering
(Mesa's llvmpipe), which draws without the graphics card: it works the same, only drawing
large songs is slower. You can start it that way yourself:
`MESA_LOADER_DRIVER_OVERRIDE=llvmpipe taktloft-desktop`. If even that gives no WebGL2, the rest of
Taktloft still works and the score area says that it can't draw the score; updating the
graphics driver usually helps.

## Update Taktloft

Taktloft updates itself; you don't download or open anything. When it starts, and every few
hours while it runs, it looks for a newer version. If there is one, an **Update available**
button appears in the title bar, left of the gear. Click it to see the version and choose:

- **Update and restart** downloads the new version (a progress bar shows how far it is, with
  **Cancel**), asks about unsaved changes the way closing the window does
  ([Save and restore](/how-to/save-and-restore/#closing-with-unsaved-changes)), installs it and
  starts it. If you answer **Cancel** to the question, the update stays downloaded, and the
  button, now **Restart to update**, offers it again when you are ready. Your songs wait on the
  start page: **Restore last session** brings them back, unsaved changes included.
- **What's new** opens the handbook page of that version in your web browser.

Taktloft never installs anything without that click. Before it runs an update it checks the
download against a key that is built into the app, and refuses a file that isn't ours, was
changed on the way or is another version than the one offered. On Windows the setup program runs by itself, shows its progress and starts
Taktloft again, which then removes the downloaded installer. The Linux AppImage replaces itself where it lies (it needs write access to its
folder); the `.deb` package asks for your password in the system's dialog.

**Settings → Updates** shows the version you run, has **Check for updates** and these two
switches ([Settings](/getting-started/settings/#updates)):

- **Check for updates automatically** (on): whether Taktloft looks by itself.
- **Also offer pre-releases** (off): see below.

**Official releases and pre-releases.** An official release has a version like `1.2.0`. Before
it, there can be pre-releases such as `1.2.0-rc.1` (the part after the hyphen says what it is),
which bring new features early and may still have rough edges. Taktloft offers official releases
only, unless you switch **Also offer pre-releases** on; then it offers whichever is newest, and
once the official release that follows is out, that one. Taktloft doesn't go back to an older
version when you switch it off again: it waits for the next official release.

Updating works for an installed version only (the setup program, the `.deb` or the AppImage),
not for one you built from source. If Taktloft can't look for updates (no connection, or GitHub
refuses too many requests from your network), **Settings → Updates** says so, and the next look
tries again.

## Where to find help

This handbook is at [docs.taktloft.com](https://docs.taktloft.com), with a copy for every
version of Taktloft: the version menu at the top of a page switches between the latest
version, the release candidate that is about to become the next one (while there is one), the
next version that isn't released yet, and the older ones. The pages of a version describe what
that version does and nothing newer.

A help link in Taktloft, such as **How to install free instruments** in the list of
instruments when none is found, opens the page of the version you run, in your web browser. A
development build that isn't a release opens the pages of the next version. If the version you
run has no such page, you land on the page of the same name in the latest version.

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
- **On Linux:** the development packages for ALSA, D-Bus, WebKitGTK and GTK 3. On Debian and Ubuntu:

  ```sh
  sudo apt install libasound2-dev libdbus-1-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev
  ```

### Build

In the folder with Taktloft's source code, the build script does every step in the right
order: it builds the user interface, downloads the SoundFont and the drum kit if they are
missing, and then builds the app.

```sh
./build.sh desktop          # Linux
.\build.ps1 desktop         # Windows (PowerShell)
```

The app is now in `target/release/`: `taktloft-desktop` (`taktloft-desktop.exe` on
Windows), with its sounds next to it in `target/release/sounds/`. Next:
[open your first song](/getting-started/first-song/).

`./build.sh --help` lists everything else it can build, for example `installer` (the
installers, with the sounds inside) or `handbook` (this handbook). If Windows refuses to run
the script, start it with `powershell -ExecutionPolicy Bypass -File build.ps1 desktop`.

### Sounds

The script downloads the SoundFont, about 38 MB, from MuseScore's server and the drum kit,
about 16 MB, from the project's releases with the GitHub CLI `gh`, and checks both files. It
does this only once; after that it uses the copies in `apps/desktop/sounds/`. On Windows it
needs Git Bash, which comes with Git for Windows.

Without `gh` (or without access), build the kit yourself: download *MuldjordKit3* from
[DrumGizmo.org](https://drumgizmo.org/wiki/doku.php?id=kits:muldjordkit), then run
`cargo run --release -p kitbuild -- --zip MuldjordKit3.zip --out Taktloft_Rock_Kit.zip` and
set `TAKTLOFT_KIT_SOURCE` to the result before running the build script. `--no-kit` skips
the kit; the app then runs without it.

You can also download `MuseScore_General.sf3` by hand from
[MuseScore's download server](https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/),
put it into a folder `sounds` next to the app, or name it with `--soundfont` or
`TAKTLOFT_SOUNDFONT`.

### Installers

`./build.sh installer` (Linux: `.deb` and AppImage) or `.\build.ps1 installer` (Windows:
setup program) builds installers that contain the app and its sounds. They end up in
`target/release/bundle/`. More in `apps/desktop/README.md` in the source code.
