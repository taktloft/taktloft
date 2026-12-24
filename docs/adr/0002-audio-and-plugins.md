<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0002: Audio output and plugin hosting (spike S3)

- **Status:** accepted for the stack, 2026-11-10. On Linux, test set A passed with real plugins
  the same day; on Windows (2026-11-13) audio runs at 128 frames through ASIO, set A plays and
  all 38 installed plugins including set B load with their editors (see "Exit criteria").
- **Spike:** S3 (plan §17)
- **Code:** `crates/audio`, `crates/synth`, `crates/plugins`, `tools/audiocheck`
  ([README](../../tools/audiocheck/README.md))

## Context

S3 retires the biggest technical risk of the plan (§20): hosting VST3 from Rust, which was
considered immature. Exit criteria (§17): stable at 128 samples on Windows; test set A plays;
test set B loads (§12.6). It also has to show that the engine shape of §10.3 and §12.1 (the
audio callback is the clock; nothing allocates, locks or waits on the audio thread) works with
real instruments.

Facts used here, with sources: [`knowledge/plugin-hosting.md`](../../knowledge/plugin-hosting.md),
[`knowledge/audio-devices-and-latency.md`](../../knowledge/audio-devices-and-latency.md),
[`knowledge/soundfont-sf3.md`](../../knowledge/soundfont-sf3.md),
[`knowledge/rust-crates.md`](../../knowledge/rust-crates.md).

## Decisions

1. **Audio I/O: cpal 0.18** (Apache-2.0). On Linux it always links ALSA, so building needs the
   ALSA development package (CI installs `libasound2-dev`). On Windows cpal only uses WASAPI
   **shared mode**, whose callback size is the audio engine's period (typically 10 ms), so
   **128 frames on Windows means ASIO**: cpal's `asio` feature, exposed as `audio/asio` and
   `audiocheck/asio`. Its build downloads Steinberg's ASIO SDK (GPLv3 option since 2025) and
   needs LLVM. For lower latency than 10 ms without an ASIO driver, `crates/audio` has its own
   WASAPI exclusive backend (`exclusive.rs`, through the `wasapi` crate, #203); cpal doesn't
   offer one.
2. **Engine shape** (`crates/audio`): the device callback owns the `Graph` (tracks: instrument
   → inserts, summed into a master chain) and advances the transport; each track's `Sequence`
   emits sample-accurate events for the callback's window. The main thread talks to it through
   wait-free `rtrb` queues. On shutdown the graph travels back to the main thread, so plugins
   are deactivated there. Device buffers are split into blocks of at most 1024 frames
   (`MAX_BLOCK`). Statistics are atomics; a counting global allocator checks the
   no-allocation rule for our code and for every plugin.
3. **SoundFonts: `rustysynth`** (MIT, pure Rust) **plus our own SF3 → SF2 conversion** with
   `lewton` (Vorbis). rustysynth rejects SF3, and MuseScore General ships as SF3. Not chosen:
   `oxisynth` (FluidSynth port, LGPL-2.1, reads SF3): a heavier dependency for the same job.
   rustysynth's render path didn't allocate in any run.
4. **CLAP: `clack-host` 0.2 + `clack-extensions` 0.2** (MIT OR Apache-2.0), now released on
   crates.io, so no git dependency. The host implements log, GUI, timer, POSIX fd, params,
   latency, audio and note ports, state and thread check.
5. **VST3: pure Rust on the `vst3` 0.3 bindings** (coupler-rs, MIT OR Apache-2.0), not a C++
   shim around the SDK's hosting helpers. The bindings are generated from the SDK headers and
   shipped pre-generated: no SDK checkout, no C++ toolchain, no bindgen. Our side is the
   module loader, the call sequence, and the host COM objects (`IHostApplication`,
   `IComponentHandler`, `IPlugFrame`, the Linux `IRunLoop`, `IMessage`/`IAttributeList`,
   `IBStream`, `IEventList`, `IParameterChanges`), about 1,300 lines in
   `crates/plugins/src/vst3/`. It runs JUCE-based (Surge XT), DPF-based (Dragonfly) and
   Airwindows' plugins with their editors; the C++ shim stays the fallback should a plugin
   from set B need something we can't do on this side.
6. **Editors in their own top-level windows**: X11 (`x11rb`, pure Rust) on Linux, Win32
   (`windows-sys`) on Windows; the plugin embeds its editor into ours. On Linux one `poll()`
   loop on the main thread serves the X connection, CLAP's POSIX fds and timers and the VST3
   run loop. Plugin editors on Linux are X11; under Wayland they need XWayland.
7. **Threads**: a plugin is loaded on, and owned by, the main thread; its processor moves to
   the audio thread. Offline rendering and `scan --load` also process on a separate thread, so
   plugins that check their thread see what they expect.
8. **Out of S3**: the SFZ player with a CC0 kit (listed in set A) moves to M5/S4: it is not a
   hosting risk. Also not done: out-of-process hosting and scanning (§3.9), delay
   compensation, automation, plugin state saving, multi-output routing (aux buses get buffers,
   their output is discarded), HiDPI scaling of editors, macOS.

## Results

Measured on 2026-11-10 on the machine of ADR 0001 (KVM VM, 4 vCPUs of a Ryzen 7 3800X,
Kali Linux, rustc 1.99.1, release build), audio through PipeWire 1.6.9's ALSA bridge on an
emulated AC97 card. Load = processing time ÷ duration of the audio produced.

| Check | Result |
|---|---|
| MuseScore General SF3 (39.9 MB) → SF2 in memory | 1,246 Vorbis samples, 107.7 M frames (215 MB as 16-bit), **1.9 s** on 4 threads; all loop points inside their samples |
| Test riff, SoundFont, offline, 128-frame blocks | 241× real time, worst block 4.7 % |
| Benchmark song, all 7 tracks on the SoundFont, offline, 128-frame blocks | 29× real time; median 3.3 %, p99 6.9 %, worst 30.4 % |
| 8 × (SoundFont + VST3 gain insert), offline, 128-frame blocks | median 5.6 %, p99 10.1 %, worst 22.3 % |
| Live, 128 frames, PipeWire at its configured quantum (1024) | ~47 xruns/s at 0.8 % load: the ALSA bridge, not our processing |
| Live, 1024 or 2048 frames | 0 xruns |
| Live, 128 frames, PipeWire quantum forced to 128 | 0 xruns in 4 s (18 late callbacks: no real-time priority in the VM) |
| Allocations on the audio thread, all runs above | **0** |
| Scan of Surge XT, Airwindows Consolidated, Dragonfly Reverb (Linux builds) | 14 plugins (7 CLAP, 7 VST3) in 238 ms: libraries load, factories list them |
| VST3 test plugin (the `vst3` crate's gain example, separate controller) | loads, processes at unity gain, works as an insert live and offline, unloads |
| Windows | compiles; clippy clean for `x86_64-pc-windows-msvc`; not run |

**Test set A with real plugins (Linux builds, same machine, 2026-11-10).** Running them needed
the owner's permission for Claude's session (a local allow rule for `audiocheck`).

| Check | Result |
|---|---|
| `scan --load`: load, process 1 s on a separate thread, unload, all 14 plugins | **14 of 14**; Surge XT −3.1 dBFS on the test chord in both formats; Dragonfly −8.0 dBFS on clicks |
| `scan --load --editor`: each editor opened for 2 s | **14 of 14** attach without errors; screenshots show Surge XT and Dragonfly Room Reverb fully drawn in our X11 windows, as CLAP and as VST3 |
| Live: Surge XT → Dragonfly Room Reverb, editors open, 1024 frames, 15 s | CLAP: 0 xruns, average 3.5 %, highest callback 78.5 %; VST3: 0 xruns, 3.2 %, 40.0 %; **0 allocations** on the audio thread in both |
| Offline, same chain, 128-frame blocks, 32 s | median 2.1 % (CLAP) / 2.2 % (VST3); **only block #0 over budget** (227 % / 209 %: the plugins' first process call); 0 allocations |
| Offline, 8 × that chain (16 instances), 128-frame blocks | median 18–20 %; 24–25 of 6,000 blocks over budget, **every 256th block** (32,768 frames) |
| The same with 8 × Surge XT alone / 8 × (SoundFont + Dragonfly) | Surge: median 6.6 %, nothing over budget after block #0; Dragonfly: median 19 %, the same periodic spikes: Dragonfly does extra work every 32,768 frames, and 8 instances started together line up |
| CLAP vs VST3 audio of the same chain | same pitches (A3 arpeggio over A1 bass), RMS within 0.003, same stereo width; not sample-identical (Surge and Dragonfly randomise drift and modulation) |
| Bug found and fixed | our VST3 teardown released the component before its processor and connection-point interfaces; DPF warned about it. The release order is now explicit |

**Windows (2026-11-13).** The Windows test machine: Windows 11, Ryzen 7 3800X, PreSonus
Studio 24c with its own ASIO driver (Universal Control 3.6.1); the CI release builds of
`audiocheck` (WASAPI) and `audiocheck` with the `asio` feature. Part 3 of the
[Windows test session](../windows-test-session.md).

| Check | Result |
|---|---|
| SoundFont load, 16 threads | 951 ms (1.9 s on the VM's 4 cores); loops out of range 0 |
| WASAPI (shared), all 7 tracks of the benchmark song, 60 s | buffers of 480 frames (WASAPI's own period), average 3.3 %, worst 6.8 %, 0 overruns |
| **ASIO, 128 frames**, the same song, 60 s | average **3.5 %**, worst 18.5 %, **0 overruns, 0 late** |
| ASIO, 128 frames, Surge XT → NAM → Dragonfly Room Reverb, editors open, knobs turned, 3 min (CLAP) / 2.5 min (VST3) | CLAP: average 12.9 %, worst 51 %, 0 overruns; VST3: average 6.6 %, 15 overruns (worst 329 %), 13 late callbacks; no clicks heard in either |
| `scan --load --editor`: every installed plugin | **38 of 38** load, process and open their editor: set A (Surge XT, Airwindows, Dragonfly in both formats, NAM 0.7.13) and every other plugin on the machine, taken as set B (UADx, Melodyne, Amped ML5/Roots, STL Ignite, Revoice Pro, Unfiltered Audio, Studio One's MuseFX) |
| Allocations on the audio thread, every run | **0** |
| Copies of a chain at 128 frames until overruns appear (30 s each) | Surge XT + Dragonfly: **3** without overruns (average 9 %; at 4 copies 12 % average but a buffer at 136 %); Surge XT alone: **10** (average 13 %) |

Findings:

- **Spikes, not average load, set the limit.** Each chain averages about 3 % of a buffer, but
  Dragonfly's work every 32,768 frames (as on Linux) and smaller spikes of Surge XT line up
  across identical instances on one thread: 24 copies average 76 % with buffers at 684 %.
- **ASIO reports no xruns** through cpal: "xruns 0" even at 64 copies and 237 % load, when the
  output ran at less than half speed. Overruns and late callbacks are the only signal; the
  guide and `audiocheck`'s per-second line should say so (to fix: mark lines with overruns).
- **NAM plugin 0.7.13**, the newest release with a Windows build, can't load current
  TONE3000 captures (A2, "unsupported version 0.7.0"); the session used the plugin's
  development build v0.8.0 (`knowledge/plugin-formats-and-free-plugins.md`).
- **Dragonfly Early Reflections' editor** didn't close after its two seconds in `scan
  --editor` (CLAP and VST3); the scan went on only after the window was minimised by hand. The
  other three Dragonfly reverbs close normally. To investigate (editor teardown on Windows).
- With several ASIO drivers registered, `--device` must name the interface's.

## Exit criteria

| Criterion | Status |
|---|---|
| Stable at 128 samples on Windows | **met** (2026-11-13) with ASIO: the benchmark song on the SoundFont and a plugin chain with editors play without overruns or audible clicks; headroom for many plugin chains needs parallel processing (above) |
| Test set A plays | **met**: on Linux, and on Windows including NAM |
| Test set B loads | **met** (2026-11-13) for the plugins installed on the test machine: all 38 load, process and open their editors. Whether the drummer's list has more is open |

## Parallel track processing (M1, 2026-11-16)

`crates/audio/src/pool.rs`: the graph starts worker threads (one fewer than the cores, at
most 7, no more than tracks − 1; `Graph::with_workers` to choose). Each block the audio thread
publishes the block, wakes as many workers as there are tracks beyond one, and claims tracks
itself; tracks are claimed with a compare-and-swap on a word that holds the block number and
the next track, and each renders into its own buffers. The audio thread spins until the last
track is done, then sums them **in track order**, so the output is bit-identical to rendering
on one thread (tested with 0, 3 and 7 workers). Workers mark themselves as audio threads (the
CLAP host's thread check, the allocation counter). Nothing allocates or locks; waking is
`Thread::unpark`.

Measured with `audiocheck play --offline --soundfont MuseScore_General.sf2 --copies N
--buffer 128 --workers W` on the Ryzen 7 3800X (WSL2, 12 threads available), block time as %
of a 128-frame block:

| Tracks | Workers | Median | p99 | Blocks over budget |
|---|---|---|---|---|
| 2 | 0 / 7 | 1.2 / 0.9 % | 1.8 / 2.7 % | 0 / 0 |
| 48 | 0 / 3 / 7 | 33.3 / 10.1 / 8.9 % | 46.3 / 14.0 / 12.0 % | 0 / 0 / 0 |
| 144 | 0 / 7 | 106 / 20.3 % | 147 / 26.3 % | 2,749 / 1 of 3,750 |

The one late block with 7 workers (159 %) is most likely a worker preempted: workers ran at
normal priority. Since then each worker asks for real-time priority when it starts
(`audio_thread_priority` 0.38, MPL-2.0, without D-Bus: MMCSS on Windows, `SCHED_FIFO` on
Linux), and keeps helping at normal priority if that is refused; `Graph::realtime_workers()`
and `audiocheck` report how many got it. Not verifiable on the WSL2 machine: the container
lacks `CAP_SYS_NICE`, so even `chrt` is refused (0 of 7 promoted; the same 144-track run then
had no late block, median 21 %). To check on Windows. Not measured yet:
plugin chains (Surge XT → Dragonfly, whose spikes motivated this) and live output on Windows
with ASIO.

**Linux, 2026-11-28 (#321):** on a stock desktop a normal user has no RLIMIT_RTPRIO, so
`SCHED_FIFO` was refused and nothing ran at real-time priority; the installed app also opened
the device at cpal's default buffer, which PipeWire's ALSA bridge turned into 512 frames. In
the VM, playing the demo song for a minute while scrolling the score gave 221 xruns and 484
callbacks over their buffer (the app's own report on pause). Now:

- On ALSA, with no buffer requested, the engine asks for **1024 frames** (PipeWire's default
  quantum, 21 ms at 48 kHz), within the device's range. A buffer-size preference is #203.
- Linux promotes threads itself (`crates/audio/src/realtime.rs`): `SCHED_FIFO` priority 10,
  else **rtkit** over the system bus (`MakeThreadRealtime`, `SCHED_RR`), with `dbus` 0.9, the
  crate Tauri already links on Linux. rtkit wants RLIMIT_RTTIME at most its `RTTimeUSecMax`
  (200 ms), so we lower it to that, as PipeWire's client library does; a real-time thread that
  runs that long without blocking gets SIGXCPU. `audio_thread_priority` is now used on Windows
  and macOS only: its own rtkit path would lower the soft limit to one buffer (21–50 ms).
- On Linux the promotion happens only when a graph plays on a device (`Engine::start`): the
  main thread promotes the workers by thread id, and a short-lived helper promotes cpal's
  callback thread once the first callback has published its id, so the callback never waits
  on D-Bus. Workers that promoted themselves at start made a test run's busy threads real-time;
  they starved rtkit's watchdog, which demoted every real-time thread on the machine
  (PipeWire's too) and refused new ones for five minutes.
- `Engine::realtime()` and `Engine::realtime_workers()` report the result; `audiocheck`
  prints both, and a refusal shows up as "real-time scheduling refused" in the reported
  errors.
- Same VM, same minute: **5 xruns**, 65 callbacks over their buffer, every audio thread at
  `SCHED_RR` 10. Not zero: some blocks still take longer than 21 ms there (a VM with software
  rendering); a real desktop is still to be checked (owner check #248).

## Plugin inserts (M1, 2026-11-17)

`crates/player/src/inserts.rs` and `catalog.rs`; UI in `ui/src/inserts.tsx`.

- **Threads.** The plugins' "main thread" is a dedicated *plugin host thread* started with the
  first insert (idle and blocked while nothing is loaded): it loads and shuts down plugins,
  runs `MainLoop::run_once` every 10 ms while any is loaded (X11 and Win32 editors, CLAP timers
  and fds, the VST3 run loop) and opens editors. Neither the Tauri main thread (GTK/WebView2)
  nor the HTTP threads touch plugins, so the app and the devserver host the same way. Editors
  are our own top-level windows (decision 6), not embedded in the webview.
- **Live changes.** `audio::Command::Inserts(Box<InsertChange>)`: add, remove, move by insert
  id. Chains reserve room for `MAX_INSERTS` (8) when the graph is built, so `Vec::insert`
  never allocates; a full chain refuses. The removed insert travels back in the same box
  through the trash ring (`Discard`), and the player shuts the plugin down on the host
  thread. Bypass is an `Arc<AtomicBool>` shared with the main side. Tested: no allocation on
  the audio thread across add, move and remove (`inserts_change_while_playing_without_allocating`).
  Rebuilding the graph (another song, or tracks that change instrument) takes the inserts out of
  the old graph and into the new one (`Graph::take_inserts`), so plugins keep running state.
- **Sample rate.** Plugins activate at the device's rate, found by opening the output once
  before the first play; if the device later runs at another rate they are reloaded (state
  lost).
- **Scan.** Once, in the background, when the list is first opened and no cache exists; then
  only on request. In-process (plan §3.9 will move it out).
- **Measured** (Linux, PulseAudio null sink, Dragonfly Hall Reverb as CLAP and as VST3, `parec`
  of the monitor): without the insert silence after Pause, with it a reverb tail of
  -75 and -94 dB in the following half seconds; bypassed, silence again; added 1.5 s into
  playback, the same tail.
- **Still open:** (saving inserts with the song: see "Playback polish"); **delay compensation** (the latency is reported in the list; tracks are not aligned for
  it); crash isolation; the Windows check of the host thread (Win32 message pump runs on it,
  untested there); plugin parameters and presets in our own UI.

## Playback polish (M1, 2026-11-17)

`crates/player` (`lib.rs`, `guitar.rs`, `saved.rs`), `crates/audio` (`Cue::at`).

- **Chasing.** SoundFont parts: a note that started before the play position and has more
  than 5 ms left starts at the position (also at a loop's first frame, so every pass has it
  exactly once). Guitar parts: `Timeline::guitar_part` compiles from four bars earlier; the
  strings struck before the position and not damped since are struck again at frame 0 at
  `exp(-age / 2.5 s)` of their velocity (at least 35 %), with the pitch a hammer-on or slide
  left them at and vibrato on. A loop entered in its middle (re-cue) plays on to the loop's end
  and then repeats a second, whole copy of the section (the sequence's wrap point is that
  copy's start).
- **Re-cue.** The player can't know how long the compile takes, so it picks a frame
  `margin` ahead (1.5 × the last compile + 30 ms), builds the sequences for the music from
  that frame on in the engine's own clock (`Timeline::origin`), and sends `Cue { at }`. The
  audio thread keeps it in the graph and `Graph::render` ends its block exactly at `at`, swaps
  the sequences (allocation-free, like a cue), seeks them to the unchanged position and
  releases all notes; the chased notes follow in the same block. If the compile took longer
  than the margin it is redone further ahead (three tries). The status reads the new timeline
  once the position has passed `at`.
- **Saved settings.** Text file per song, `taktloft-song 1`; the song is identified by its
  path, the content by a 64-bit FNV-1a hash. Plugin state is the CLAP state stream or
  the VST3 `IComponent::getState` bytes (and `setState` plus `setComponentState` on the
  controller when restoring), asked on the plugin host thread. Plugins are matched by their
  catalog key, else by format and id. M2's native format will carry these inside the song.

## Consequences and open points

- **Parallel processing** is in (above), workers at real-time priority where the system allows
  it. Still to do: the Windows measurement with plugin chains and ASIO (does MMCSS take?),
  staggered plugin start-up, reverbs on buses. On Linux rtkit grants it on a stock desktop
  (#321; handbook, install page).
- **First process call**: plugins take about twice a 128-frame block on their first call. The
  engine should run that call (and anything else that warms them up) before the transport
  starts, so it never lands inside playback.
- **Periodic plugin work lines up across instances** (Dragonfly every 32,768 frames). Two
  mitigations, both planned anyway: process independent tracks in parallel (§12.1), and put
  reverbs on buses rather than on every track.
- **SoundFont load time** is too slow for the open-time budget (§16: first sound < 50 ms after
  play, import < 500 ms); 0.95 s on the Windows machine's 16 threads, 1.9 s on 4. Options for M1: decode only the presets a song uses, in the
  background; cache the decoded SF2 on disk after the first run; or ship the SF2 (~200 MB).
- **Test plugins in the repository**: a small CLAP and VST3 plugin built from our own source
  would let CI test the host on every push without third-party binaries.
- **Linux**: try cpal's `pipewire` backend (needs `libpipewire-0.3-dev` and libclang). cpal's
  `realtime` feature only tries `SCHED_FIFO`; our own promotion (above) covers its thread.
- **Rough edges kept for now**: the CLAP log callback prints from whatever thread calls it;
  VST3 `resizeView` is applied on the next main-loop turn rather than inside the call; plugin
  libraries are never unloaded.
