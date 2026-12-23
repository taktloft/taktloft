<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0004: Layout and rendering (spike S2): columns per master bar, time-aligned spacing, binary display lists, WebGL2 with an MSDF atlas

- **Status:** accepted for the architecture, 2026-11-11. Measured on the Linux development VM
  (WebKitGTK in the desktop app, and Chromium as a stand-in for WebView2), both drawing in
  software because the VM has no 3D acceleration, and on the Windows test machine (WebView2,
  a real GPU, a German keyboard) on 2026-11-13: every exit criterion is met on both.
- **Spike:** S2 (plan §17)
- **Code:** `crates/layout` (new), `crates/engine` (new), `apps/desktop` (new, Tauri), `ui/`
  (new, TypeScript), `tools/devserver` ([README](../../tools/devserver/README.md)),
  `tools/layoutbench` ([README](../../tools/layoutbench/README.md))

![The demo song, light theme](0004/demo-light.png)

## Context

S2 decides whether the input-lag promise holds: a keystroke on screen in < 8 ms (p99), on the
benchmark song and the monster, and the first page within the open budgets (plan §16). Exit
criteria (§17): first page and keystroke latency within budget on the Windows test machine and
on Linux; shortcuts work on QWERTZ. Scope: a horizontal layout with time-aligned spacing
(§11), a WebGL renderer in a Tauri app, one edit (change a fret), a light and a dark theme.

S1 left one question for S2 (ADR 0003): who reads the read model, and from which thread.

Facts used here, with sources: [`knowledge/tauri-webview.md`](../../knowledge/tauri-webview.md),
[`knowledge/msdf-glyph-atlas.md`](../../knowledge/msdf-glyph-atlas.md),
[`knowledge/music-fonts.md`](../../knowledge/music-fonts.md),
[`knowledge/keyboard-layouts.md`](../../knowledge/keyboard-layouts.md),
[`knowledge/ui-tooling.md`](../../knowledge/ui-tooling.md).

## Decisions

1. **The engine is a crate, the shells are thin.** `crates/engine` owns the document
   (S1) and the layout and speaks a binary protocol (decision 6). The desktop app
   (`apps/desktop`, Tauri 2.12) passes messages through Tauri's IPC; `tools/devserver`
   passes the same messages over HTTP, so the same UI runs in a browser for tests and
   measurements. Nothing in the engine knows about Tauri. This is plan §7's split.

2. **The horizontal view is one system cut into columns, one per master bar.** A column holds
   everything between two master bar lines on all staves, x relative to its left edge; the UI
   places columns from an array of offsets. An edit lays out its column again (a local bar
   of a meter region: the region's columns); the columns after it only move. The horizontal
   view needs no system breaking, so plan §11's steps 3–5 wait for page view.

3. **Time-aligned spacing** (plan §11, step 2). Inside a column, x belongs to **events**:
   the onsets of all beats of all staves, and the bar lines of meter regions. Between two
   events the space is `4.5 sp × (duration in quarters)^0.6`; then a forward pass pushes each
   event right until nothing on any drawn staff collides (left and right extents per beat:
   accidentals, noteheads, dots, flags, fret numbers). A region's local bar that crosses a
   master bar line gets no line there; its own bar lines fall between the master grid's beats
   by time (picture below). An overfull bar keeps its beats: the column widens and the bar
   line turns red (plan §9, rule 4). Without regions this is ordinary bar-by-bar spacing.

   ![Guitar 2 plays 7/8 against 4/4](0004/meter-region.png)

4. **Engraving for the spike.** Tab (fret numbers that cut the string lines, rhythm below
   with stems, beams, flags and dots), standard notation for fretted instruments (written an
   octave up, with the "8 below" clef) and pitched ones, and drum notation (crossed heads for
   hi-hats and cymbals). Noteheads with seconds on the other side of the stem, accidentals
   that remember the bar, ledger lines, stem directions per beam group, beams with slope and
   secondary beams and beamlets, flags, rests, dots, tuplet numbers on beamed groups, clefs,
   key and time signatures, bar numbers, section names.
   Since the notation pass (2026-11-16): repeats and endings, jump texts, ties and slurs (curves made of quads), hammer-on and pull-off arcs, slides, tuplet brackets, grace notes and common techniques in lanes above the staff. Since the notation polish (2026-11-17): tremolo picking (slashes on stems, also on tab rhythm stems), trills, slap/pop/tap, fades and whammy bar dips (`model::BeatMarks`, new lanes), and a basic skyline: `Layout::new` estimates how far each song's notes reach beyond the lines (`notation::pitch_reach`) and gives the staff that much room, bar numbers move above ledger lines, labels of a lane are spread so they don't overlap, section names are cut short before the next section, and directions get a second row. That room is the horizontal view's; the page view stacks each system by its own skylines (below, #167). Ties and slurs rise over the other voice's notes. Not yet: fermatas, wide vibrato, wah-wah, fingering (the importer skips them).

5. **Display lists made for the GPU.** Two item kinds, each one GPU instance: a **glyph**
   (16 bytes: x, y, size, glyph number, colour role) and a **quad** (24 bytes: two points,
   thickness, colour role, kind: line, beam or rectangle). Units are staff spaces, so zoom is
   a uniform scale. Colours are **roles** (ink, staff line, tab number, background, …): the
   UI maps them to the theme, so switching between light and dark needs no new layout. Each
   column's items are **sorted by drawn staff** (a stable counting sort), with the start of
   every staff's band, so the UI draws only the staves in view (plan §11: only visible parts
   are drawn). Next to the items, a column carries its **hit-test data**: bars, beats (x and
   extent) and notes (string, fret, y in standard notation and in tab), each with its ID.

6. **A binary protocol, no JSON.** Updates (engine → UI): a header (flags, timings), on a
   new view the staves and track names, the column offsets, then per column its band
   starts and its five arrays, every section aligned to four bytes so the UI views the arrays
   as typed arrays and hands them to `bufferData` without touching items. Edits (UI →
   engine): a 52-byte command naming staff, bar, beat and note by ID (plan §9, rule 1).
   Tauri commands return raw bytes (`tauri::ipc::Response`) and take raw bodies
   (`InvokeBody::Raw`). Format in `crates/engine/src/protocol.rs`.

7. **Threads.** The engine is a plain struct behind a mutex. Edits run as a synchronous Tauri
   command on the main thread (one hop less); the view, column batches and the atlas run on
   worker threads. Layout runs in the engine, on the thread that holds the document, right
   after the edit: re-laying out a column costs 0.06 ms (benchmark song) to 0.23 ms (monster,
   52 staves) at the median, so nothing needs to share the read model between threads (S1's
   open question).
   Larger batches of columns are laid out in parallel with scoped threads over `&Score`.

8. **Lazy loading.** The first page asks for the columns that fill the screen (0.5 ms of
   layout on the benchmark song, 1.9 ms on the monster). The UI then fetches the rest in the
   background in batches of about 128 KB, after any queued edit; columns not laid out yet
   count with an estimated width, so the scroll range exists from the start. Batch size
   matters: with 860 KB batches an edit typed during loading waited up to 11 ms behind one.

9. **Glyphs from an MSDF atlas made at build time.** Bravura 1.482 for music, Noto Sans
   SemiBold for tab numbers and text, both SIL OFL, committed unchanged in
   `crates/layout/fonts/` with their licences. `crates/layout/build.rs` turns the 67 SMuFL
   glyphs and the Latin-1 characters into multi-channel signed distance fields with `fdsm`
   (pure Rust, MIT) and packs them into a 1024 × 512 RGB atlas (16 px per staff space, range
   4 px). Generating takes about a second, so it can't happen when the app starts. The atlas
   is a graphic made from the fonts, not a modified font (OFL FAQ 1.1). The glyph list is one
   file included by both the build script and the crate, so numbers can't drift. Glyph
   metrics for layout come from the same build step.

10. **Renderer: WebGL2,** two instanced draw calls per visible column (quads, then glyphs),
    plus the staff lines, which the UI draws itself across the visible range, and the cursor.
    Glyphs use msdfgen's shader (median of three channels, range in screen pixels computed per
    instance); lines and beams smooth their edges in the shader, and lines thinner than a
    pixel are drawn one pixel wide and fainter, so staff lines don't flicker when zooming.
    Drawing a staff band moves the instance attribute pointers (WebGL2 has no base instance).
    WebGPU waits until WebKitGTK has it.

11. **Shortcuts on the character, not the key position.** A shortcut matches
    `KeyboardEvent.key`, so Ctrl+Z is the key labelled Z on QWERTY, QWERTZ and AZERTY; layouts
    without Latin letters fall back to `code`. Ctrl+Alt is never a shortcut with a character
    or digit: on Windows that is how AltGr is commonly reported, and AltGr types @ € { [ ] } \ ~ |
    on QWERTZ (WebView2 reports it as its own AltGraph key, after a synthetic Ctrl keydown;
    checked 2026-11-13). With a named key (Insert, the arrows) it is allowed, because AltGr
    types nothing there on any layout: Ctrl+Alt+Insert inserts a bar after the cursor, as the
    owner decided for Guitar Pro parity (#334, 2026-12-01). Symbols match as characters ("+" is
    its own key on QWERTZ, Shift+= on QWERTY). Two digits within 600 ms make one fret number,
    as in Guitar Pro. Edits are queued and run one after another, each on the state the
    previous one left, so fast typing never drops or reorders keys (plan §5.1).
    (`ui/src/input.ts`.)

12. **Measuring a keystroke.** From the key event's timestamp to the end of the draw call
    that shows the change ("drawn"), which is what the 8 ms budget is held against. The next
    animation frame after that ("frame") is reported too: it adds waiting for the screen's
    next refresh, which is up to 16.7 ms at 60 Hz and isn't ours to win. What the compositor
    and the screen add after that can't be seen from JavaScript; a camera or Typometer test
    would. The benchmark types through the real key handler (synthetic events) into the notes
    in view, waiting for each frame; `--keyboard-test` checks real keys.

13. **UI stack for now:** TypeScript (`tsc` 7) and Vite 8, no framework: the spike is a
    canvas and a toolbar. The framework for panels (plan §8) and the message catalog library
    (§18.1) are chosen in M1; until then `ui/src/i18n.ts` is a small catalog with English and
    German, so no user-visible text is hard-coded. Themes follow the system until the user
    picks one.

## Results

Measured on 2026-11-11 on the machine of ADR 0001 (KVM virtual machine, 4 vCPUs of an AMD
Ryzen 7 3800X, rustc 1.99.1, release builds), **without 3D acceleration**: WebKitGTK 2.52.6
draws through Mesa's software renderer, Chromium 156 through SwiftShader. The VM's display
refreshes at 60 Hz. WebKitGTK's clock has 1 ms resolution.

**The engine** (`layoutbench`, 2,000 fret changes spread over the song):

| | Benchmark song | Monster | Budget (§16) |
|---|---|---|---|
| Staves drawn (standard + tab, drums) | 13 | 52 | |
| Items | 53 k glyphs, 101 k quads | 415 k glyphs, 808 k quads | |
| Open: import + document (S0, S1) | 17 + 22 ms | 82 + 169 ms | |
| First screen (200 staff spaces) | 0.5 ms, 91 KB | 1.9 ms, 362 KB | |
| Whole song laid out (4 cores / 1 core) | 7.8 / 21.5 ms | 63 / 165 ms | 500 ms / 3 s |
| All columns as one message | 4.6 MB | 36.4 MB | |
| Fret change in the engine: median / 99 % | **74 / 167 µs** | **268 / 437 µs** | 8 ms, everything included |
| … of which layout / document / encoding (median) | 57 / 9 / 6 µs | 233 / 13 / 19 µs | |
| Answer to an edit | 16 KB | 62 KB | |

**The desktop app on WebKitGTK** (Tauri IPC; 1,000 keys after all columns arrived):

| Key event → … (ms) | Benchmark song: median / 99 % / max | Monster: median / 99 % / max |
|---|---|---|
| engine's answer received | 2 / 3 / 5 | 2 / 4 / 13 |
| UI's own part (decode, upload, draw) | 2 / 3 / 3 | 2 / 3 / 4 |
| **frame drawn** | **3 / 5 / 7** | **4 / 6 / 15** |
| next animation frame (60 Hz) | 16 / 34 / 77 | 16 / 27 / 38 |
| engine time inside it (µs) | 278 / 476 | 516 / 841 |

The engine takes two to three times longer in the app than alone: the VM's four cores are
shared with software rendering. An IPC round trip costs about 1 ms for anything up to
~190 KB and 4 ms for 750 KB (`--bench-ipc`).

**Chromium** (devserver, HTTP instead of IPC, SwiftShader): the UI's own part of a keystroke
is 0.7 ms median and 1.6–2.0 ms at 99 % on both files; the HTTP round trip (2.5–2.8 ms
median) is the test harness, not the app. Scrolling: the UI's work per frame is 0.2 ms, but
SwiftShader needs up to 50 ms for every tenth frame on both songs.

**First page** (desktop app on WebKitGTK):

| | Benchmark song | Monster | Budget (§16) |
|---|---|---|---|
| Open the file (import + document, in parallel with the webview's start) | 50 ms | 309 ms | |
| Page script running → first page drawn | 42 ms | 51 ms | |
| **Import → first page** (the two above) | **≈ 90 ms** | **≈ 360 ms** | 500 ms / 1.5 s |
| Process start → first page (cold start) | 0.96 s | 0.96 s | (none yet) |
| All columns arrived (background) | 0.36 s | 1.6 s after the page started | 500 ms / 3 s (full layout) |

**Memory** (private memory, `smaps_rollup`, after loading): the demo song (32 bars) already
needs 50 MB in the app process, 186 MB in WebKit's web process and 22 MB in its network
process. The benchmark song adds 22 + 25 MB, the monster about 165 + 100 MB (its document is
128 MB, S1). In total about 300 MB for the benchmark song and 520 MB for the monster, against
budgets of 150 MB and 500 MB; most of it is the webview's baseline in this VM.

**Keyboards:** `ui/scripts/keyboard.mjs` sends what German QWERTZ, French AZERTY and Russian
layouts produce into Chromium (18 cases: Ctrl+Z on physical Y, Ctrl+Y on physical Z, AltGr as
Ctrl+Alt typing @ and { without effect, Ctrl++ on its own key, digits with Shift on AZERTY,
Ctrl+Я, numpad); all pass and CI runs it. With real key presses through X11 on the German
layout (`setxkbmap de`, `xdotool`, `--keyboard-test`), WebKitGTK reports Ctrl+Z as `z` on
`KeyY` and the app undoes; Ctrl+Y redoes, Ctrl++ and Ctrl+- zoom, AltGr+Q/7/Z type @ { ←
and do nothing else.

![Dark theme, zoomed in](0004/demo-dark.png)

**Windows (2026-11-13).** Windows 11, Ryzen 7 3800X, GeForce RTX 2070 SUPER, 1920×1080 at
100 % and 60 Hz, WebView2 157 (ANGLE on Direct3D 11), the CI release build. Part 2 of the
[Windows test session](../windows-test-session.md).

| | Demo song | Benchmark song | Monster | Budget (§16) |
|---|---|---|---|---|
| Key event → engine's answer received (median / 99 %) | 2.1 / 2.7 ms | 2.1 / 2.7 ms | 2.7 / 3.1 ms | |
| **Key event → frame drawn** (median / 99 % / max) | 2.5 / **3.1** / 4.4 ms | 2.5 / **3.1** / 3.6 ms | 3.1 / **3.9** / 4.5 ms | 8 ms p99 |
| Next animation frame (60 Hz screen) | 16.5 / 16.7 ms | 16.6 / 16.7 ms | 16.5 / 16.6 ms | |
| Engine time inside it (median / 99 %) | 180 / 266 µs | 223 / 315 µs | 427 / 559 µs | |
| Open the file (import + document) | 3 ms | 50 ms | 341 ms | |
| **Import → first page** | – | **≈ 90 ms** (open + 40 ms from page script to drawn) | **≈ 360 ms** (drawn 16 ms after the open finished) | 500 ms / 1.5 s |
| Process start → first page (cold start) | 0.59 s | 0.61 s | 0.70 s | (none yet) |
| All columns arrived (background) | 0.25 s | 0.39 s | 1.28 s | 500 ms / 3 s |
| Memory, active private working set, app + WebView2 (6 processes) | – | **135 MB** (30 + 105) | **318 MB** (163 + 155) | 150 / 500 MB |

IPC round trips through WebView2: about 1 ms up to 12 KB, 1.4–2.8 ms at 28–190 KB, 7 ms
median (12 ms p99) for the monster's 750 KB. The engine alone (`layoutbench`): fret change
88 / 189 µs (median / 99 %) on the benchmark song, 309 / 542 µs on the monster; whole song laid
out in 4.8 / 36 ms on 16 threads.

- **Look and feel** (owner): the music is sharp and complete at every zoom, theme follows
  Windows, scrolling is smooth, typing feels instant. Nothing looked wrong.
- **Keyboard** (`--keyboard-test`, German layout, real keys): all nine steps did what they
  should. Ctrl+Z arrives as `z` on `KeyY` and undoes, Ctrl+Y as `y` on `KeyZ` and redoes,
  Ctrl++ (`BracketRight`) and Ctrl+- (`Slash`) zoom. AltGr arrives in WebView2 as its own key
  (`AltGraph`, `altGraph` true, `ctrl` and `alt` false) after a synthetic `ControlLeft`
  keydown; AltGr+Q and AltGr+7 type @ and { and trigger nothing.

## Exit criteria

- **Keystroke latency, Linux: met.** Key event to frame drawn: 5 ms (benchmark song) and
  6 ms (monster) at the 99th percentile in the desktop app, budget 8 ms. The engine's share
  is 0.2–0.8 ms; most of the rest is WebKitGTK's IPC (≈ 2 ms) and drawing in software.
- **First page, Linux: met.** About 90 ms (benchmark song) and 360 ms (monster) from import
  to first page, budgets 500 ms and 1.5 s. Cold start of the app is about 1 s, dominated by
  the webview starting (no budget for that yet; see below).
- **QWERTZ, Linux: met,** with real keys on WebKitGTK and with simulated QWERTZ, AZERTY and
  Russian layouts in Chromium.
- **Windows: met** (2026-11-13). Keystroke to frame drawn 3.1 ms (benchmark song) and 3.9 ms
  (monster) at the 99th percentile; import to first page about 90 / 360 ms; QWERTZ with real
  keys, AltGr never a shortcut. Memory is also within budget there (135 / 318 MB).

## Consequences and open points

- **The transport costs more than the engine.** On WebKitGTK an edit's round trip is about
  2 ms, a quarter of the budget, against 0.1–0.5 ms in the engine. WebView2's IPC is the
  number to get from Windows. If it is worse, the answer to an edit can shrink (send only
  the staff bands that changed: a monster edit sends 62 KB for one changed staff), or edits
  can move to a channel.
- **Frame timing is the screen's.** At 60 Hz the next frame comes up to 16.7 ms after the
  draw; at 120 Hz half of that. Nothing to win in our code; worth stating in the handbook's
  performance claims.
- **Cold start is the webview's.** About 1 s from process start to the first page on the VM
  and 0.6–0.7 s on Windows, of which our part (open the file, lay out, draw) is under 0.4 s
  and runs in parallel. A cold-start budget of 1 s (process start to first page, benchmark
  song) would fit both; proposed for §16.
- **Memory: within budget on Windows, over on the Linux VM.** WebView2 needs 105–155 MB
  where WebKitGTK on the VM needed ~260 MB, so the app comes to 135 MB (benchmark song) and
  318 MB (monster) on Windows against 300 / 520 MB on the VM. Ours: the document (S1), the
  laid-out columns kept in Rust (~30 MB), and the hit-test data as JavaScript objects (could be
  typed arrays). Nothing to do now; watch the benchmark song's 135 MB against its 150 MB.
- **Scrolling:** smooth on Windows to the owner's eye, at 60 Hz. The 120 fps budget is
  still unmeasured: the test machine's screens run at 60 Hz, and the app has no frame-time
  benchmark for scrolling yet.
- **Everything is laid out eagerly in the background,** 36 MB for the monster. Fine at this
  size; a window of columns around the viewport would cap memory if it matters.
- **Song tabs (2026-11-27).** Switching tabs used to start the view over: the UI dropped every
  column and the engine sent the whole song again in the background, although the parked
  engine still had its layout. On a synthetic song of 1,600 bars × 12 tracks (the demo
  repeated; Chromium against the devserver, release build) switching to it took ≈ 150 ms until
  drawn and ≈ 810 ms until all columns were back. Now the UI keeps the columns (and their GPU
  buffers) of songs in the back, up to 96 MB, the song left longest ago going first; on the way
  back it asks with `view(…, keep = generation)` and `Engine::resume` answers without a reset
  if that view is still current (same generation and mode, in the page view the same width).
  All columns are there ≈ 190 ms after the click. A song showing some of its tracks no longer
  gets a new view on every switch either. What is left on the way: the host's switch (≈ 45 ms
  of it a deep copy of the score for the player, `Workspace::for_player`) and the panels
  rebuilding for the song (≈ 45 ms). `Player::prepare` no longer compiles the whole song to
  find the instruments (≈ 115 ms on that song, with the player locked).
- **Text outside Latin-1** (section and track names, lyrics in other scripts) has no glyphs in
  the atlas yet and shows "?". M1 decides: glyphs generated on demand in the engine, or text
  drawn another way.
- **Layout needs no cache yet.** Plan §11 proposed caching bar layouts by content hash;
  laying out a whole column again is fast enough. **Page view (2026-11-16):** still no cache
  of bar layouts: the natural columns are the cache; a width change breaks again (cheap) and
  lays out only the stretched columns of the systems in view.
- **Page view (M1, 2026-11-16).** `Layout::set_page(width)` cuts the columns into systems by
  total fit on their natural widths (next point; all columns are laid out first; the benchmark
  song takes 13 ms, the monster 58 ms in release builds, against 0.7 and 3 ms for the
  horizontal first screen), then justifies each system: a column's **fixed** part (what is
  before its first event: signatures, padding) stays, everything after it is stretched by the
  system's `scale` (≤ 2, last system ≤ 1.3). A stretched column is laid out again with that
  factor on demand (`ensure_shown`, ~0.1 ms each) for the systems the UI asks for; the
  natural columns stay as they are. A system after the first starts with a **start column**
  (opening bar line, clefs, the key of the previous bar; the volta line if an ending goes
  on), sent with the system's first column under the index `START | column`. The update's
  offsets are x within the system, followed by a table of systems (version 3). An edit
  lays out its column again, then `rebreak`; the engine answers with the changed columns the UI holds
  (`sent`). The playhead's x is inside the stretched system; the UI finds the system from
  the bar. Edit in page view: median 0.7 ms (benchmark) and 2.9 ms (monster), against 0.35
  and 1.7 ms horizontally. The UI shows a continuous vertical scroll; paper pages, margins
  and page breaks (plan §11 step 5) belong to printing in M4.
- **System breaking is a total fit (#168, 2026-12-23).** `breaking.rs`: the breaks with the
  least sum of costs over the song, a system's cost being the square of how much it is
  stretched; a last system that is nearly empty costs too, so it isn't left with a lonely bar.
  Dynamic programming over the bar lines in whole numbers, so a change continues from the
  changed bar and stops as soon as the rest of the table would come out the same; a property
  test compares that with breaking afresh. Systems before the edit can change too, if the
  whole gets better. A `BreakRule` per bar line (free, always, never) is where manual breaks
  and "N bars per system" (#147) plug in.
- **Vertical layout per system (#167, 2026-12-23).** Columns are laid out once, with every mark
  where the song-wide layout has it, and say which **row** of which staff each item belongs to
  (`rows.rs`). `placement.rs` reads each row's skyline (how far it reaches up and down per
  staff space) from the natural columns of a system, stacks the rows outwards from their
  staff and the staves below each other, and gets a `Placement`: a shift per row, the staves'
  tops and the height. Sending a column applies the shifts, so a system whose heights change
  is sent again but not laid out again. The update (version 8) has each system's height and
  staff tops; the UI only stacks the systems (`ui/src/view/systems.ts`).
  - *A row is one straight line per system:* "P.M.", chord names and words stay aligned, as in
    printed music, also where one bar alone would allow less.
  - *The horizontal view* is one endless system: were it stacked by its skylines, the staves
    would move with every high note typed. It keeps the song-wide places, and only where marks
    really collide the rows and staves beyond move outwards, by whole staff spaces, and never
    back until the song is opened again (`fit_line`). A song is checked once its last bar is
    loaded, not bar by bar.
  - *An edit can change much of a long song* (breaks ripple; the line's staves move). One
    answer holds the nearest columns (`RESEND_STAVES`) and names the others the UI holds as
    dropped; it asks for them when they come into view.
- **Not done in S2:** the engraving listed in
  decision 4, mouse selection beyond placing the cursor, the playback cursor, the engine in
  WebAssembly (the web viewer, 2a). The spike's app shows the demo song or a file given on the
  command line. (Open dialog, drag and drop and the track list followed in M1, 2026-11-16.)
- **Spikes produce no handbook pages** (plan §18.1). The handbook starts with M1, together
  with the first user-facing release; the shortcut rules of decision 11 go into its keyboard
  reference then.
- **The desktop binary is 12 MB stripped** (109 MB with line tables, as release builds keep
  them for profiling).
- **Advisories:** three more "unmaintained" crates (ttf-parser and paste at build time only;
  proc-macro-error through Tauri's GTK 3 bindings on Linux) are exceptions in `deny.toml`.
