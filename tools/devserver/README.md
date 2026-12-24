<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# devserver

Developer tool from spike S2 ([ADR 0004](../../docs/adr/0004-layout-and-rendering.md)): serves
the built UI and the engine over HTTP on `127.0.0.1`, so the UI runs in a browser. Chromium is
the engine of WebView2, the webview of the app on Windows, so this is how the UI is tested and
measured on Linux without Windows: `ui/scripts/*.mjs` drive Chromium with Playwright. Not part
of the app.

```sh
cd ui && npm ci && npm run build && cd ..
cargo run --release -p devserver                 # the demo song
cargo run --release -p devserver -- song.gp      # a Guitar Pro 3–8 file (.gp, .gpx, .gp5, .gp4, .gp3); .tg, .mid, .mscz, .musicxml and .mxl work too
cargo run --release -p devserver -- --port 8400 --ui ui/dist
```

Then open `http://127.0.0.1:8317/`. URL parameters: `?bench=1000` runs the keystroke
benchmark after loading, `?ipc` the round-trip benchmark, `?keyboard` the keyboard test (as
the desktop app's options); results go to the server's output as `report` lines.

Its routes are the commands of the table the desktop app uses too (`workspace::app`, #375),
with the same binary messages
(`crates/engine/src/protocol.rs`): `GET /api/atlas`, `GET /api/view?width=W`,
`GET /api/columns?from=A&to=B`, `POST /api/edit` (the 52-byte command), `POST
/api/report?kind=K`. It keeps one engine for all browser tabs: edits from one test run are
still there in the next, so restart it for a clean song.

Plain HTTP/1.1 with keep-alive on the standard library, one thread per connection. The HTTP
round trip (2–3 ms in Chromium on the VM) is not what the app pays: compare the UI's own part
(`draw`) across transports, not `response`.
