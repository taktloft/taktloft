<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# taktloft-desktop

The desktop app as it stands after spike S2 (plan §17,
[ADR 0004](../../docs/adr/0004-layout-and-rendering.md)): a Tauri 2 window with the UI from
[`ui/`](../../ui/README.md) and the engine (`crates/engine`) in the same process. It shows
one song in the horizontal view; click a note, type a fret number, undo, zoom, switch between
light and dark, play it with the bundled SoundFont. Not a product yet: no open dialog, no saving.

## Building

The app embeds the built UI, so that comes first; the build script at the top of the
repository does it, and puts the sounds (below) next to the app:

```sh
./build.sh desktop        # Windows: .\build.ps1 desktop
```

By hand: `cd ui && npm ci && npm run build && cd ..`, then
`cargo build --release -p taktloft-desktop`.

Linux needs WebKitGTK and GTK 3 development packages (Debian, Ubuntu, Kali:
`libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev`, plus `libasound2-dev
libdbus-1-dev` for the workspace's audio engine). Windows needs the MSVC build tools and the WebView2 runtime, which comes with
Windows 10 and 11.

## Programs to try, from CI

Every pull request's CI run (`.github/workflows/ci.yml`) builds the app without an installer,
so a change can be tried without building it (#584). CI comments the links on the pull
request (#638); they are also on the run's page, under **Artifacts**:

- `taktloft-windows-exe`: a folder with `taktloft-desktop.exe`, the sounds and the licences.
  Unpack all of it and start the exe; the sounds must stay in `sounds/` next to it. Not signed:
  Windows asks once ("More info", "Run anyway"). A `README.txt` in the folder says the same
  and names the commit.
- `taktloft-linux-appimage`: `chmod +x` it and start it.

They are kept for 14 days. `scripts/stage-portable.mjs` puts the folder together from the
program and the resources of `tauri.bundle.json`. Started by hand (Actions → CI → Run
workflow), the CI run also builds `windows-test-tools` (the app with `layoutbench`, `docbench`,
`gpstat` and `tonecheck`) and `audiocheck`, for the Windows test session.

## Installers

Publishing a release in GitHub's web interface (a pre-release too) starts the Release workflow
(`.github/workflows/release.yml`, #585). It builds the Windows setup program (NSIS) and the
Linux `.deb` and AppImage, with the SoundFont, from the release's tag with the same build
script, and attaches them, each with a `.sha256` file, to the release. The tag is the version:
`v1.2.3` builds version 1.2.3, and a tag that isn't a version number fails the run at once.
Run by hand (Actions → Release → Run workflow), it only keeps the installers as the artifacts
`taktloft-windows` and `taktloft-linux`. They aren't code-signed yet (#251). Locally:

```sh
./build.sh installer      # Linux: .deb and AppImage; --bundles deb for one
.\build.ps1 installer     # Windows: the NSIS setup program
```

The script builds the UI, runs `scripts/fetch-sounds.sh` (on Windows in Git Bash) and then the
Tauri CLI; `--version 1.2.3` sets the installers' version, `--no-kit` leaves out the kit.
(Without the script: build the UI, then `npm ci && npm run installers -- --bundles nsis` here.)

`scripts/fetch-sounds.sh` which downloads MuseScore General
(~38 MB) into `sounds/` (git-ignored, never committed) and checks its pinned SHA-256; pass a
local copy as its argument to skip the download. It also fetches the drum kit
`Taktloft_Rock_Kit.zip` (~16 MB, built by `tools/kitbuild`, ADR 0006) from the release asset
named in the script with `gh` (logged in, or with `GH_TOKEN`; any token reads this public repository), or copies the file
named in `TAKTLOFT_KIT_SOURCE`, and checks its pinned SHA-256; `--no-kit` skips it. Then it runs the Tauri CLI with
`tauri.bundle.json` merged into `tauri.conf.json`. The bundle settings live in that extra file
so that a plain `cargo build` doesn't need the SoundFont: `tauri-build` refuses to build when a
listed resource is missing. The installers carry, as resources, `sounds/MuseScore_General.sf3`,
its licence file (`licenses/MuseScore_General_License.md`, which its MIT licence requires to
travel with it), `sounds/Taktloft_Rock_Kit.zip` and `licenses/` with `NOTICES.md`, the GPL, the
CC BY 4.0 text (the kit's licence, with the attribution in `NOTICES.md`) and the fonts' OFL
texts.

The `.deb` registers `.tlft` files: `linux/taktloft-mime.xml` (installed into
`/usr/share/mime/packages/`) tells the desktop that `*.tlft` is `application/x-taktloft`, and
`linux/taktloft.desktop` (Tauri's template plus `%f`) passes the double-clicked file to the app.
dpkg's triggers update the MIME and desktop databases. Check after installing:
`xdg-mime query filetype song.tlft` and `xdg-open song.tlft`.

The setup program downloads nothing (#583; it offered Surge XT with a box on the welcome
page and a download at the end of the installation until then, #383, #510). Until the Surge
team has said whether that is fine with them, `windows/installer-hooks.nsh` (Tauri's
`installerHooks`) has only the uninstaller's part: a page before Tauri's confirmation page
(#518) that lists what Taktloft installed (`--list-instruments`) with the option "Also remove
the plugins Taktloft downloaded" (off) and a list to select each one; `NSIS_HOOK_PREUNINSTALL`
then runs `--remove-instrument` for the selected ones. No page for silent, `/P` and `/UPDATE`
uninstalls. A Surge XT that an earlier setup program installed stays through updates and
reinstalls. The app downloads Surge XT only when the user asks (instrument picker, song that
needs it, settings), from the Surge team's release, pinned by size and SHA-256
(`crates/downloads`); `downloads::OFFER_AT_START` says which packages it also asks about at
its start (none). The commands below stay for the installer to use again.

## Updates

The installed app updates itself from the releases (#252, [ADR 0011](../../docs/adr/0011-in-app-updates.md);
the UI is `ui/src/updates.tsx`): `src/releases.rs` picks the newest release of the user's channel
from GitHub's list (a tag `v1.2.3` is official, `v1.2.3-rc.1` a pre-release; the pre-release channel
is a setting), `src/updates.rs` uses `tauri-plugin-updater` to read that release's `latest.json`,
download the installer for the running bundle (NSIS, AppImage or `.deb`), check its signature
against `plugins.updater.pubkey` in `tauri.conf.json`, install it and restart. Only a release
build does it: not a build from source or from CI (version `0.0.0`), not a program that isn't one
of our bundles, not a build without the key.

**Once, as the owner**, before the first release that can be updated from:
`scripts/setup-updater-key.sh` makes the key pair, stores the private key as the repository secret
`TAURI_SIGNING_PRIVATE_KEY` and writes the public key into `tauri.conf.json`; commit that in a pull
request, and keep a copy of the private key file (GitHub never shows a secret again, and without
the key no installed app can be updated). The Release workflow's `updates` job then signs the
installers and attaches `latest.json` (`scripts/update-manifest.mjs`), last, to every release it
publishes. Without the secret a release is made as before and just isn't offered as an update.
A debug build can read another list of releases from `TAKTLOFT_UPDATE_RELEASES_URL`; the browser
tests go through the UI against `tools/devserver --fake-updates` (`ui/scripts/updates.mjs`).

Why NSIS and not MSI: NSIS installs per user without administrator rights, builds without
the WiX toolset and can install WebView2 when it's missing; MSI mainly helps company-wide
deployment, which nobody needs yet. Linux: the `.deb` for Debian and Ubuntu, the AppImage
for everything else.

Where the app looks for the SoundFont (`player::find_soundfont`): `--soundfont`, then
`$TAKTLOFT_SOUNDFONT`, then `sounds/` next to the program (that's where the Windows installer
puts it), then `sounds/` in Tauri's resource folder (`/usr/lib/Taktloft` from the `.deb`,
inside the AppImage), then `sounds/` in the working directory. The drum kit
(`player::find_kit`) is found the same way: `--kit`, `$TAKTLOFT_KIT`, then
`sounds/Taktloft_Rock_Kit.zip`. `--check-sounds` loads both and fails if one is missing.

## Running

```sh
taktloft-desktop [FILE] [--soundfont FILE] [--kit FILE] [--bench-keys N] [--bench-ipc] [--keyboard-test]
                 [--report FILE] [--check-sounds] [--test-inserts PLUGINS] [--plugin-dir DIR]
taktloft-desktop --fetch-instrument ID | --remove-instrument ID | --decline-instrument ID | --list-instruments FILE [--plugin-dir DIR]
```

| Option | What it does |
|---|---|
| `FILE` | A Taktloft song (`.tlft`), a Guitar Pro 3–8 file (`.gp3`, `.gp4`, `.gp5`, `.gpx`, `.gp`), a TuxGuitar (`.tg`), MIDI (`.mid`), MuseScore (`.mscz`) or MusicXML file (`.musicxml`, `.mxl`). Without one, the demo song (`crates/engine/src/demo.rs`) |
| `--bench-keys N` | After the first page and once every column has arrived, types N fret numbers into the notes in view through the UI's key handler, prints the latencies and quits |
| `--bench-ipc` | Times IPC round trips with answers of different sizes, prints them (and quits unless `--bench-keys` follows) |
| `--keyboard-test` | Puts the cursor on the first note and prints every key you press: what the keyboard layout made of it (`key`, `code`, modifiers), which action it triggered, and the fret afterwards |
| `--report FILE` | Appends every printed line to FILE too. On Windows the release app has no console, so use this |
| `--soundfont FILE` | Plays with this SoundFont instead of the bundled one |
| `--kit FILE` | Loads this drum kit (a zip, .sfz or folder) instead of the bundled `Taktloft_Rock_Kit.zip` |
| `--check-sounds` | Loads the SoundFont and the drum kit without opening a window, prints which files and how long loading took, and quits (exit code 1 if either is not usable) |
| `--plugin-dir DIR` | The folder where free instruments are downloaded, which is always scanned (default: the user's standard plugin folder, `~/.clap` or `%LOCALAPPDATA%\Programs\Common\CLAP`, which other music programs scan too). An install in Taktloft's old own folder (`plugins` in the app's data folder, before #510) is moved into it without downloading |
| `--fetch-instrument ID` | Downloads a free instrument (`surge-xt`) into the plugin folder with its progress, checks its size and SHA-256, and quits (exit code 1 on failure, with the reason). Does nothing if that version is installed, and moves an install out of the old own folder instead of downloading it. Exit code 2: installed, but another copy of the plugin is on the computer, which is left as it is (the warning is printed). Deletes the cached plugin list so the next start scans again. No installer runs it for now (#583) |
| `--remove-instrument ID` | Removes a downloaded instrument, and quits |
| `--list-instruments FILE` | Lists what Taktloft installed (the plugin folders' marker files say so; a plugin the user installed is never listed): two lines per plugin, its id and a description, written to FILE as UTF-16, or `id`, a tab and the description on stdout for `-`. The Windows uninstaller runs it (#518) |
| `--decline-instrument ID` | Remembers "Don't ask again" for it (what the installer's unticked box did, until #583), and quits |
| `--test-inserts PLUGINS` | For load tests: puts this plugin chain (comma-separated, part of each name, `clap:` or `vst3:` first where both exist, e.g. `"ProEQ,clap:DragonflyRoomReverb"`) on every track of the song opened at start. Skipped when the song already has inserts (they are saved like any others, so use a copy of the song) |

Every run prints when the song was opened and when the first page was drawn, counted from
the process start. Every play prints `play → first sound … ms`: from the moment the play
command reaches the app until the first block of music is heard, which is the start of the
audio callback that renders it plus the output latency the driver reports (the line says
when the driver reports none). It also says whether the SoundFont was still loading, because
a play waits for it (plan §16). The UI's part (key press to command, under a millisecond)
isn't included. The line then splits the time: copying the score, waiting for the player
(an opening song holds it while it restores its plugins, and that waits for the SoundFont),
waiting for the SoundFont, compiling the score, and, when the graph is built anew (a play
before playback was prepared, or after an edit changed the instruments), opening the device,
building the instruments and starting the stream; then the sequences and the first block
(from the cue until it is heard). Once the SoundFont has loaded, the app also prints
`SoundFont loaded in … ms` with the moment it was done.

After a song opens, the app prepares playback in the background, once the SoundFont has
loaded: it builds the instruments and the mixer and starts the device's stream, paused, and
prints `playback prepared in … ms`. So the first play only compiles and cues the music.

When the music is paused or has ended, the app prints `audio while playing: …`: how long it
played, the device's buffer size, the average load (time in the audio callback ÷ audio
time), how many callbacks fell into each load range, `overrun` (callbacks that took longer
than their buffer lasts: the audio would have dropped out without the driver's own
buffering), late callbacks, and the xruns and errors the driver reported. Keys: arrows move the cursor (Ctrl+arrows by bar), digits enter a fret
(two digits within 0.6 s make one number), Delete removes the note, Ctrl+Z undoes, Ctrl+Y or
Ctrl+Shift+Z redoes, Ctrl++ / Ctrl+- / Ctrl+0 zoom; the mouse wheel scrolls (Shift: up and
down, Ctrl: zoom).

What the numbers mean:

| Field | Meaning |
|---|---|
| `response` | key event → the engine's answer has arrived in the UI (includes the IPC round trip) |
| `draw` | the UI's own part: decoding, uploading to the GPU, drawing |
| `drawn` | key event → the frame with the change is drawn: **the number for the 8 ms budget** |
| `frame` | key event → the next animation frame: adds waiting for the screen's refresh |
| `engineMicros` | the engine's time for the edit, in microseconds |

## Windows test session (exit criterion of S2)

Step by step, together with the other spikes' Windows checks:
[`docs/windows-test-session.md`](../../docs/windows-test-session.md), part 2.
