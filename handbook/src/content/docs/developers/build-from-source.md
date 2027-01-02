---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Build from source
description: Build Taktloft and its installers from the source code, with the sounds.
sidebar:
  order: 2
---

To use Taktloft, [install it](/getting-started/install/). Build it yourself to work on its code.

## What you need

- **[Rust](https://rustup.rs/)**, installed with rustup. It gets the right version by itself (`rust-toolchain.toml`).
- **[Node.js](https://nodejs.org/)** 22.12 or newer, with npm. To build the handbook, you need 22.23.4 or newer.
- **On Windows:** the C++ build tools of Visual Studio, which the installer of Rust offers. Also install Git for Windows. The
  script uses its Git Bash to download the sounds.
- **On Linux:** development packages. On Debian and Ubuntu, run:

  ```sh
  sudo apt install libasound2-dev libdbus-1-dev libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev
  ```

## Build the app

In the folder with the source code, run:

```sh
./build.sh desktop          # Linux
.\build.ps1 desktop         # Windows (PowerShell)
```

This builds the interface, downloads the sounds and builds the app. The app is `target/release/taktloft-desktop`, on Windows
`taktloft-desktop.exe`. Its sounds are in `target/release/sounds/`.

If Windows doesn't run the script, use `powershell -ExecutionPolicy Bypass -File build.ps1 desktop`.

For all targets and options, run `./build.sh --help`.

## Sounds

The script downloads the SoundFont (38 MB) and the drum kit (16 MB) once and keeps them in `apps/desktop/sounds/`. With
`--no-kit`, it leaves out the drum kit.

If a download doesn't work, get the files yourself:

- **SoundFont:** download `MuseScore_General.sf3` from
  [MuseScore's server](https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/). Put it into a folder `sounds` next
  to the app.
- **Drum kit:** download *MuldjordKit3* from
  [DrumGizmo.org](https://drumgizmo.org/wiki/doku.php?id=kits:muldjordkit) and build the kit:

  ```sh
  cargo run --release -p kitbuild -- --zip MuldjordKit3.zip --out Taktloft_Rock_Kit.zip
  ```

  Then set `TAKTLOFT_KIT_SOURCE` to the path of the new file and run the build script.

### Use other sounds

Start the app with an option, or set a variable:

| Sound | Option | Environment variable |
|---|---|---|
| SoundFont | `--soundfont path/to/file.sf3` | `TAKTLOFT_SOUNDFONT` |
| Drum kit | `--kit path/to/kit.zip` | `TAKTLOFT_KIT` |

To see which sounds the app finds, run `taktloft-desktop --check-sounds`. On Windows, add `--report sounds.txt` and open that
file.

## Installers

```sh
./build.sh installer        # Linux: .deb and AppImage
.\build.ps1 installer       # Windows: setup program
```

The installers are in `target/release/bundle/`. For more, see `apps/desktop/README.md`. An app that you built yourself doesn't
look for [updates](/getting-started/install/#update-taktloft).

## Checks

```sh
./build.sh check            # Linux
.\build.ps1 check           # Windows
```

This runs the same checks as CI on a pull request. To run only some, name them, such as `./build.sh clippy test`. If a step
fails, its full output is in `target/check/<step>.log`.

### Browser tests

The browser tests start the interface in Chromium or Chrome. `tools/devserver` runs the engine for them. To run a few tests,
name them:

```sh
cd ui
node scripts/uitests.mjs keyboard panels
```

Unit tests of the interface are in `ui/src/**/*.test.ts`. Run them with `npm run unit` in `ui/`.

### Lint baselines

Some lints are stricter than the older code. `lint-baseline.json` and `ui/lint-baseline.json` count the older uses in each file,
and these counts may only go down. If you remove some uses, lower the count:

```sh
cargo run -q -p lintcheck -- --update-baseline              # Rust
cd ui && node scripts/typecheck.mjs --update-baseline       # TypeScript
```

The lints are:

- **Rust:** `unwrap_used`, `expect_used`, `dbg_macro` and `todo`, but not in tests and `tools/`. In `crates/io-*`, also
  `indexing_slicing`.
- **TypeScript:** `noUncheckedIndexedAccess`, and promises that nobody awaits.

If a panic is right, say why: `#[expect(clippy::unwrap_used, reason = "...")]`.

### Mutation tests

CI puts small bugs into the code you changed, one at a time, and runs the tests. If the tests still pass, the job fails, because
a test is missing. This covers `model`, `timing`, `playback`, `io-gp` and `document`.

To run it yourself, install `cargo-mutants` and run `node scripts/mutants.mjs`. `CONTRIBUTING.md` says what to do with a bug that
no test finds.

### Golden drawings

A test draws some small songs as SVG and compares them with the files in `crates/engine/tests/golden/`. If your change moves
something in the score, the test fails:

1. Open the new drawing in `target/golden/` and the old one in a browser, and compare them.
2. If the new one is right, update the files:

   ```sh
   TAKTLOFT_UPDATE_GOLDEN=1 cargo test -p engine --test golden                    # Linux
   $env:TAKTLOFT_UPDATE_GOLDEN=1; cargo test -p engine --test golden              # Windows
   ```

3. In PowerShell, remove the variable again: `Remove-Item Env:TAKTLOFT_UPDATE_GOLDEN`.
4. Commit the files with your change.

For a new kind of notation, add a drawing to `CASES` in `crates/engine/tests/golden.rs`.

## Performance

If your change could make something slower, compare it with `main`:

```sh
node scripts/perf.mjs
```

This measures both versions in turns on your computer: opening a song, layout, typing, pasting, saving and the time to the first
sound. To compare with another commit, add `--base <commit>`. You can also start the workflow *CI* by hand on your branch.

Every night, CI does the same on `main`. More than 15 % slower is a warning, more than 25 % fails.

It doesn't measure the window itself. For the time from a key press to the screen, use `ui/scripts/measure.mjs`.
