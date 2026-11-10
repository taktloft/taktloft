<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# audiocheck

Developer tool from spike S3 (plan §17, [ADR 0002](../../docs/adr/0002-audio-and-plugins.md)):
lists audio devices, loads SoundFonts, finds and loads CLAP and VST3 plugins, plays an
instrument with effects through the audio engine and reports the load. Not part of the app.

```sh
cargo build --release -p audiocheck
./target/release/audiocheck devices
./target/release/audiocheck soundfont MuseScore_General.sf3
./target/release/audiocheck scan --load
./target/release/audiocheck play --soundfont MuseScore_General.sf3 --buffer 128
./target/release/audiocheck play --instrument "clap:Surge XT" --effect "Dragonfly Room Reverb" --editor --seconds 300
./target/release/audiocheck play --soundfont MuseScore_General.sf3 --song song.gp --offline --wav out.wav
```

On Linux, building needs the ALSA development package (`libasound2-dev` on Debian/Ubuntu/Kali,
`alsa-lib-devel` on Fedora).

## `devices`

The output devices of every audio host cpal offers (ALSA, JACK, WASAPI, ASIO …), the default
marked with `*`, with the default format and the buffer sizes the driver allows.

## `soundfont FILE [--presets]`

Loads an SF2 or SF3 file as `play` would and reports the time it took. An SF3 is converted to
SF2 in memory first (its Vorbis samples decoded on all cores); the line "loops out of range"
must be 0. `--presets` lists bank:program and name.

## `scan [--path DIR]… [--load [--editor]]`

Finds plugins in the standard folders (CLAP: `CLAP_PATH`, `~/.clap`, `/usr/lib/clap`; on
Windows `%COMMONPROGRAMFILES%\CLAP`; VST3 likewise) and in each `--path` (a folder or a
`.clap`/`.vst3` file). Finding a plugin already loads its library.

With `--load`, each plugin is also instantiated and activated at 48 kHz, processes one second of
audio on a separate thread (a chord for instruments, clicks for effects) and is unloaded. The
line shows the audio ports, latency and output peak ("silent" for an instrument means it
didn't play). `--editor` opens each editor for two seconds.

**This is the check for test set B (plan §12.6):** run it on the machine where the band's
plugins are installed and send the output.

## `play`

Builds tracks (instrument → effects), plays them and reports the callback statistics once a
second and at the end.

| Option | |
|---|---|
| `--soundfont F` or `--instrument NAME` | the instrument; `NAME` is part of a plugin name, optionally `clap:` or `vst3:` first |
| `--effect NAME` | an insert effect (repeatable, in order) |
| `--path DIR` | extra plugin folder (repeatable) |
| `--song F.gp [--track N]…` | play tracks of a score instead of the test riff (bars in order, no repeats, first tempo map without ramps) |
| `--program N` | General MIDI program of the riff's melody on a SoundFont |
| `--copies N` | load everything N times, to find the CPU limit |
| `--buffer N` | requested buffer (frames); drivers may ignore it, see below |
| `--host`, `--device`, `--rate` | audio host (e.g. `ASIO`), part of a device name, sample rate |
| `--editor` | open the plugins' editors; play until they're closed or `--seconds` pass |
| `--offline [--wav F]` | render as fast as possible on a separate thread, report block times and which blocks went over budget, optionally write a WAV |

What the numbers mean:

- **load**: time spent in the callback ÷ duration of the audio it produced. "Highest single
  callback" ≥ 100 % is an overrun: that callback took longer than its buffer lasts.
- **late**: a callback came more than 1.5 buffer durations after the previous one. Many late
  callbacks with low load mean the driver or OS delays us, not our processing.
- **xruns**: under- or overruns the driver reported. These are audible clicks.
- **allocations on the audio thread**: must be 0 after the first second (plan §12.1). Counted
  for our code and every plugin.
- **blocks over budget** (offline): listed by number. Block #0 is usually the plugins' first
  process call and harmless; a block that recurs at a fixed interval is a plugin's periodic
  work (Dragonfly Reverb: every 32,768 frames).

### Buffer size per platform

- **Windows, WASAPI** (default): cpal uses shared mode, where the callback size is the Windows
  audio engine's period (usually 10 ms = 480 frames) whatever `--buffer` says. For 128 frames
  use **ASIO**: the `audiocheck-windows-asio` CI artifact, `--host ASIO`, and an ASIO driver
  (the audio interface's own, or ASIO4ALL/FlexASIO).
- **Linux, PipeWire**: ALSA clients get xruns below PipeWire's quantum. Check it with
  `pw-metadata -n settings`; for a test, `pw-metadata -n settings 0 clock.force-quantum 128`
  (reset with `0`).

## Windows test session (exit criterion of S3)

1. Download `audiocheck-windows` and `audiocheck-windows-asio` from the latest CI run on `main`
   and MuseScore General (`MuseScore_General.sf3` from
   `https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/`).
2. Install test set A: Neural Amp Modeler, Surge XT, Airwindows Consolidated, Dragonfly
   Reverb.
3. `audiocheck devices` and `audiocheck scan --load --editor`.
4. `audiocheck play --host ASIO --buffer 128 --soundfont MuseScore_General.sf3 --seconds 60`
5. `audiocheck play --host ASIO --buffer 128 --instrument "clap:Surge XT" --effect "Neural Amp Modeler" --effect "Dragonfly Room Reverb" --editor --seconds 300`,
   play with the editors open, then the same with `vst3:Surge XT`.
6. Raise `--copies` until overruns appear; note the number.
7. The same `scan --load --editor` with the band's plugins (set B).

Send the output of each step; the results go into ADR 0002.
