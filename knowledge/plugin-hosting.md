---
updated: 2026-12-05
area: plugins, rust, platforms
---

# Hosting CLAP and VST3 plugins from Rust

**Summary:** Both formats can be hosted from Rust with permissively licensed crates from
crates.io: CLAP through `clack-host` 0.2 (safe wrapper), VST3 through the raw `vst3` 0.3
bindings plus our own host-side COM objects. On Linux our host runs Surge XT (JUCE), Dragonfly
Reverb (DPF) and Airwindows Consolidated as CLAP and VST3, including their editors, with no
allocation on the audio thread. On Linux, editors need a host run loop (VST3 `IRunLoop`, CLAP
`posix-fd` + `timer`) and an X11 parent window.

**Used by:** [ADR 0002](../docs/adr/0002-audio-and-plugins.md), `docs/PLAN.md` §8, §12, §17 (S3), §20

**Related:** [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md) (SDK
licences, the plugins we test with), [rust-crates](rust-crates.md) (crate versions and
licences), [audio-devices-and-latency](audio-devices-and-latency.md) (the audio side of S3)

## Findings

### CLAP

- `clack-host` 0.2.0 and `clack-extensions` 0.2.0 are published on crates.io (MIT OR
  Apache-2.0, Rust ≥ 1.85); before, clack was a git-only dependency. The host-side extension
  traits in `clack-extensions` need its `clack-host` feature. **verified**: `cargo info`,
  build, 2026-11-10
- clack's repository has a complete example host (`host/examples/cpal`: cpal output, winit
  window, timers, embedded or floating GUI) but it doesn't implement the POSIX-fd extension.
  Example plugins (`gain`, `gain-gui`, `polysynth`, `gain-presets`) are in
  `plugin/examples/` of the repository, not in the published crates. **verified**: source at
  tag v0.2 via the GitHub API and raw files, 2026-11-10
- The CLAP spec lets the host coarsen timer periods; clack's example clamps to ≥ 10 ms.
  **verified**: clack example source, 2026-11-10

### VST3

- The `vst3` crate 0.3.0 (coupler-rs/vst3-rs, MIT OR Apache-2.0) contains bindings generated
  from the SDK headers and shipped pre-generated (no build script, no SDK, no libclang), plus
  `com-scrape-types` for COM pointers (`ComPtr`, `ComRef`) and for implementing interfaces in
  Rust (`Class` + `ComWrapper`, multiple interfaces per object). Everything is `unsafe`; there
  is no host abstraction. **verified**: crate source, 2026-11-10
- The bindings' enums are `int` on Windows and `unsigned int` elsewhere (`DefaultEnumType`),
  so casts differ per platform. **verified**: `support.rs`, 2026-11-10
- The SDK headers in the bindings already define a `WaylandSurfaceID` platform type next to
  `X11EmbedWindowID` and `HWND`. **verified**: `bindings.rs`, 2026-11-10
- Module entry points: Linux exports `ModuleEntry(void* dlopen_handle)`/`ModuleExit`, Windows
  optionally `InitDll`/`ExitDll`, all export `GetPluginFactory`. Bundle layout:
  `Name.vst3/Contents/x86_64-linux/Name.so`, `Name.vst3/Contents/x86_64-win/Name.vst3` (or a
  single-file `Name.vst3` on Windows). **verified**: the `vst3` crate's gain example exports
  exactly these; Linux bundles of Surge XT, Dragonfly and Airwindows have this layout,
  2026-11-10
- On Linux, VST3 editors find the host run loop by querying `IRunLoop` on the `IPlugFrame`;
  some look on the host context instead, so we offer it on both. **reported**: from
  experience with JUCE-based plugins, not confirmed in the SDK docs this session
- The `vst3` crate's `gain` example is a usable test plugin: a processor with a separate edit
  controller, no editor, no connection points. Our host loads it, processes at unity gain and
  unloads it. **verified**: own test, `audiocheck scan --load`, 2026-11-10

### Measured with our host (S3)

- Scanning Surge XT 1.3.4, Airwindows Consolidated (build 2026-11-08) and Dragonfly Reverb
  3.2.10, Linux builds, CLAP and VST3: 14 plugins in 238 ms, every library loaded and every
  factory enumerated. Kinds reported: Surge XT "instrument", the rest "audio-effect"/"Fx".
  **verified**: own measurement, `audiocheck scan`, 2026-11-10

- Load, process and unload, Linux builds: all 14 plugins pass (`audiocheck scan --load`);
  every editor attaches (`--editor`), and screenshots show Surge XT and Dragonfly Room Reverb
  fully drawn in our X11 windows as CLAP and as VST3. **verified**: own test, 2026-11-10
- Surge XT → Dragonfly Room Reverb at 48 kHz: live at 1024 frames with editors open, 0 xruns
  and 0 audio-thread allocations in either format (CLAP 3.5 %, VST3 3.2 % average load);
  offline at 128-frame blocks, median 2.1–2.2 % per block. **verified**: own measurement,
  2026-11-10
- The first `process` call of these plugins costs about twice a 128-frame block (2.67 ms);
  every later block of a single chain stays under budget. **verified**: own measurement,
  2026-11-10
- Dragonfly Room Reverb does extra work every 32,768 frames: 8 instances started together
  push those blocks to 120–210 % of a 128-frame budget, while 8 Surge XT instances stay under
  budget (median 6.6 %). **verified**: own measurement, 2026-11-10
- DPF's VST3 wrapper (Dragonfly) counts references per interface and prints "DPF warning:
  asked to delete component while audio processor still active" (and the same for the
  connection points) when the host releases the component before those interfaces. Releasing
  connection points and the processor first silences it. **verified**: own test, 2026-11-10
- Both formats of Surge XT render the same notes at the same level through our host; the audio
  isn't sample-identical because Surge's oscillator drift and Dragonfly's modulation are
  randomised. **verified**: own measurement, 2026-11-10

### Windows (2026-11-13)

All **verified**: own measurement on the Windows test machine (Windows 11, Ryzen 7 3800X,
Studio 24c over ASIO), CI release build of `audiocheck`, 2026-11-13.

- `scan --load --editor`: 38 of 38 installed plugins load, process a second of audio and open
  their editor in our Win32 windows: Surge XT, Airwindows Consolidated, Dragonfly (four
  reverbs) in CLAP and VST3, NAM 0.7.13, and VST3s from UADx, Celemony (Melodyne), ML Sound
  Lab, STL Tones, Synchro Arts, Plugin Alliance and PreSonus (MuseFX). Reported latencies: UADx
  58–86 samples, STL Emissary 6, all others 0.
- Dragonfly Early Reflections' editor (CLAP and VST3) stayed open after the scan's two
  seconds; the scan went on only after the window was minimised by hand. The other Dragonfly
  editors close normally. Cause not known.
- Live at 128 frames through ASIO, Surge XT → NAM → Dragonfly Room Reverb with editors open
  and knobs turned: CLAP 12.9 % average, worst 51 %, 0 overruns over 3 min; VST3 6.6 %, 15
  overruns (worst 329 %) over 2.5 min; no clicks heard.
- On one thread, identical chains' spikes line up: Surge XT + Dragonfly holds 3 copies without
  overruns (average 9 %), Surge XT alone 10 (13 %); at 24 copies of the pair the average is
  76 % but single buffers reach 684 %.

### As inserts in the app (M1, 2026-11-17)

All **verified**: own measurement, devserver with the player's inserts, Linux, 2026-11-17.

- A scan of `~/.clap` and `~/.vst3` with Dragonfly (four reverbs), Airwindows Consolidated and
  Surge XT Effects finds 12 plugins in the devserver (6 CLAP, 6 VST3) in under a second; all
  report as effects. Loading a plugin as an insert takes tens of milliseconds for Dragonfly.
- One dedicated thread that owns every `Plugin` and runs `MainLoop::run_once` works for the
  CLAP and the VST3 reverbs; the audio thread gets the processors. Scanning on yet another
  thread works too (factories only; no editors involved).
- Dragonfly Hall Reverb as an insert (CLAP and VST3) plays into the PulseAudio null sink; the
  monitor recording shows the reverb tail after Pause (-75 dB and -94 dB in the next two
  half seconds, silence without it or when bypassed), and the same when the plugin is added
  1.5 s into playback. CLAP and VST3 give the same levels (same DPF code).
- Adding, moving and removing inserts on the running graph does not allocate on the audio
  thread (counting allocator test): chains reserve room up front; the removed insert goes
  back to the main thread inside the command box.
- Editors of two Dragonfly reverbs (CLAP and VST3) open at once under `xvfb-run` and draw fully
  (screenshot with `xwd`). **Surge XT Effects' VST3 editor kills the process under a bare Xvfb**
  ("BadAtom, X_ChangeProperty, atom 0"), also with `audiocheck scan --load --editor`, so not
  caused by the inserts; probably JUCE wants window-manager atoms that Xvfb without a window
  manager lacks (**unverified**; not checked on a real desktop).
- Where to get the Linux builds for testing (GitHub releases, **verified** 2026-11-17): Dragonfly
  Reverb 3.2.10 `dragonfly-reverb-3.2.10-linux-x86_64.tar.xz`; Airwindows Consolidated rolling
  release `DAWPlugin`, `AirwindowsConsolidated-2026-11-15-59a227e-Linux.zip`; Surge XT 1.3.4
  `surge-xt-linux-1.3.4-pluginsonly.tar.gz` (contains "Surge XT Effects" as CLAP and VST3).
  Copy the bundles to `~/.clap` and `~/.vst3`; never commit them.

### Instruments per track (M2, 2026-11-20)

- Surge XT 1.3.4 (CLAP and VST3, Linux) plays a score track through the player's graph: notes
  and velocities arrive, 0 allocations on the audio thread, median 1.3 % of a 128-frame block;
  see [virtual-instruments](virtual-instruments.md). The instrument's processor is parked by
  `Inserts` between graphs like an insert's, sharing the host thread and ids, so editor and state
  requests work unchanged. **Verified** offline only; the editor window and the state round trip
  of an instrument were not exercised on a display (no display in the test container).

### Plugin state (M1, 2026-11-17)

- **CLAP**: `clack-extensions` 0.2.0's host-side `PluginState` saves into any `std::io::Write`
  and loads from any `std::io::Read` (it wraps them in CLAP's `clap_ostream`/`clap_istream`),
  so a state is a `Vec<u8>`; get the extension with `get_extension::<PluginState>()` from the
  plugin handle and call it on the main thread. **verified**: crate source (`state/host.rs`),
  2026-11-17
- **VST3**: the state is what `IComponent::getState` writes into an `IBStream`; restoring is
  `IComponent::setState`, then `IEditController::setComponentState` with the same bytes
  rewound (the host's job when component and controller are separate). We use our in-memory
  `IBStream` (it already moved the state to the controller at load). **reported**: Steinberg's
  documented host sequence, not re-read this session; **verified** that it works with our
  host
- Round trip with Dragonfly Room Reverb as CLAP (about 1.0 kB of state) and Dragonfly Hall
  Reverb as VST3 (about 0.35 kB): the plugin takes its own state back; the saved settings
  file brought back the inserts after a restart of the devserver, in order, bypass kept.
  **verified**: own test (`a_plugins_state_is_saved_and_restored_in_both_formats`) and
  devserver restart, Linux, 2026-11-17
- Loading three plugins at start-up with no cache of the plugin list took about 8 s, mostly
  the first scan the restore waits for; with the list cached it is the plugins' own load time
  (tens of milliseconds for Dragonfly). **verified**: own measurement, 2026-11-17

### Loading from several threads (#433, 2026-12-05)

All **verified**: own measurement, Windows 11, a temporary program calling `plugins::scan` on
several threads (34 plugins found), debug build.

- One scan after another never crashed (20 runs of 5 scans). Four scans at once crashed 27 of
  30 runs (access violation or heap corruption), VST3 bundles alone 28 of 30. Restricted to one
  vendor's bundles, several crashed on their own (two of them in 70–85 % of 20 runs), so it isn't
  one bad plugin.
- With a process-wide lock per bundle: 0 crashes in 60 runs of 4 concurrent scans and 15 runs
  of 4 × 3. Which step inside loading is unsafe (library load, `InitDll`, factory calls) was not
  isolated.
- Windows debugging without installed tools: a temporary vectored exception handler that
  appends the exception code and thread name to a file named the crashing thread ("plugin
  scan"); its Rust backtrace showed no symbols.

## Dead ends

- Running the downloaded plugin binaries (`audiocheck scan --load`) and building clack's
  example plugins from downloaded source were both refused by the Claude Code session's
  auto-mode safety classifier ("Code from External"). Building the `vst3` crate's example
  from the local cargo registry was allowed. The owner then added a local allow rule for
  `./target/release/audiocheck` (in the git-ignored `.claude/settings.local.json`), which let
  the plugin runs through (2026-11-10)

## Open questions

- Why does Dragonfly Early Reflections' editor not close on Windows when we close it?
- Does any common plugin need `resizeView` handled synchronously (we defer it by one loop
  turn)?
- Which plugins need `IComponentHandler2`, `IPlugInterfaceSupport` or
  `IPlugViewContentScaleSupport`? Find out with set B.

## Changelog

- 2026-11-10: created during spike S3
- 2026-11-10: results with the real test-set-A plugins on Linux (load, editors, load figures,
  Dragonfly's periodic work, DPF teardown warning)
- 2026-11-13: Windows results (38 plugins with editors, ASIO live chains, spikes per thread)
- 2026-11-17: plugins as inserts in the app (host thread, scan, live changes, tail measurement)
- 2026-11-17: saving and restoring plugin state with the song (CLAP state stream, VST3 component state)
- 2026-12-05: concurrent loading corrupts the heap (#433); reviewed the note, other findings
  unchanged (not rechecked)
