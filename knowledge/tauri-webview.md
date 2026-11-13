---
updated: 2026-11-13
area: platforms, rust, tooling
---

# Tauri 2 and the system webviews

**Summary:** Tauri 2.12.5 (MIT OR Apache-2.0, Rust ≥ 1.90) is the current stable; 3.0 is in
alpha. Commands can return raw bytes (`tauri::ipc::Response`) and take raw bodies
(`tauri::ipc::Request`, `InvokeBody::Raw`), so display lists never become JSON. On Linux it
uses WebKitGTK 4.1 (2.52.6 on Kali), where WebGL2 works even without a GPU (software
rendering). Measured on the VM: an IPC round trip takes about 1 ms up to ~190 KB and 4 ms for
750 KB; the webview's start-up costs about 0.8 s; the webview process needs about 190 MB of
private memory before any score is loaded. Windows (WebView2) is not measured yet.

**Used by:** [ADR 0004](../docs/adr/0004-layout-and-rendering.md), `docs/PLAN.md` §8, §16,
§18, §20, `apps/desktop`, `.github/workflows/ci.yml`

**Related:** [ui-tooling](ui-tooling.md) (Node, Vite, TypeScript, Playwright),
[keyboard-layouts](keyboard-layouts.md) (key events in the webviews),
[msdf-glyph-atlas](msdf-glyph-atlas.md) (what is drawn), [rust-crates](rust-crates.md)

## Findings

### Versions and licences

- `tauri` 2.12.5 (latest 3.0.0-alpha.6), `tauri-build` 2.7.4 (latest 3.0.0-alpha.4),
  both MIT OR Apache-2.0, `rust-version` 1.90. Resolved with them: `wry` 0.57.2,
  `webkit2gtk` 2.0.2 (Linux), `webview2-com` 0.39.1 (Windows). The desktop app pulls in
  about 440 crates; all pass our licence policy. **verified**: `cargo info`, `Cargo.lock`,
  `cargo deny check`, 2026-11-11
- On Linux Tauri uses the GTK 3 bindings (gtk-rs 0.18), whose `glib-macros` depends on the
  unmaintained `proc-macro-error` (RUSTSEC-2024-0370, exception in `deny.toml`).
  **verified**: `cargo tree -i proc-macro-error`, 2026-11-11

### Building

- Linux prerequisites (Debian/Ubuntu): `libwebkit2gtk-4.1-dev build-essential curl wget file
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` (the appindicator package
  only for tray icons). Windows: Microsoft C++ Build Tools ("Desktop development with C++")
  and WebView2, which is part of Windows 10 (1803+) and 11. **verified**:
  [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), page updated 2026-08-20,
  checked 2026-11-11
- On Kali the runtime libraries (`libwebkit2gtk-4.1-0` 2.52.6) were installed, the `-dev`
  packages not; `libwebkit2gtk-4.1-dev` pulls in about 280 other packages. **verified**: apt,
  2026-11-11
- No Tauri CLI is needed: `tauri-build` in `build.rs` plus `frontendDist` in
  `tauri.conf.json` pointing at the built UI, and `cargo build` embeds it. The UI must be
  built first: `generate_context!` embeds `frontendDist` at compile time. `bundle.icon`
  lists the icons; we use a 256 px RGBA PNG (8 bit per channel) and an ICO. **verified**: own
  build, 2026-11-11
- Release binary with line tables: 109 MB; stripped: 12 MB. **verified**: own build,
  2026-11-11

### IPC

- Return raw bytes with `tauri::ipc::Response::new(Vec<u8>)` ("to return array buffers in an
  optimized way"); other return values are serialized to JSON. Raw request bodies arrive as
  `InvokeBody::Raw` when JavaScript passes an `ArrayBuffer` or `Uint8Array` as the payload
  of `invoke`. Commands without `async` run on the main thread; `#[tauri::command(async)]`
  or `async fn` run on the async runtime. Channels are the recommended way to stream.
  **verified**: [Calling Rust](https://v2.tauri.app/develop/calling-rust/), updated
  2026-06-08, checked 2026-11-11
- The IPC concept page doesn't say which transport (custom protocol or postMessage) is used,
  or whether Linux differs. **verified**: [IPC](https://v2.tauri.app/concept/inter-process-communication/),
  checked 2026-11-11
- Round trip of `invoke` returning raw bytes, WebKitGTK on the VM (median / 99 %): 172 B
  ≈ 1 / 5 ms, 8 KB ≈ 0–1 / 1 ms, 48 KB 1 / 1 ms, 190 KB 1 / 3 ms, 750 KB 4 / 8 ms.
  While the UI pulls large batches in the background, small requests wait (p90 11 ms on the
  monster with 860 KB batches). **verified**: own measurement, `taktloft-desktop
  --bench-ipc`, 2026-11-11
- `withGlobalTauri: true` exposes `window.__TAURI__.core.invoke`, so the UI needs no npm
  package from Tauri. **verified**: [config reference](https://v2.tauri.app/reference/config/),
  checked 2026-11-11, and own build

### WebKitGTK on the VM (Kali, no 3D acceleration)

- WebGL2 works; the renderer string is masked as "Apple GPU" (WebKit hides the real one);
  libEGL logs that DRI3/DRI2 are unavailable ("VMware: No 3D enabled"), so drawing is in
  software. **verified**: own test, 2026-11-11
- `performance.now()` has 1 ms resolution in WebKitGTK (all latencies come in whole
  milliseconds); Chromium gives 0.1 ms. **verified**: own measurement, 2026-11-11
- Start-up of the desktop app: `setup` runs about 250–350 ms after process start; the page's
  script starts about 0.6 s later; process start to the first drawn page ≈ 1.0 s for both the
  benchmark song and the monster (the import runs in parallel with the webview's start).
  **verified**: own measurement, 2026-11-11
- Memory (private, demo song): app process 50 MB, `WebKitWebProcess` 186 MB,
  `WebKitNetworkProcess` 22 MB. **verified**: `/proc/PID/smaps_rollup`, 2026-11-11

### Chromium as a stand-in for WebView2

- WebView2 is Chromium-based; on the VM, Chromium 156 with SwiftShader (software Vulkan
  through ANGLE) runs the same UI: `--use-angle=swiftshader --enable-unsafe-swiftshader`.
  **verified**: own test, 2026-11-11

### WebView2 on the Windows test machine (2026-11-13)

Windows 11, WebView2 157 (Chromium 157, Edge user agent), GeForce RTX 2070 SUPER, 60 Hz; the
CI release build of `taktloft-desktop`. All **verified**: own measurement
(`--bench-ipc --bench-keys 1000`, Task Manager), 2026-11-13.

- WebGL2 runs on ANGLE over Direct3D 11 on the GPU (`renderer` "ANGLE (NVIDIA … Direct3D11
  vs_5_0 ps_5_0, D3D11)").
- IPC round trip: ≈ 1 ms up to 12 KB, 1.4–2.8 ms at 28–190 KB, 7 ms median (12 ms p99) at
  750 KB; about the same as WebKitGTK on the VM.
- A keystroke's answer arrives 2.1–2.7 ms after the key event (median), the frame is drawn
  after 2.5–3.1 ms; the UI's drawing takes 0.4 ms. The next animation frame is vsync-bound
  (16.5–16.7 ms at 60 Hz).
- Start-up: the page's script runs ≈ 0.55 s after process start; first page drawn at
  0.59–0.70 s from process start (demo song to monster).
- Memory, active private working set: WebView2 runs as 6 processes (browser, GPU, renderer,
  two utilities, crashpad); together 105 MB with the benchmark song and 155 MB with the
  monster (renderer 36 / 61 MB, GPU process 33 / 59 MB, the rest ≈ 35 MB). Other programs'
  `msedgewebview2.exe` processes must be excluded by parent process when adding them up.

## Open questions

- Whether WebKitGTK's 2 ms edit round trip can be lowered (transport; or moving edits to a
  channel). Not needed for the budget so far.

## Changelog

- 2026-11-11: created in spike S2 (Tauri app, IPC and WebKitGTK measurements)
- 2026-11-13: WebView2 on Windows (IPC, keystroke, start-up, memory per process)
