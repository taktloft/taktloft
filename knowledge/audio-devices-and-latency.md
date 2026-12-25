---
updated: 2026-12-24
area: audio, platforms
---

# Audio devices and buffer sizes (cpal, WASAPI, ASIO, PipeWire)

**Summary:** cpal 0.18 opens WASAPI only in shared mode, where the callback size is the Windows
audio engine's period (typically 10 ms), so 128-frame buffers on Windows need cpal's ASIO
backend or WASAPI's exclusive mode, which `crates/audio` opens through the `wasapi` crate
(#203; not tried on a real device yet). On Linux cpal goes through ALSA; behind PipeWire's ALSA bridge, buffers smaller than
PipeWire's quantum underrun. On our dev VM the quantum is 1024 frames; forced to 128,
playback at 128 frames ran without xruns. Our audio worker threads ask for real-time priority
with `audio_thread_priority` (MMCSS on Windows, `SCHED_FIFO` on Linux, which needs
RLIMIT_RTPRIO or `CAP_SYS_NICE`). Without a sound card, a PulseAudio null sink gives a
real-time device for tests. On a stock Linux desktop that limit is 0; since #321 the
engine asks rtkit instead and opens ALSA at 1024 frames, which cut xruns on the VM from 221 to
5 a minute. `pw-top`'s ERR column doesn't count ALSA-bridge xruns (2026-11-28).

**Used by:** [ADR 0002](../docs/adr/0002-audio-and-plugins.md), `docs/PLAN.md` §8, §10.3, §17 (S3),
`crates/player`

**Related:** [rust-crates](rust-crates.md) (cpal version, features), [plugin-hosting](plugin-hosting.md), [tauri-webview](tauri-webview.md) (driving the desktop app in a container), [tuner-pitch-detection](tuner-pitch-detection.md) (the input side)

## Findings

### cpal 0.18.2

- Backends: ALSA (always compiled on Linux, needs the ALSA dev package to build), optional
  JACK, PipeWire and PulseAudio features on Linux; WASAPI and optional ASIO on Windows.
  **verified**: cpal `Cargo.toml`, 2026-11-10
- WASAPI: streams are initialised in shared mode with event callbacks
  (`AUDCLNT_STREAMFLAGS_EVENTCALLBACK`); a fixed buffer size becomes the buffer duration
  passed to `Initialize`, but there is no exclusive mode and no `IAudioClient3`
  (low-latency shared mode). The callback thread gets `THREAD_PRIORITY_TIME_CRITICAL`, not an
  MMCSS "Pro Audio" class. **verified**: `src/host/wasapi/device.rs`, `stream.rs`, 2026-11-10
- WASAPI shared mode's engine period is 10 ms (480 frames at 48 kHz): **verified** on the
  Windows test machine, 2026-11-13 (below).
- ASIO: `asio-sys` 0.4 (Apache-2.0) runs bindgen (needs LLVM/libclang) and, unless
  `CPAL_ASIO_DIR` is set, downloads the ASIO SDK from steinberg.net at build time (PowerShell
  on Windows). **verified**: `asio-sys` `build.rs`, 2026-11-10
- The `realtime` feature asks for real-time scheduling on Linux through
  `audio_thread_priority` 0.35 (MPL-2.0, without D-Bus by default); errors arrive as
  `ErrorKind::RealtimeDenied`. **verified**: cpal source, `cargo info`, 2026-11-10
- **`audio_thread_priority` 0.38.0** (MPL-2.0, Mozilla; default feature `with_dbus`):
  `promote_current_thread_to_real_time(frames, rate)`. Windows: MMCSS through `avrt.dll`,
  loaded at run time; the crate docs say the "Pro Audio" task, the code registers **"Audio"**
  (`rt_win.rs`). Linux with `default-features = false`: `SCHED_FIFO` priority 10 with
  `SCHED_RESET_ON_FORK`, which needs root, `CAP_SYS_NICE` or an RLIMIT_RTPRIO limit; frames and
  rate are ignored there (only rtkit uses them). Other platforms: no-op. **verified**: crate
  source, 2026-11-16
- In the WSL2 container on the Ryzen machine, promotion fails with EPERM even as root: the
  container has no `CAP_SYS_NICE` (CapEff `a80425fb`), and `chrt -f 10` fails too.
  **verified**: own test, 2026-11-16
- Driver underruns are reported to the error callback as `ErrorKind::Xrun`. **verified**:
  cpal `error.rs`, ALSA backend, 2026-11-10
- `OutputCallbackInfo::timestamp()` gives the callback and playback instants; in 0.18
  `StreamInstant::duration_since` takes the instant by value and returns a `Duration` (zero if
  the playback instant isn't later). The player subtracts it as the output latency. WASAPI's
  `Stream` is `Send` and `Sync` (`unsafe impl`), so a player can live behind a mutex.
  **verified**: cpal source, 2026-11-16

### WASAPI exclusive mode: the `wasapi` crate (2026-12-24)

- cpal 0.18.2 is the latest version and still has no exclusive mode. **verified**: crates.io,
  cpal `src/host/wasapi/device.rs`, 2026-12-24
- `wasapi` 0.28.0 (MIT, <https://github.com/HEnquist/wasapi-rs>) has safe wrappers for
  exclusive, event-driven streams, so our code needs no `unsafe`. **verified**: crates.io, crate
  source, 2026-12-24
- An exclusive stream needs a device from a `DeviceEnumerator`; a client activated for "the
  default device" as such can't be exclusive. **verified**: crate source, 2026-12-24
- `Initialize` can refuse the buffer with `AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED` (0x88890019):
  `GetBufferSize` then gives the size to ask for with a new client. Intel HD Audio wants
  multiples of 128 bytes. **verified**: crate documentation and examples; Microsoft's
  `IAudioClient::Initialize` page describes the same, 2026-12-24
- A device that goes away ends the stream with `ErrorKind::DeviceNotAvailable` or
  `StreamInvalidated` in cpal's error callback; cpal never moves the stream to another device,
  the player does (`crates/player/src/output.rs`). **verified**: cpal source, 2026-12-24

### The WSL2 container (no sound card)

- ALSA's only device is "Discard all samples": it calls back as fast as it can (about 32,000
  callbacks of 240 frames a second, ~160× real time), so it can't test timing. **verified**:
  `audiocheck play --device discard`, 2026-11-16
- PulseAudio 15.99 with `module-null-sink`, started as root (`pulseaudio -D -n
  --exit-idle-time=-1 --load=module-null-sink --load=module-native-protocol-unix`), plus
  `libasound2-plugins` and an `~/.asoundrc` that routes ALSA's default to `pulse`, runs in real
  time: with `--buffer 480`, 150 callbacks of 320 frames a second = 48,000 frames/s. Without
  a requested buffer it delivered only 8 callbacks in 2 s. A fresh stream's first ~0.3–0.5 s
  run ahead while PulseAudio fills its buffer. **verified**: own measurement, 2026-11-16
- The same works in the cloud container (Ubuntu 24.04, PulseAudio 16) for the desktop app;
  an app started with another `HOME` needs `PULSE_SERVER=unix:<socket>` (the socket from
  `pactl info`, "Server String"), and `parec -d <sink>.monitor --file-format=wav` records what
  it plays (the monitor runs at 44.1 kHz). The debug build reaches 53 % average load with
  some overruns there (no real-time priority). **verified**: own test, 2026-11-20

- **Long blocks on the null sink:** starting the playing program with `PULSE_LATENCY_MSEC=170`
  makes ALSA's pulse plugin deliver audio in blocks far longer than a screen frame, to
  reproduce what large buffers do to anything that polls once a frame. With `tools/devserver`
  and the demo song, 18 of 240 peak polls then fell between two blocks and read silence on every
  track (#720). **verified**: own measurement, 2026-12-22

### PipeWire on the development VM

- Kali's PipeWire 1.6.9 on the VM runs with `clock.quantum` 1024, `clock.min-quantum` 1024,
  `clock.max-quantum` 2048 at 48 kHz. **verified**: `pw-metadata -n settings`, 2026-11-10
- Through the ALSA bridge, buffers of 128 and 256 frames gave about one xrun per two
  callbacks, 512 one xrun in 4 s, 1024 and 2048 none. With
  `pw-metadata -n settings 0 clock.force-quantum 128`, 128 frames ran 4 s without xruns
  (18 late callbacks; no real-time priority). **verified**: own measurement, `audiocheck play`,
  2026-11-10
- The installed app (`.deb`, owner check #248, 2026-11-28) opened the device with cpal's
  default buffer size, which PipeWire turned into a **512-frame** node. Neither `cpal_alsa_out`
  nor the `audio worker` threads had real-time priority (`SCHED_OTHER`; `RLIMIT_RTPRIO` 0, the
  user isn't in the `pipewire` group that `/etc/security/limits.d/25-pw-rlimits.conf` gives
  rtprio 95), while PipeWire's own `data-loop.0` in the same process ran `SCHED_RR` 20 through
  rtkit. `audio_thread_priority` was built without `with_dbus`, so it never asked rtkit, and cpal
  without its `realtime` feature. **verified**: `ps -L -o cls,rtprio`, `/proc/PID/limits`,
  2026-11-28
- **Fix measured (#321):** the demo song looped for a minute while scrolling the score, app
  under Xvfb on the VM, output a USB headset (quantum 2048), the app's own report on pause:
  old build (512 frames, normal priority) **221 xruns**, 484 callbacks over their buffer; new
  build (1024 frames, rtkit `SCHED_RR` 10 for the callback thread and 4 workers) **5 xruns**,
  65 over. `audiocheck` with one track on the same output: 512 frames 8 xruns in 10 s, 1024 and
  2048 none. **verified**: own measurement, 2026-11-28
- **`pw-top`'s ERR column is not an xrun count for ALSA-bridge clients:** during an
  `audiocheck` run with 1 ALSA xrun, ERR on its node rose by 20 in 6 s; it rose in both app
  runs above (229 old, 311 new) although the ALSA xruns fell from 221 to 5. Use the app's or
  `audiocheck`'s own count. (The "1016 errors" first reported in #321 were this counter.)
  **verified**: own measurement, 2026-11-28
- **rtkit on Kali:** `MaxRealtimePriority` 20, `RTTimeUSecMax` 200000, `MinNiceLevel` −15
  (`busctl --system get-property org.freedesktop.RealtimeKit1 …`). `MakeThreadRealtime(u64
  tid, u32 prio)` from inside the process works for a normal desktop user. When its canary
  thread starves, rtkit demotes **every** real-time thread on the machine and refuses new ones
  ("Recovering from system lockup") for a while: a test run whose workers promoted themselves
  and spun did that, PipeWire included, which then needed `systemctl --user restart pipewire
  pipewire-pulse wireplumber`. Refused at 15:42, granted again by 15:55; the refusal is
  reportedly 5 minutes by default (`--canary-refuse-sec`, **unverified**). **verified**:
  `journalctl -u rtkit-daemon`, 2026-11-28
- The VM's emulated AC'97 card plays slow: 12 s of audio took 15.3 s through `pw-play`, and
  callbacks came at about 32 per second where 47 would be real time. A USB headset passed
  through to the VM shows up as a second ALSA card. **verified**: own measurement, 2026-11-28
- The VM's built-in sound card is VirtualBox's emulated AC'97 (Intel 82801AA,
  `snd_intel8x0`). **verified**: `lspci`, `/proc/asound/cards`, 2026-11-28

### The Windows test machine (2026-11-13)

- PreSonus Studio 24c with its own ASIO driver ("Studio USB ASIO Driver", Universal Control
  3.6.1): through cpal it offers 2 channels at 48 kHz, I32, buffers 16–2048 frames.
  WASAPI shared mode gives 480-frame periods (10 ms) on every 48 kHz device; callbacks came
  as 480–1056 frames. **verified**: `audiocheck devices` and `play`, 2026-11-13
- ASIO at 128 frames: the benchmark song on the SoundFont played 60 s with 0 overruns and
  0 late callbacks (average 3.5 %, worst 18.5 % of a buffer). **verified**: own measurement,
  2026-11-13
- cpal's ASIO backend reported **no xruns** even when every callback overran (64 plugin
  chains, 237 % load, the stream running at less than half speed): with ASIO, overruns
  (processing longer than the buffer) and late callbacks are the only signs of trouble.
  **verified**: own measurement, 2026-11-13
- Several ASIO drivers can be registered (here 13, from earlier interfaces and Voicemeeter);
  cpal's default was the connected one here, but a device name is the safe choice.
  **verified**: registry `HKLM\SOFTWARE\ASIO` and `audiocheck devices`, 2026-11-13

## Open questions

- Does the exclusive mode run on real devices, and how short a buffer do they take (#203)? No
  Windows machine with a sound card was at hand.
- What causes the remaining callbacks over 21 ms in the VM with every audio thread real-time
  (65 a minute), and does a real Linux desktop have any (#248, #321)?

- Does cpal's native PipeWire backend avoid the bridge's limits? (Needs
  `libpipewire-0.3-dev` and libclang to build.)

## Changelog

- 2026-11-10: created during spike S3
- 2026-11-13: the Windows test machine (ASIO and WASAPI periods, ASIO reports no xruns)
- 2026-11-16: audio_thread_priority 0.38 (worker priority), no CAP_SYS_NICE in WSL2; WASAPI
  period marked verified (measured 2026-11-13)
- 2026-11-16: output latency from cpal timestamps; testing in the container (ALSA discard
  device too fast, PulseAudio null sink in real time)
- 2026-12-24: WASAPI's exclusive mode through the `wasapi` crate; a lost device in cpal (#203)
- 2026-12-22: `PULSE_LATENCY_MSEC` for long blocks on the null sink (#720)
- 2026-11-28: the installed app on the VM: default 512-frame buffer, no real-time priority on
  a stock desktop, rtkit unused (owner check #248); the fix measured, rtkit facts and its
  watchdog, `pw-top` ERR is no xrun count, the AC'97 card plays slow (#321)
