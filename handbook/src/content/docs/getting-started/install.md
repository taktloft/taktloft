---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Install Taktloft
description: Install Taktloft on Windows or Linux, keep it up to date, and remove it.
sidebar:
  order: 1
---

Taktloft runs on Windows and Linux; macOS is on the roadmap
([#292](https://github.com/taktloft/taktloft/issues/292)). Every installer contains the sounds,
so songs play right after installing. Taktloft is not released yet: the installers are handed
out for testing.

## Windows

1. Run the setup program, `Taktloft_…_x64-setup.exe`.
2. If Windows says it "protected your PC", click **More info**, then **Run anyway**. The
   installer isn't signed (signing is on the roadmap,
   [#251](https://github.com/taktloft/taktloft/issues/251)).
3. Start Taktloft from the Start menu. It opens on its
   [start page](/getting-started/first-song/#the-start-page).

Taktloft is installed for your user account only, so the setup program doesn't ask for
administrator rights. It needs the WebView2 runtime, which is part of Windows 10 and 11; if it
is missing, the setup program downloads it, and nothing else.

## Linux

**Debian, Ubuntu and their relatives:** install the `.deb` package with apt, which also installs
the libraries it needs:

```sh
sudo apt install ./Taktloft_…_amd64.deb
```

Start Taktloft from your applications menu, or with `taktloft-desktop` in a terminal.
Double-clicking a `.tlft` song in your file manager opens it in Taktloft.

**Other distributions:** the AppImage runs without installing. Make it executable and start it:

```sh
chmod +x Taktloft_…_amd64.AppImage
./Taktloft_…_amd64.AppImage
```

If it doesn't start, install FUSE 2 (on Ubuntu 22.04 and newer: `sudo apt install libfuse2`).

## Update Taktloft

Taktloft looks for a new version when it starts and every few hours. When there is one, an
**Update available** button appears in the title bar, left of the gear. Click it. Updating takes
two clicks, and nothing restarts until you click the second:

- **Download update** downloads the new version (with a progress bar and **Cancel**). Then it
  waits; the button in the title bar reads **Restart to update**.
- The panel then lists your open songs and says which have unsaved changes. **Restart and reopen
  3 songs** installs the update and starts the new version. **Restarting is safe with unsaved
  changes:** Taktloft keeps them, asks nothing, and the new version opens every song again by
  itself, each in its tab with its unsaved changes
  ([After an update](/how-to/save-and-restore/#after-an-update)). **Save changes first** writes
  them to their files before you restart, if you prefer that.
- **What's new** opens the handbook page of that version in your web browser.

Taktloft checks each download against a key built into
the app and refuses a file that isn't Taktloft's, was changed on the way, or is another version
than the one offered. On Windows the setup program runs by itself and starts Taktloft again; the
AppImage replaces itself where it lies (it needs write access to its folder); the `.deb` package
asks for your password in the system's dialog.

**Settings → Updates** shows the version you run and has **Check for updates** and two
switches:

- **Check for updates automatically** (on).
- **Also offer pre-releases** (off). An official release has a version like `1.2.0`;
  pre-releases such as `1.2.0-rc.1` bring new features early and may have rough edges. With the
  switch on, Taktloft offers whichever is newer. Switched off again, it stays on the version you
  have until the next official release.

If Taktloft can't reach the update server (no connection, or too many requests from your
network), **Settings → Updates** says so, and the next look tries again.

## Remove Taktloft

- **Windows:** **Settings → Apps → Installed apps**. The uninstaller asks whether to delete the
  application data too: your recent files and what Taktloft remembers for each song (mixer,
  plugins and their settings). Leave it unticked to keep them. If Taktloft downloaded plugins
  for you ([Install free instruments](/how-to/install-free-instruments/)), they stay in your
  plugin folder, because other music programs may use them, unless you tick **Also remove the
  plugins Taktloft downloaded** and select which ones.
- **Linux:** `sudo apt remove taktloft`, or delete the AppImage.

## Check a download

Each installer comes with a checksum file of the same name ending in `.sha256`. With both files
in the same folder, these commands say whether the download is complete and is the file that was
built:

```powershell
# Windows (PowerShell): prints True if they match
(Get-FileHash .\Taktloft_…_x64-setup.exe).Hash -eq (Get-Content .\Taktloft_…_x64-setup.exe.sha256).Split(' ')[0]
```

```sh
# Linux: prints OK if they match
sha256sum -c Taktloft_…_amd64.deb.sha256
```

## If something doesn't work

- **Dropouts in the sound (Linux).** Taktloft plays through ALSA, which on most desktops leads
  into PipeWire or PulseAudio. It asks *rtkit* (package `rtkit`, which most desktops run) for
  real-time priority for its audio threads; you don't need to join a group or change limits. If
  the system refuses, Taktloft plays at normal priority, where a busy computer can cause
  dropouts.
- **The score isn't drawn (Linux).** Taktloft draws the score with WebGL2 through your graphics
  driver. If the driver offers none (often in a virtual machine with 3D acceleration on),
  Taktloft restarts itself with software rendering, which works the same but draws large songs
  more slowly. To start it that way yourself:
  `MESA_LOADER_DRIVER_OVERRIDE=llvmpipe taktloft-desktop`. If even that gives no WebGL2, the
  score area says so; updating the graphics driver usually helps.
- **No sound at all.** `taktloft-desktop --check-sounds` prints which SoundFont and drum kit
  Taktloft uses and whether they load, then quits (with the AppImage, put the option after its
  name; on Windows add `--report sounds.txt` and read that file).

Still stuck? Open an issue on [GitHub](https://github.com/taktloft/taktloft/issues) and say
what you tried, what you expected and what happened.
