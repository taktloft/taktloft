# Knowledge vault

What we have learned from research, kept so it never has to be looked up twice: facts about
Guitar Pro and other competitors, file formats, audio and plugin standards, libraries,
licences, trademarks, prices, and our own measurements.

**Facts here, decisions in [`docs/PLAN.md`](../docs/PLAN.md), planned work in GitHub issues.** A
note says what is true and where we learned it. The plan says what we decided and links to the
note; the issues say what is still to do.

## How notes work

- **One note per topic**, named in kebab-case: `gpif-format.md`, `clap-plugin-hosting.md`,
  `trademark-search-eu.md`. Start from [`_template.md`](_template.md).
- **Extend before you add.** Search the vault first (`grep -ri <term> knowledge/`); if a note
  covers the topic, update it instead of starting a new one.
- **Every fact has a source and a date**: a link (or "own measurement", with the command or
  file) and the day it was checked. Prices, availability, release status and anything
  else that changes over time must always carry a date.
- **Mark how sure we are:**
  - **verified**: read in a primary source (official docs, spec, licence file, source code,
    our own measurement);
  - **reported**: from a secondary source (review, forum, blog, search-result summary);
  - **unverified**: seen once, needs checking before anything depends on it.
- **Record dead ends**: sources that blocked automated access, searches that found nothing,
  approaches that failed. They save the next session from repeating them.
- **When a fact changes**, correct it in place and add a dated line to the note's changelog.
  Don't keep outdated facts in the body.
- **Every edit is a review.** When you touch a note, read all of it: fix what is outdated, and
  if it has grown long or detailed beyond what matters, condense it to the relevant
  conclusions, figures, sources and dead ends (git history keeps the rest). Decide this
  yourself; note a condensing in the changelog.
- **Summarize, don't copy.** Short quotes are fine; no pasting of whole articles, docs or code
  from other projects (licences, §4.2 of the plan). Nothing private either: no content from
  `bench/corpus/` songs, no credentials.
- **Link related notes both ways.** When a note touches another note's topic, add it to the
  "Related" line of both. If two notes state the same fact, keep it, with its sources, in the
  note whose topic it is, and link to it from the other.
- **Keep the index below up to date**: one row per note.

## Index

| Note | Area | Summary | Updated |
|---|---|---|---|
| [trademark-gp-abbreviation](trademark-gp-abbreviation.md) | legal, naming | "GP" alone still risks a confusion claim from Arobas; private codename is fine | 2026-11-09 |
| [name-candidates](name-candidates.md) | naming, legal | **Chosen: Taktloft** (2026-11-09). Six shortlisted names, domains free (except Riffwerk .com); no trademark search yet; EUIPO fees; Taktile ruled out (Taktile GmbH mark, Korg taktile); Takt-name screen (Taktella, Taktpad, Taktfeld, Taktbox, Bandtakt clean); round 3: Sonara/Notora/Inkwell out, Notenloft/Bandklang/Taktloft/Klangtakt clean; TM screen: Taktella collides with TAKTELL (Wittner); file extension `.tlft` unused as far as found | 2026-11-20 |
| [guitar-pro-user-complaints](guitar-pro-user-complaints.md) | users, competitors | 16 recurring complaints from ~120 reviews; sounds and mouse editing top the list; speed rarely mentioned | 2026-11-09 |
| [guitar-pro-8-baseline](guitar-pro-8-baseline.md) | competitors | GP8 on the benchmark song: ~3.5 s to open, ~1 s per note edit | 2026-11-19 |
| [gp-file-format](gp-file-format.md) | formats | `.gp` = ZIP + GPIF XML (flat ID-linked lists, shared beats/notes, one bar per staff); GP6 `.gpx` (BCFZ/BCFS); GP5 binary layout incl. mix table changes (duration unit undefined in every reader); how each notation feature is stored (tuning, drums, bends, slides, marks, chord diagrams, lyrics, mixer start values, automations, RSE sounds and pickups, unverified); test files: alphaTab's (MPL-2.0); Ultimate Guitar's terms forbid it as a source | 2026-11-21 |
| [playback-order](playback-order.md) | notation, formats, audio | alphaTab's rules for repeats, alternate endings and D.C./D.S./Coda/Fine (55 test cases, all passed by `crates/playback`); alphaTab: tempo in steps, swing only on exact eighth pairs, grace length by group size; our tempo ramps and grace timing unverified against GP | 2026-11-16 |
| [groove-timing](groove-timing.md) | audio | Swing ratios fall with tempo (~69 % slow, towards straight when fast); MPC swing 50–75 % = our scale; laid-back/pushed ±10–25 ms is within measured ranges; snare-only shifts hurt groove; no figures for funk/hip-hop 16ths, hi-hat accents, bossa, reggae | 2026-11-21 |
| [rust-crates](rust-crates.md) | rust, tooling | Crates in use (S0: roxmltree, zip DEFLATE-only, thiserror, anyhow, clap; S3: cpal, rtrb, rustysynth, lewton, clack, vst3, x11rb, …; S1: loro (1.18 since 2026-11-19), ~140 crates, one "unmaintained" advisory (atomic-polyfill) ignored in deny.toml; S2: tauri 2.12 (~440 crates), fdsm and friends as build dependencies, three more advisory exceptions; S4: nam-rs, realfft), versions and licences; `time` name taken; cargo-deny options (0.21.0 works in cloud sessions); dependencies optimized in debug builds; roxmltree ≈ 9 ms for 1.3 MB; M1: audio_thread_priority (MPL-2.0), serde_json in docgen; Loro 1.18 adopted, drops `im`; M2: claxon, hound, flacenc (Apache-2.0) for the kit sampler | 2026-11-19 |
| [loro-crdt](loro-crdt.md) | collaboration, rust | Loro 1.18.0 (MIT; most numbers measured on 1.17.1): cost is per container and entry, so one value per beat (27 ms to build, 17 ms to open the benchmark song; per note property 10× slower); root containers by name merge, map children don't; `/` in names breaks compact snapshots; its undo manager takes 39–153 ms per step on the monster; snapshot 687 KB, one edit 145 bytes; a merge's ops are readable as JSON (overridden-change report); merging ~950 offline edits against ~470 takes 2.7 s on the monster, inside Loro's import; 1.18 adopted, drops `im`; newer encodings are refused cleanly (reported), 1.x read-compatibility unconfirmed | 2026-11-20 |
| [tauri-webview](tauri-webview.md) | platforms, rust, tooling | Tauri 2.12.5, raw-byte IPC, Linux prerequisites; WebKitGTK 2.52 on the VM: software rendering (llvmpipe ≈ 0.4 cores), IPC ≈ 1 ms, start ≈ 0.8 s; WebKitGTK breaks vertical range inputs, sends Shift+wheel as deltaX, refuses clipboard reads; WebView2: IPC 1–3 ms, keystroke ≈ 3 ms; installers (`.deb`, AppImage, NSIS), `.deb` file associations; driving the app under Xvfb (WebGL2 needs `MESA_LOADER_DRIVER_OVERRIDE=llvmpipe` on the VM); WebView2 browser keys off via `with_webview` (#101) | 2026-11-28 |
| [msdf-glyph-atlas](msdf-glyph-atlas.md) | notation, rust, tooling | fdsm 0.8 (MIT) makes MSDFs, ~1 s for 191 glyphs → build time; 258 glyphs in 1024×512 RGB; msdfgen's shader (median, screen px range ≥ 1) | 2026-11-11 |
| [music-fonts](music-fonts.md) | notation, legal | Bravura 1.482 (OFL, RFN "Bravura") and Noto Sans 2.015 (OFL); SMuFL code points, bounding boxes, anchors, engraving defaults; OFL FAQ: bundling allowed, a graphic made from outlines is ours, subsetting needs renaming; tremolo and trill glyph code points | 2026-11-17 |
| [keyboard-layouts](keyboard-layouts.md) | platforms, users | `key` = character, `code` = physical key named after US QWERTY; QWERTZ Ctrl+Z is `code` KeyY; AltGr = own AltGraph key on Linux and in WebView2 (after a synthetic Ctrl keydown on Windows; verified 2026-11-13); real X11 "de" test in WebKitGTK; Shift+Tab is "Unidentified" in WebKitGTK | 2026-11-20 |
| [ui-tooling](ui-tooling.md) | tooling | Vite 8.3.8, TypeScript 7.0.2 (native tsc), playwright-core 1.65 on Node 24; 16 npm packages, all GPL-compatible; Debian's Node can't run .ts; Solid works with TypeScript 7, Svelte's checker doesn't (needs TS 5/6); Paraglide JS 3 for messages (typed, plurals, silent empty build if its plugin path is wrong) | 2026-11-16 |
| [plugin-hosting](plugin-hosting.md) | plugins, rust, platforms | CLAP via clack-host 0.2 (crates.io), VST3 via raw `vst3` 0.3 bindings + own host objects; Linux run loop and X11 editors; Surge XT, Dragonfly, Airwindows work with editors on Linux (~2 % of a 128-frame block); Dragonfly's 32,768-frame spikes; DPF teardown order; Windows: 38 of 38 plugins with editors, ASIO chains, spikes of identical instances line up (3 Surge+Dragonfly per thread), Dragonfly ER editor won't close; 2026-11-17: as inserts in the app (one host thread owns the plugins, live add/remove without allocation, reverb tail measured on a null sink, where the Linux builds come from); plugin state save/restore (CLAP state stream, VST3 component state); 2026-11-20: instruments per track | 2026-11-20 |
| [audio-devices-and-latency](audio-devices-and-latency.md) | audio, platforms | cpal: WASAPI shared only (10 ms), ASIO for 128 frames, ALSA always on Linux; PipeWire quantum 1024 on the VM, smaller buffers xrun; app opens ALSA at 1024 and gets real-time priority via rtkit (#321: 221 → 5 xruns a minute on the VM); `pw-top` ERR isn't an xrun count; rtkit's watchdog; Studio 24c ASIO 16–2048; cpal's ASIO reports no xruns; audio_thread_priority 0.38; output latency from callback timestamps; null sink for container tests | 2026-11-28 |
| [soundfont-sf3](soundfont-sf3.md) | sounds, formats | SF3 = SF2 + Vorbis (flag 0x10, byte offsets, relative loops); rustysynth SF2 only; MuseScore General: 1,246 samples, 215 MB decoded, ~1.9 s on 4 cores; mirror files and pinned SHA-256; 2.6–2.8 s in the installed app on a busy 12-thread machine; pitch bend, RPN 0 and CC 11 (squared gain) in rustysynth; Windows download needs Schannel curl | 2026-11-27 |
| [sound-content-licences](sound-content-licences.md) | sounds, legal | What content we may ship: MuseScore General MIT (shipped with its licence file); MuldjordKit3 zip inspected (licence only in README.TXT) and shipped as the Taktloft Rock Kit with its CC-BY credit; drum kits: DrumGizmo kits and Naked Drums CC-BY-4.0 (MuldjordKit = rock/metal), Karoryfer CC0, AVL/Salamander CC-BY-SA-3.0 (not GPL-compatible); VCSL CC0; amp captures: `NAM_models` GPL-3.0, TONE3000 terms forbid bundling; cab IRs: Freesound CC0 4x12, Guitarix GPL-2.0+; 2026-11-25: per-family free instrument libraries (piano, strings, brass, winds, guitars, basses, mallets; CC0/MIT/CC-BY shippable, SA/NC/commercial not; no choir) | 2026-11-25 |
| [plugin-formats-and-free-plugins](plugin-formats-and-free-plugins.md) | plugins, legal | VST3/CLAP MIT (verified), ASIO GPLv3 option; six free plugin candidates, licences, latest releases and Linux builds (NAM: none); TONE3000 plugin MIT; NAM 0.7.13 can't load A2 models, newer Windows builds via Gateway (binary-only zip on Google Drive, little stated) or CI artifacts | 2026-11-19 |
| [dsp-amp-modelling](dsp-amp-modelling.md) | sounds, audio | Sources and licences behind the built-in DSP amp: Guitarix tube/tone stack (GPL-2.0+), Yeh/Smith, Guitarix cabinets; CC0 BG412S IR found but login-gated | 2026-11-16 |
| [nam-inference](nam-inference.md) | sounds, audio, rust | NAM core (C++), `nam-rs`, NeuralAmpModeler-rs give the same output (~1e-10); standard WaveNet per 128-frame block: nam-rs ~20 %, NAM core 7 % with the plugin's fast tanh (3.7 % AVX2), NeuralAmpModeler-rs 2.8 % but no Windows build; NAM core built into `crates/amp` (7.1 %, no per-block allocation; link it whole-archive); build notes, API, Eigen MPL-2.0; real A2 captures on Windows: NAM core 8.5–10 %, ~10 amped tracks per core | 2026-11-13 |
| [guitar-physical-model](guitar-physical-model.md) | sounds, audio | The string model's assumed values (decay, inharmonicity, pick and pickup positions, pickup resonance, DI level: guesses to tune by ear); measured: in tune to 0.02 cents, ~0.12 % of a block per string, 135 KB wasm; BS.1770 loudness check; listening tests 12 → 31 (amped, vs GP8 54 → 51); values recalibrated 2026-11-13 (decays per Paté et al., tone vs a sampled DI): contact width, palm damper, harmonic touch; string motion = ideal plucked string (correlation ≥ 0.98); humanizing values (judgement); pickups and brightness: Strat-style pickups, resonance from L and C (Elliott), clean part's darkness = neck humbucker vs GP8's Strat bridge + middle; fourth test: humanizing inaudible ; in the player: level 0.78 vs SoundFont, 16 tracks 3 % median of a block | 2026-11-16 |
| [string-synthesis-research](string-synthesis-research.md) | sounds, audio | Literature for the guitar model: solid-body string decay (open G3 T60 ≈ 15 s, Q 1.8k–3.4k, pickup adds no damping, 95 % energy < 2.5 kHz; Paté 2014), palm muting (Biral 2014), flageolet as a damper at the node (Pakarinen), two polarizations (PASP), pick findings; Guitar AG is noncommercial-licensed; Helmholtz motion / d'Alembert; pluck angle; no measured strum timing found; PDFs via the Read tool | 2026-11-15 |
| [neural-guitar-synthesis](neural-guitar-synthesis.md) | sounds | Learned guitar synthesis from tabs/string-wise MIDI: Jonason (DDSP, GuitarSet, 8 s excerpts, split by performance), Kim et al. (guitarroll + diffusion, synthetic pre-training), GuitarFlow (rendered tab → real DI, flow matching, 5.75 h GOAT, misalignment hurts), GOAT dataset format; consequences for our data prep | 2026-11-14 |
| [aws-hosting-costs](aws-hosting-costs.md) | business | AWS Frankfurt list prices (Lightsail, S3, egress, SES), Paddle fees; 100 bands ≈ $40/month scores-only, audio traffic is the cost risk; a song as a document is ~0.7 MB with history (measured) | 2026-11-10 |
| [competitor-subscription-prices](competitor-subscription-prices.md) | competitors, business | Soundslice/Noteflight/mySongBook charge $5–8 per person per month; BandLab free | 2026-11-09 |
| [open-source-hosted-business](open-source-hosted-business.md) | business | Plausible funds itself only from its hosted cloud; ~$3.1M ARR reported 2024 | 2026-11-09 |
| [open-source-licences](open-source-licences.md) | legal | GPLv3 absorbs MIT/Apache/MPL; GPLv3§13 allows GPL+AGPL; MuseScore GPL-3.0-only, TuxGuitar LGPL, alphaTab MPL-2.0, VST3/CLAP/NAM MIT, ASIO GPLv3 option; Ardour plugin clarification; CLA vs DCO | 2026-11-11 |
| [github-actions](github-actions.md) | tooling | upload-artifact v7.0.2 latest (v6+ on Node 24, v7 adds `archive`, zip stays default); artifact service outage on 2026-11-11 failed the Windows upload ("<!DOCTYPE" not JSON), fixed by re-running; Free plan = $12/month of compute for private repos (Linux $0.006/min), our CI used ≈ $9.40 in its first 8 days, public repos and self-hosted runners free; allowance used up on 2026-11-17 (jobs fail in 2 s without a runner) | 2026-11-17 |
| [claude-code-file-delivery](claude-code-file-delivery.md) | tooling | `SendUserFile` to the phone app works only in a Claude Code project thread (beta, Pro/Max/Ultra); plain sessions refuse; files land in the project Library | 2026-11-15 |
| [system-breaking](system-breaking.md) | notation | Page view: fill a line until the next bar does not fit, stretch to width; MuseScore/alphaTab "last system fill threshold" (30 % default reported); our greedy breaking, caps 2× and 1.3× | 2026-11-16 |
| [documentation-tooling](documentation-tooling.md) | tooling | GitHub Pages needs a public repo on the free plan and is always public; Starlight (MIT, i18n) vs mdBook (MPL-2.0); lychee, Vale; in use: Starlight 0.43.1, Astro 7.4.12, links validator 0.27 (rejects links to fallback pages), lychee-action 2.9.0 | 2026-11-16 |
| [virtual-instruments](virtual-instruments.md) | sounds, plugins | Open drum samplers (sfizz archived 2026-06, DrumGizmo no VST3/CLAP, Drumlabooh GPL-3 single maintainer, LSP LGPL; Rust `nidhi`, `sofiza`) and synths (Surge XT GPL-3 VST3+CLAP, factory content licence unknown; Dexed, Odin 2, OB-Xf; Vital not usable); 2026-11-20: KIT_GAIN and kit cost measured, Surge XT played through the player (CLAP and VST3) but owner: not good for bass, not bundled; install facts for the how-to ; 2026-11-25: simulation options (waveguide strings, FM e-piano, additive organ) where no free samples exist | 2026-11-25 |
| [guitar-pro-feature-gap](guitar-pro-feature-gap.md) | competitors, notation, sounds | GP8's feature set by manual chapter (notation, 56 effects, RSE/MIDI sounds, tools, views, stylesheet, import/export, audio track, speed trainer) and what Taktloft lacks after M3; basis of the `gp-parity` issues | 2026-11-27 |
| [guitar-pro-8-interface](guitar-pro-8-interface.md) | competitors, users | GP8 layout: toolbar + file tabs, Editing Palette left, Inspector (Song/Track, sound chain) right, Global View (bars + mixer table) bottom; fixed panels; console-mixer conventions (fader marks, meter colours) | 2026-11-19 |
| [guitar-pro-bend-editor](guitar-pro-bend-editor.md) | competitors, notation | GP8 Bend window (palette, Effects menu, B): pitch ¼–3 tones × note duration, blue points dragged, types Bend/Release/Bend-Release/Hold/Prebend/Prebend-Bend/Prebend-Release; whammy window alike; GPIF holds 4 points (middle value shared), GP5 a 0–60 grid; grid/snapping undocumented | 2026-11-26 |
| [docking-layout-and-windows](docking-layout-and-windows.md) | tooling, platforms | dockview-core 8.9.1 (MIT, vanilla, pop-out groups via window.open; CSS only in `dockview`; enterprise options unused); in our shell: Solid needs `delegateEvents` per pop-out document; bundle +370 KB JS (+90 KB gzip), first page +33 ms; golden-layout stale, Lumino heavy; Tauri 2 windows: capability, async creation, `on_new_window`; pop-outs verified on Linux and Windows; restored into dockview's hidden reference group; drop/overlay hooks, equal-share resize after moves, sash z-index, corner resize via sash pointerdown (inner split needs `saveProportions` per move), cross-window drop through shared heap; Windows: Tauri's drop handler blocks HTML5 drags, file paths via WebView2 messages | 2026-11-26 |
| [ui-design-and-colour](ui-design-and-colour.md) | users, tooling | 2026 trend = restraint and accessibility; Nielsen heuristics, 60-30-10, dark-theme rules, WCAG 2.2 AA (4.5:1 text, 3:1 UI); palettes from one colour in OKLCH/LCH/HCT (Linear, Material 3, Radix steps); our engine (ui/src/theme.ts) passes AA over the whole colour space (38,880 checks) | 2026-11-20 |
| [german-music-terminology](german-music-terminology.md) | notation | Agreed German glossary for UI and handbook (Dead Note not "Tote Note", Haltebogen, Volta, Punktierung, N-tole, Notensystem, Partitur); German Wikipedia/LilyPond as sources | 2026-11-25 |

Areas: business, competitors, users, formats, audio, plugins, sounds, notation, collaboration, legal,
naming, platforms, rust, tooling.

## Reminder hook

`.claude/settings.json` runs `.claude/hooks/vault-reminder.sh` after every web search, web
fetch and research subagent, reminding Claude to record what it found here.

## History

The research from plan v0.3 (2026-11-08) was moved here on 2026-11-09. Facts that came without
a recorded source are marked "from plan v0.3, source not recorded" and count as unchecked.
