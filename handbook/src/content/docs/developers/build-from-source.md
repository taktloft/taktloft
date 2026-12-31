---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Build from source
description: Build Taktloft and its installers from the source code, with the sounds.
sidebar:
  order: 2
---

To use Taktloft, [install it](/getting-started/install/). Build it yourself to work on its code.

## Build the app

```sh
./build.sh desktop          # Linux
.\build.ps1 desktop         # Windows (PowerShell)
```

Run it in the folder with Taktloft's source code. The script builds the user interface,
downloads the SoundFont and the drum kit if they are missing, then builds the app:
`target/release/taktloft-desktop` (`taktloft-desktop.exe` on Windows), with its sounds in
`target/release/sounds/`.

`./build.sh --help` lists the other targets, for example `installer` and `handbook`, and the
options. If Windows refuses to run the script, start it with
`powershell -ExecutionPolicy Bypass -File build.ps1 desktop`.

## What you need

- [Rust](https://rustup.rs/), installed with rustup: it fetches the version the project uses
  (`rust-toolchain.toml`) by itself.
- [Node.js](https://nodejs.org/) 22.12 or newer, with npm.
- **Windows:** the C++ build tools of Visual Studio (Rust's installer offers them), and Git for
  Windows, whose Git Bash fetches the sounds.
- **Linux:** the development packages for ALSA, D-Bus, WebKitGTK and GTK 3. On Debian and
  Ubuntu:

  ```sh
  sudo apt install libasound2-dev libdbus-1-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev
  ```

## Sounds

The script downloads the SoundFont (about 38 MB) from MuseScore's server and the drum kit
(about 16 MB) from the project's releases with the GitHub CLI `gh`, checks both, and keeps them
in `apps/desktop/sounds/` for the next builds.

- **Without `gh`:** download *MuldjordKit3* from
  [DrumGizmo.org](https://drumgizmo.org/wiki/doku.php?id=kits:muldjordkit), build the kit with
  `cargo run --release -p kitbuild -- --zip MuldjordKit3.zip --out Taktloft_Rock_Kit.zip` and
  set `TAKTLOFT_KIT_SOURCE` to the result before running the build script. `--no-kit` skips the
  kit; the app then runs without it.
- **The SoundFont by hand:** download `MuseScore_General.sf3` from
  [MuseScore's download server](https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/)
  and put it into a folder `sounds` next to the app.

## Run with other sounds

| Sound | Option | Environment variable |
|---|---|---|
| SoundFont | `--soundfont path/to/file.sf3` | `TAKTLOFT_SOUNDFONT` |
| Drum kit | `--kit path/to/kit.zip` | `TAKTLOFT_KIT` |

Without either, Taktloft looks in the folder `sounds` next to the program.
`taktloft-desktop --check-sounds` prints which SoundFont and kit it uses, whether they load and
how long that takes, then quits (on Windows, add `--report sounds.txt` and read that file).

## Installers

`./build.sh installer` (Linux: `.deb` and AppImage) or `.\build.ps1 installer` (Windows: setup
program) builds installers with the app and its sounds, in `target/release/bundle/`. More in
`apps/desktop/README.md`.

A build from source doesn't update itself; [updates](/getting-started/install/#update-taktloft)
are for the installed app.

## Checks and browser tests

`./build.sh check` runs the checks that CI runs on every pull request: formatting, clippy,
tests, the handbook's generated pages, licences and the browser tests. The browser tests run
the user interface in a browser against `tools/devserver`, which serves the engine over HTTP;
see `tools/devserver/README.md`.

Some checks are stricter than the code that was there before them: clippy's `unwrap_used`,
`expect_used`, `dbg_macro` and `todo` outside tests and `tools/` (and `indexing_slicing` in the
file readers, `crates/io-*`), and in `ui/` TypeScript's `noUncheckedIndexedAccess` and oxlint's
rules against promises nobody awaits. The older uses are counted per file in
`lint-baseline.json` and `ui/lint-baseline.json`, and a count may only shrink. When you remove
some, the check asks you to lower the count: `cargo run -q -p lintcheck -- --update-baseline`,
or `node scripts/typecheck.mjs --update-baseline` in `ui/`. Where a panic is right, say why:
`#[expect(clippy::unwrap_used, reason = "...")]`. Unit tests of the interface's logic are
`ui/src/**/*.test.ts` (Vitest, `npm run unit` in `ui/`).

CI also runs mutation testing on the code a pull request changes in `model`, `timing`,
`playback`, `io-gp` and `document`: it changes that code one small bug at a time and fails
when the tests still pass. On a pull request it stops after 15 minutes; the nightly run tests
every mutant. `node scripts/mutants.mjs` runs it locally (it needs
`cargo-mutants`); `CONTRIBUTING.md` says what to do with a survivor.

## Golden drawings

A test draws the small test song and some small Guitar Pro files as SVG and compares them with the
files in `crates/engine/tests/golden/`. When a change moves something in the score, the test
fails and puts the new drawings into `target/golden/`: open both in a browser to compare. If
the new ones are right, update the files and commit them with the change, so the review shows
the difference:

```sh
TAKTLOFT_UPDATE_GOLDEN=1 cargo test -p engine --test golden                    # Linux
$env:TAKTLOFT_UPDATE_GOLDEN=1; cargo test -p engine --test golden              # PowerShell
```

(In PowerShell, `Remove-Item Env:TAKTLOFT_UPDATE_GOLDEN` afterwards.) A new kind of notation
gets a drawing of its own: a line in `CASES` in `crates/engine/tests/golden.rs`.

## Performance

Every night CI measures `main` against the version it measured last, when the engine has
changed, both on the same machine in turns: importing and opening a song, layout, a thousand keystrokes of two kinds,
pasting, saving, and playing up to the first sound, on two generated songs (about 25,000 and
200,000 notes). More than 25 % slower fails, more than
15 % is a warning; `scripts/perf.mjs` explains how it tells a slowdown from noise. The table is in the run's
summary, all times are in its artifact `performance`.

Pull requests don't wait for it. If yours could make something slower, start the workflow *CI* by
hand on its branch, which compares it with `main`, or measure it yourself:
`node scripts/perf.mjs` does the same on your machine, against `origin/main` or another commit
(`--base`). `cargo run --release -p perfbench -- --song monster` measures the code as it is.
Drawing in the window, starting the app and the audio device are not part of it:
`ui/scripts/measure.mjs` times the keystrokes up to the screen.
