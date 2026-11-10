---
updated: 2026-11-10
area: audio, platforms
---

# Audio devices and buffer sizes (cpal, WASAPI, ASIO, PipeWire)

**Summary:** cpal 0.18 opens WASAPI only in shared mode, where the callback size is the Windows
audio engine's period (typically 10 ms), so 128-frame buffers on Windows need cpal's ASIO
backend. On Linux cpal goes through ALSA; behind PipeWire's ALSA bridge, buffers smaller than
PipeWire's quantum underrun. On our dev VM the quantum is 1024 frames; forced to 128,
playback at 128 frames ran without xruns.

**Used by:** [ADR 0002](../docs/adr/0002-audio-and-plugins.md), `docs/PLAN.md` §8, §17 (S3)

**Related:** [rust-crates](rust-crates.md) (cpal version, features), [plugin-hosting](plugin-hosting.md)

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
- The 10 ms default engine period of WASAPI shared mode is **reported** (common knowledge,
  not re-checked this session); to be measured with `audiocheck` on the Windows machine.
- ASIO: `asio-sys` 0.4 (Apache-2.0) runs bindgen (needs LLVM/libclang) and, unless
  `CPAL_ASIO_DIR` is set, downloads the ASIO SDK from steinberg.net at build time (PowerShell
  on Windows). **verified**: `asio-sys` `build.rs`, 2026-11-10
- The `realtime` feature asks for real-time scheduling on Linux through
  `audio_thread_priority` 0.35 (MPL-2.0, without D-Bus by default); errors arrive as
  `ErrorKind::RealtimeDenied`. **verified**: cpal source, `cargo info`, 2026-11-10
- Driver underruns are reported to the error callback as `ErrorKind::Xrun`. **verified**:
  cpal `error.rs`, ALSA backend, 2026-11-10

### PipeWire on the development VM

- Kali's PipeWire 1.6.9 on the VM runs with `clock.quantum` 1024, `clock.min-quantum` 1024,
  `clock.max-quantum` 2048 at 48 kHz. **verified**: `pw-metadata -n settings`, 2026-11-10
- Through the ALSA bridge, buffers of 128 and 256 frames gave about one xrun per two
  callbacks, 512 one xrun in 4 s, 1024 and 2048 none. With
  `pw-metadata -n settings 0 clock.force-quantum 128`, 128 frames ran 4 s without xruns
  (18 late callbacks; no real-time priority). **verified**: own measurement, `audiocheck play`,
  2026-11-10

## Open questions

- What period does WASAPI shared mode give on the Windows test machine, and does its audio
  interface have an ASIO driver?
- Does cpal's native PipeWire backend avoid the bridge's limits? (Needs
  `libpipewire-0.3-dev` and libclang to build.)

## Changelog

- 2026-11-10: created during spike S3
