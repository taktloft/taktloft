---
updated: 2026-12-11
area: platforms, rust, tooling
---

# Tauri 2 and the system webviews

**Summary:** Tauri 2.12.5 (MIT OR Apache-2.0, Rust ≥ 1.90) is the current stable; 3.0 is in
alpha. Commands can return raw bytes (`tauri::ipc::Response`) and take raw bodies
(`tauri::ipc::Request`, `InvokeBody::Raw`), so display lists never become JSON. On Linux it
uses WebKitGTK 4.1 (2.52.6 on Kali), where WebGL2 works even without a GPU (software
rendering), but not with a broken GPU driver: then only `MESA_LOADER_DRIVER_OVERRIDE=llvmpipe`
brings it back, and the desktop app restarts itself with it (#423, 2026-12-04). Measured on the VM: an IPC round trip takes about 1 ms up to ~190 KB and 4 ms for
750 KB; the webview's start-up costs about 0.8 s; the webview process needs about 190 MB of
private memory before any score is loaded. On Windows (WebView2) IPC and keystrokes are about
as fast (2026-11-13). Installers come from the Tauri CLI (npm `@tauri-apps/cli`): NSIS on
Windows, `.deb` and AppImage on Linux; resources such as the SoundFont land next to the exe
on Windows and in `/usr/lib/<productName>` from the `.deb`. The `.deb`'s file association
needs our own `.desktop` template (`%f`) and a shared-mime-info file; WebKitGTK refuses
`navigator.clipboard.readText()`, so paste reads the clipboard natively (2026-11-20). The
Linux app can be driven for real under Xvfb (xdotool, tauri-driver). Tauri 2.12 exposes no
option for WebView2's browser keys or its default context menu; both are on by default, so the
desktop app switches the keys off through `with_webview` and the UI blocks the page menu
(2026-11-26). WebKitGTK 2.52 breaks vertical `<input type=range>` (`writing-mode`) and delivers
Shift+wheel as `deltaX`; on the VM it composites with llvmpipe at ~0.4 cores (2026-11-28).

**Used by:** [ADR 0004](../docs/adr/0004-layout-and-rendering.md), `docs/PLAN.md` §8, §16,
§18, §20, `apps/desktop`, `.github/workflows/ci.yml`, `.github/workflows/release.yml`

**Related:** [printing-and-pdf](printing-and-pdf.md) (printing from the webviews), [windows-code-signing](windows-code-signing.md) (signing the installers), [tauri-updater](tauri-updater.md) (updating the installed app), [ui-tooling](ui-tooling.md) (Node, Vite, TypeScript, Playwright),
[keyboard-layouts](keyboard-layouts.md) (key events in the webviews),
[msdf-glyph-atlas](msdf-glyph-atlas.md) (what is drawn), [rust-crates](rust-crates.md),
[soundfont-sf3](soundfont-sf3.md) (the bundled SoundFont), [github-actions](github-actions.md), [audio-devices-and-latency](audio-devices-and-latency.md), [docking-layout-and-windows](docking-layout-and-windows.md) (extra windows and pop-out panels)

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
- No Tauri CLI is needed to build and run the app (only for installers, below): `tauri-build`
  in `build.rs` plus `frontendDist` in `tauri.conf.json` pointing at the built UI, and
  `cargo build` embeds it. The UI must be
  built first: `generate_context!` embeds `frontendDist` at compile time. `bundle.icon`
  lists the icons; we use a 256 px RGBA PNG (8 bit per channel) and an ICO. **verified**: own
  build, 2026-11-11
- Release binary with line tables: 109 MB; stripped: 12 MB. **verified**: own build,
  2026-11-11

### Installers (bundling)

- Tauri CLI from npm: `@tauri-apps/cli` 2.12.4 (2026-10-21; 2.12.5 came out 2026-11-16),
  Apache-2.0 OR MIT; a prebuilt binary per platform comes as an optional dependency (2 packages
  installed on Linux). Pinned in `apps/desktop/package.json`; `cargo install tauri-cli` would
  compile it instead. **verified**: `npm view`, own install, 2026-11-16
- `tauri-build` copies `bundle.resources` into the target folder on every build and fails
  if a listed file is missing (`Error::ResourcePathNotFound`); it also merges the JSON in
  `$TAURI_CONFIG`, which the CLI sets from `--config`. So resources that only exist for
  installers go into an extra config file passed with `tauri build --config`. **verified**:
  tauri-build 2.7.4 and tauri-utils 2.10.2 source, 2026-11-16
- Resource folder at run time (`tauri::utils::platform::resource_dir(package_info, env)`):
  Windows = the exe's folder; a `cargo build` in `target/` = the exe's folder; Linux =
  `<exe>/../lib/<productName>` if it exists (the `.deb`: `/usr/lib/Taktloft`; the AppImage:
  `$APPDIR/usr/lib/Taktloft`), else `$APPDIR/usr/lib/…`, else `/usr/lib/<productName>`. It
  can be called before the app is built, with `generate_context!().package_info()`.
  **verified**: tauri-utils 2.10.2 source; the installed `.deb` and the AppImage found the
  SoundFont there, 2026-11-16
- Linux bundles from `tauri build --bundles deb,appimage` (Tauri CLI 2.12.4, release build
  with line tables): `.deb` 56.5 MB (package `taktloft`, binary `/usr/bin/taktloft-desktop`,
  file `Taktloft_<version>_amd64.deb`; Depends adds `libwebkit2gtk-4.1-0, libgtk-3-0` to
  ours), AppImage 128 MB (it carries WebKitGTK). The AppImage step downloads AppRun,
  linuxdeploy and its AppImage plugin from GitHub at build time. In a container without FUSE,
  run an AppImage with `--appimage-extract-and-run`. Stripping the binary takes it from
  113 MB to 13 MB. **verified**: own build, 2026-11-16
- File associations on the `.deb` (CLI 2.12.4): `bundle.fileAssociations` only adds
  `MimeType=` to the generated `.desktop` file; its `Exec=` has no `%f`/`%F` (the file isn't
  passed) and no shared-mime-info definition is installed, so a type of our own
  (`application/x-taktloft`) never matches a file. Fix: `bundle.linux.deb.desktopTemplate`
  (Handlebars with `categories`, `comment`, `exec`, `icon`, `name`, `mime_type`) with
  `Exec={{exec}} %f`, and `bundle.linux.deb.files` installing
  `/usr/share/mime/packages/taktloft.xml`; the shared-mime-info and desktop-file-utils dpkg
  triggers update the databases, no maintainer script needed. After `dpkg -i`:
  `xdg-mime query filetype x.tlft` = `application/x-taktloft`, default app
  `Taktloft.desktop`, `xdg-open x.tlft` opens the song. Not checked: NSIS's association on
  Windows. **verified**: own build and install on Ubuntu 24.04 (container), 2026-11-20
- NSIS by default downloads the WebView2 bootstrapper silently if WebView2 is missing
  (`WebviewInstallMode::DownloadBootstrapper { silent: true }`); `installMode: currentUser`
  needs no administrator rights. **verified**: tauri-utils 2.10.2 `config.rs`, 2026-11-16.
  NSIS rather than MSI: MSI needs the WiX toolset and mainly helps company-wide deployment
  (judgement, 2026-11-16)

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
- Commands can be dispatched by name at run time, without one `#[tauri::command]` each:
  `Builder::invoke_handler` takes any `Fn(Invoke) -> bool`; `invoke.message.command()` is
  the name, `invoke.message.payload()` the `InvokeBody` (`Json(Value)`, the JS object with
  its camelCase keys as sent, or `Raw(Vec<u8>)`), and `invoke.resolver.resolve(..)` /
  `.reject(..)` answer (a `Response` for raw bytes, any `Serialize` value otherwise). The
  closure `generate_handler!` makes returns `false` for a name it doesn't know, so it can
  serve as the fallback of a custom handler. `Invoke` is marked "not stable" in its docs.
  App commands dispatched this way need no capability entry, like generated ones
  (**unverified**: not checked in the source). Used by the
  desktop app's command table (#375). **verified**: tauri 2.12.5 source (`src/ipc/mod.rs`,
  `src/app.rs`) and tauri-macros (`command/handler.rs`), read 2026-12-04; own build
- `withGlobalTauri: true` exposes `window.__TAURI__.core.invoke`, so the UI needs no npm
  package from Tauri. **verified**: [config reference](https://v2.tauri.app/reference/config/),
  checked 2026-11-11, and own build

### WebKitGTK on the VM (Kali, VirtualBox VMSVGA)

Until 2026-11-28 the VM had no 3D acceleration; since the boot at 19:42 that day it has
(see the last bullets).


- WebGL2 works; the renderer string is masked as "Apple GPU" (WebKit hides the real one);
  libEGL logs that DRI3/DRI2 are unavailable ("VMware: No 3D enabled"), so drawing is in
  software. **verified**: own test, 2026-11-11
- Under Xvfb on the VM, WebKitGTK (the app or a bare `WebView`) has **no WebGL2** ("WebGL2 is
  not available") until Mesa is told to use its software driver:
  `MESA_LOADER_DRIVER_OVERRIDE=llvmpipe`. `LIBGL_ALWAYS_SOFTWARE=1`,
  `WEBKIT_DISABLE_DMABUF_RENDERER=1` and `+extension GLX` didn't help; it seems to pick the
  VM's render node, which has no 3D. **verified**: own test, 2026-11-28 (VM without 3D)
- **With 3D switched on (VirtualBox VMSVGA), WebKitGTK gets no WebGL2 on the real display
  either.** The kernel's `vmwgfx` then reports "Available shader model: SM4" (before:
  "Legacy") and warns "running on an unsupported hypervisor … likely broken"; `vmw_msg_ioctl`
  logs "Failed to open channel". Mesa loads its `svga` driver and WebGL2 context creation
  fails. Taktloft's renderer used to throw at startup, which killed the whole UI (no start
  page). **verified**: own test, kernel log of each boot, 2026-12-04
- Software rendering on that VM (3D on, Xvfb, 2026-12-04): `MESA_LOADER_DRIVER_OVERRIDE=llvmpipe`
  alone gives WebGL2; `LIBGL_ALWAYS_SOFTWARE=1` alone gives WebGL2 too (unlike 2026-11-28
  without 3D); **both together give none**. So the override alone is the one that worked in
  both configurations; the desktop app uses it when it restarts itself (#423).
  **verified**: own test, 2026-12-04
- `performance.now()` has 1 ms resolution in WebKitGTK (all latencies come in whole
  milliseconds); Chromium gives 0.1 ms. **verified**: own measurement, 2026-11-11
- Start-up of the desktop app: `setup` runs about 250–350 ms after process start; the page's
  script starts about 0.6 s later; process start to the first drawn page ≈ 1.0 s for both the
  benchmark song and the monster (the import runs in parallel with the webview's start).
  **verified**: own measurement, 2026-11-11
- Memory (private, demo song): app process 50 MB, `WebKitWebProcess` 186 MB,
  `WebKitNetworkProcess` 22 MB. **verified**: `/proc/PID/smaps_rollup`, 2026-11-11
- The software rendering is expensive: in the installed `.deb` with a song open (18 min, owner
  check #248), the web process spent ~410 s CPU in six `llvmpipe` threads plus ~50 s in
  `SkiaGPUWorker` and ~40 s in the threaded compositor, about 0.4 of the VM's 6 cores on
  average and all of them in bursts. The owner saw a laggy UI. **verified**: per-thread CPU
  times from `ps -L`, 2026-11-28

### WebKitGTK behaviour found by driving the app (2026-11-20)

All **verified**: own test in the cloud container (Ubuntu 24.04, WebKitGTK 2.52.6, Xvfb,
openbox, real X events from xdotool), 2026-11-20.

- `navigator.clipboard.readText()` is refused (`NotAllowedError`), also right after a real
  click; `writeText()` works (the text is on the X clipboard as `UTF8_STRING`,
  `text/plain`, plus `org.webkitgtk.WebKit.custom-pasteboard-data`). We read it with
  `arboard` in a command instead. Shift+Tab: see [keyboard-layouts](keyboard-layouts.md).
- Pop-out windows (`window.open` answered with `on_new_window`) work; a window manager close
  (`WM_DELETE_WINDOW`, Alt+F4) docks the panel back. `xdotool windowclose` is not a close: it
  destroys the X window and GTK aborts the whole app (`BadWindow`). Test with Alt+F4 or the
  close button.
- With an X11 clipboard and no clipboard manager (bare Xvfb), the clipboard is empty once the
  app that copied quits. Desktops run a manager that keeps it.
- `tauri-driver` 2.1.0 (`cargo install`) with `WebKitWebDriver` (Ubuntu package
  `webkit2gtk-driver`) reads the DOM and runs scripts in every window (`/window/handles`).
  While a session is attached, the app doesn't exit when its last window closes. xdotool
  `search --name` misses titles with non-ASCII characters (an en dash); `getwindowname` reads
  them. The page's offset on screen is easiest measured from a real `mousemove`.
- Audio without hardware (a PulseAudio null sink, recorded with `parec`):
  [audio-devices-and-latency](audio-devices-and-latency.md).

### WebKitGTK input differences from Chromium (2026-11-28)

All **verified**: bare test page in a WebKitGTK 2.52.6 `WebView` (Python gi, WebKit2 4.1)
under Xvfb, real X events from xdotool, 2026-11-28. Chromium-based tests don't see these.

- **Vertical range inputs don't work.** `<input type=range>` made vertical with
  `writing-mode: vertical-lr` (with or without `direction: rtl`): with `appearance: none` any
  press sets the value to the minimum and dragging never changes it; with the native look no
  `input` event fires at all. A horizontal range works, and so does one rotated with
  `transform: rotate(-90deg)`. This broke the mixer faders (#319).
- **Shift+wheel swaps the axes:** a vertical wheel step with Shift arrives as `deltaX = ±46`,
  `deltaY = 0` (`deltaMode` 0, `shiftKey` true). Code that reads only `deltaY` under Shift
  gets nothing (the score's Shift+wheel, #320). Without Shift: `deltaY = 46`.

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

### The `desynchronized` canvas hint (#516, 2026-12-11)

- `getContext(…, { desynchronized: true })` makes the canvas skip the usual DOM update path
  (low latency, meant for pen input). Chromium clears a WebGL canvas between frames
  (`preserveDrawingBuffer: false`), so the display can show the buffer while it is empty and
  the canvas flickers. Google's example pairs the hint with `preserveDrawingBuffer: true`.
  **reported**: [Low-latency rendering with the desynchronized hint](https://developer.chrome.com/blog/desynchronized),
  read 2026-12-11
- The score canvas had the hint since spike S2. In the Windows desktop app (WebView2 158) the
  score went white for a frame or two now and then during playback, the only time it is drawn
  every frame. The hint is gone (#516). Edge 158 with the GPU (ANGLE D3D11), against
  `tools/devserver`, did **not** show it: 0 white frames in 712 and 814 screen captures at
  ~50 fps (GDI `CopyFromScreen`). So the browser isn't a stand-in for this one; check in the
  app. **verified**: own test, 2026-12-11

### Browser keys and the page context menu (#101, 2026-11-26)

- wry 0.57.2 has `WebViewBuilderExtWindows::with_browser_accelerator_keys` and
  `with_default_context_menus`, both default `true` ("WebView2's default behavior"), and sets
  them as `ICoreWebView2Settings3::SetAreBrowserAcceleratorKeysEnabled` and
  `SetAreDefaultContextMenusEnabled`. tauri-runtime-wry 2.12.3 never calls them, and
  `tauri::WebviewWindowBuilder` 2.12.5 has no such option. It does have
  `zoom_hotkeys_enabled` (default `false`), which wry maps to `SetIsZoomControlEnabled` and
  `SetIsPinchZoomEnabled`: Ctrl+wheel and Ctrl+± page zoom are already off in WebView2.
  **verified**: wry `src/lib.rs`, `src/webview2/mod.rs`; tauri `src/webview/*.rs`,
  2026-11-26
- Workaround: `WebviewWindow::with_webview(|w| w.controller().CoreWebView2()?.Settings()?
  .cast::<ICoreWebView2Settings3>()?.SetAreBrowserAcceleratorKeysEnabled(false))` (crates
  `webview2-com` 0.39 and `windows-core` 0.62, already in the tree through wry). Compiles for
  `x86_64-pc-windows-msvc` (checked in a scratch crate; the desktop app itself can't be
  checked for Windows on Linux, its `amp` C++ build needs MSVC). Not run on Windows yet.
  **verified** (compiles), 2026-11-26
- Microsoft: with `AreBrowserAcceleratorKeysEnabled` = FALSE, WebView2 disables "all
  accelerator keys that access features specific to a web browser": Ctrl+F/F3, Ctrl+P,
  Ctrl+R/F5, Ctrl+Plus/Minus, Ctrl+Shift+C/F12 (devtools), Back/Forward/Search keys. Not
  disabled: Home/End/Page Up/Down, Ctrl+X/C/V, Ctrl+A, Ctrl+Z. `AcceleratorKeyPressed` still
  fires for all; the change applies "after the next navigation". Default TRUE.
  **verified**: [ICoreWebView2Settings3](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings3),
  page dated 2026-10-19, read 2026-11-26
- Whether the page still gets keydown for a disabled accelerator is not stated there; we
  assume it does (the setting only stops the browser action). **unverified**
- Because it would also switch off the devtools keys, Taktloft sets it in release builds only
  (release builds have no devtools anyway); the UI's capture listener
  (`ui/src/browserkeys.ts`) calls `preventDefault` on the same keys and on `contextmenu`
  outside text fields, which also covers debug builds, the first navigation and WebKitGTK
  (whose page menu has Back, Forward, Stop, Reload, Inspect). Chromium honours
  `preventDefault` for F5, Ctrl+R/P/F in a page. **reported** (common knowledge, not
  re-checked on WebView2 or WebKitGTK), 2026-11-26

### NSIS installer hooks (for #383; read 2026-12-03)

Source: the `tauri-bundler` 2.10.4 crate (the version `@tauri-apps/cli` 2.12.4 pins), its
`installer.nsi`, read from static.crates.io on 2026-12-03 (GitHub wasn't reachable from the
session). Verified from the source; **not yet tried in a real Windows install**: makensis
wasn't available.
- **Config:** the hooks file is set with `bundle > windows > nsis > installerHooks`. It is
  included at line 36 of `installer.nsi`, after `MUI2.nsh` and before the pages.
- **Macros:** `NSIS_HOOK_PREINSTALL`, `NSIS_HOOK_POSTINSTALL`, `NSIS_HOOK_PREUNINSTALL` and
  `NSIS_HOOK_POSTUNINSTALL`.
- **Welcome page:** it has only a PRE function, and is skipped in passive installs. A checkbox
  on it therefore needs our own code, and passive or silent installs never see it.
- **Uninstall:** with "delete app data", the uninstaller removes `$APPDATA\<identifier>`. That
  includes a private plugin folder kept there.
- **NSIS version:** 3.13, downloaded from tauri-apps/binary-releases. `nsExec` isn't on Tauri's
  list of signed plugins (relevant once the installer is signed).

## Open questions

- Check on Windows that a release build with the accelerator keys off still passes F5, Ctrl+R
  etc. to the page and that the context menu is gone (#101).


- Code signing: the installers are unsigned, so Windows SmartScreen warns. Options and costs
  are in [windows-code-signing](windows-code-signing.md) (2026-12-12); Tauri's `signCommand`
  there is still unverified.

- Whether WebKitGTK's 2 ms edit round trip can be lowered (transport; or moving edits to a
  channel). Not needed for the budget so far.

## Changelog

- 2026-11-11: created in spike S2 (Tauri app, IPC and WebKitGTK measurements)
- 2026-11-13: WebView2 on Windows (IPC, keystroke, start-up, memory per process)
- 2026-11-16: installers (Tauri CLI, resources, resource folder, Linux bundles, NSIS); summary
  brought up to date (WebView2 was measured on 2026-11-13)
- 2026-11-19: linked to docking-layout-and-windows
- 2026-11-20: `.deb` file associations (template and MIME file); WebKitGTK clipboard,
  pop-out close, test harness (Xvfb, xdotool, tauri-driver, PulseAudio)
- 2026-11-26: browser keys and the page context menu (#101): what Tauri, wry and WebView2
  offer, and the workaround
- 2026-11-28: WebKitGTK input differences (vertical range inputs, Shift+wheel axes);
  llvmpipe's CPU cost in the installed app (owner check #248; #319, #320); WebGL2 under Xvfb
  needs `MESA_LOADER_DRIVER_OVERRIDE=llvmpipe`
- 2026-12-03: NSIS installer hooks in tauri-bundler 2.10.4 (#383)
- 2026-12-04: dispatching commands by name with a custom `invoke_handler` (#375)
- 2026-12-04: VM with 3D on: no WebGL2 from Mesa's `svga` driver, which killed the UI (#423);
  which Mesa variables bring software rendering back (the 2026-11-28 finding about
  `LIBGL_ALWAYS_SOFTWARE` holds only without 3D); summary updated
- 2026-12-11: the `desynchronized` canvas hint and the playback flicker in WebView2 (#516)
- 2026-12-14: linked [tauri-updater](tauri-updater.md) (in-app updates, #252); the note itself was not changed.
