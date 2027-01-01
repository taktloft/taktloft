---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Install Taktloft
description: Install Taktloft on Windows or Linux, keep it up to date, and remove it.
sidebar:
  order: 1
---

Taktloft runs on Windows and Linux. All sounds are included. There is
[no version for macOS yet](https://github.com/taktloft/taktloft/issues/292).

Taktloft is not released yet. At the moment, only testers get the installer.

## Windows

1. Double-click the file `Taktloft_…_x64-setup.exe`.
2. If Windows shows "Windows protected your PC", click **More info**, then **Run anyway**. Windows shows this
   because the installer [isn't signed yet](https://github.com/taktloft/taktloft/issues/251).
3. Follow the steps of the installer.
4. Open Taktloft from the Start menu.

You don't need administrator rights.

## Linux

On Debian, Ubuntu and similar systems, use the `.deb` package:

1. Open a terminal in the folder with the download.
2. Run this command:

   ```sh
   sudo apt install ./Taktloft_…_amd64.deb
   ```

3. Open Taktloft from your applications menu.

On other systems, use the AppImage. It runs without installing:

```sh
chmod +x Taktloft_…_amd64.AppImage
./Taktloft_…_amd64.AppImage
```

If the AppImage doesn't start, install FUSE 2. On Ubuntu, the command is `sudo apt install libfuse2`.

## After installing

Write [your first song](/getting-started/first-song/). Later, you can also double-click a Taktloft song (a `.tlft` file)
to open it.

## Update Taktloft

When there is a new version, **Update available** appears at the top right.

1. Click **Update available**, then **Download update**. You can go on working.
2. Wait for the download. If you closed the box, click **Restart to update** at the top right to open it again.
3. In the box, click **Restart now** or **Restart and reopen … songs**. Your songs open again in the new version, also
   with changes you haven't saved.

On Linux, the `.deb` package asks for your password. The AppImage must be in a folder where you may change files.

### Look for an update yourself

1. Open the [settings](/getting-started/settings/) and choose **General**.
2. Under **Updates**, click **Check for updates**.

Here you can also switch on **Also offer pre-releases**. These are test versions with new features and more bugs. If you
switch it off again, you keep your version until the next normal release.

## Remove Taktloft

- **Windows:** open the Windows settings, choose **Apps**, then **Installed apps**, and remove Taktloft. The
  uninstaller asks if it should also delete Taktloft's data, such as the list of recent songs and changes you
  haven't saved. Your song files stay.
- **Linux:** run `sudo apt remove taktloft`, or delete the AppImage.

[Free instruments](/how-to/install-free-instruments/) that you downloaded with Taktloft stay on your computer,
because other programs may use them. On Windows, you can choose in the uninstaller to remove them too.

## If something doesn't work

### You hear nothing

Check the [audio device](/getting-started/settings/#audio) in the settings first. If that doesn't help, run
`taktloft-desktop --check-sounds` in a terminal. It tells you if the sounds are missing or damaged.
For the AppImage, run `./Taktloft_…_amd64.AppImage --check-sounds` instead.

On Windows, add `--report sounds.txt` and open the file `sounds.txt`.

### The sound crackles

Choose a larger **Buffer size** in the [settings](/getting-started/settings/#audio). On Linux, also check that the
package `rtkit` is installed. It lets Taktloft play before other programs do their work.

### The score is empty or slow on Linux

Update the driver of your graphics card. If the driver doesn't work with Taktloft, the score is drawn without
it, which is slower for long songs. You can also start Taktloft this way yourself:

```sh
MESA_LOADER_DRIVER_OVERRIDE=llvmpipe taktloft-desktop
```

### Something else

[Open an issue on GitHub](https://github.com/taktloft/taktloft/issues). Write what you did, what you expected
and what happened.

## Check a download

With each installer comes a file that ends in `.sha256`. With it you can check that the download is complete.
Put both files in the same folder and run:

```powershell
# Windows (PowerShell): prints True if the file is right
(Get-FileHash .\Taktloft_…_x64-setup.exe).Hash -eq (Get-Content .\Taktloft_…_x64-setup.exe.sha256).Split(' ')[0]
```

```sh
# Linux: prints OK if the file is right
sha256sum -c Taktloft_…_amd64.deb.sha256
```
