<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0009: Architecture rules enforced by the build

Status: accepted, 2026-12-04 (M04, #372). The checks follow in #373 (crate layers), #374
(third-party fences) and #378 (UI imports); the map is generated in #380: [`docs/architecture.md`](../architecture.md). Plan §1, §7, §19.

## Context

Taktloft's crates were layered cleanly by habit (analysis of `main` at 795e3d8, #371): every
one of the 49 dependencies between our crates points down, and each heavy third-party crate
is used by exactly one of ours. Nothing kept it so. Cargo forbids cycles between crates but
not a dependency in the wrong direction, and the one that would hurt most is silent today:
`engine` pulling in `player`, `audio` or a sound crate breaks the engine's WASM build for the
web companion (plan §7, M10) long after the change that caused it. The plan's own pictures
(§7, §19) had drifted from the code.

## Decisions

**1. Layers.** Every crate in `crates/`, `apps/` and `tools/` belongs to one layer. From
top to bottom:

| Layer | Crates | What it is |
|---|---|---|
| host | `taktloft-desktop`, `devserver` | serve the UI: the Tauri app and the browser-test server |
| composition | `workspace` | the composition root: the open song, save and open, the autosave journal, the song ⇄ player glue, the UI's command table |
| core | `engine`, `player` | the application cores: `engine` owns the document and its layout behind the UI's commands; `player` runs the playback compiler and owns the transport, the mixer and the inserts |
| score | `document`, `io-gp`, `io-native`, `io-tuxguitar`, `layout`, `playback` | score services: the CRDT store, file formats, engraving, score → performance |
| sound | `guitar`, `amp`, `synth`, `sampler`, `plugins`, `tuner` | sound sources and effects, and the pitch detection of the tuner |
| infrastructure | `audio`, `io-audio`, `downloads` | audio graph and devices, audio file writing, downloads of free instruments |
| foundation | `model`, `timing`, `technique` | the score's types, rationals, time signatures, and the technique helpers the playback compiler and the guitar engine share |
| tool | every other crate in `tools/` | developer tools, leaves |

**2. Allowed dependencies.** A crate's normal and build dependencies on our own crates may
only go to these layers (dev dependencies are free: a test may use anything):

| From | May use |
|---|---|
| host | composition, infrastructure, foundation |
| composition | core, infrastructure, foundation |
| core | score, sound, infrastructure, foundation; **`engine` only score and foundation** |
| score | score, foundation |
| sound | infrastructure, foundation |
| infrastructure | foundation |
| foundation | foundation |
| tool | every layer but host and tool |

So the two cores never use each other (`engine → player: core may not depend on core`), and
`engine`'s whole tree stays in score and foundation, which keeps it buildable for WASM:
score and foundation use nothing else.

**3. Named exceptions.** There are no lasting exceptions: an exception is a placement
choice to be undone, not part of the architecture. The one that stood here, `guitar →
playback` (decided in #372: "the guitar engine performs the score, so it needs the tempo
map, bar feel, repeats and harmonics"), was removed in #465 (owner, 2026-12-10). It held only
because the score compiler (`guitar::score`) lived in the sound crate. The engine now takes a
timeline the player hands over (`guitar::score::compile_slots` with `BarSlots` and `Slot`,
built in `player::guitar_score` from `playback`'s bar feel, staff bars and beat times); the
three pure helpers both sides used (trill and tremolo slices, note curves, harmonic
partials) moved from `playback` to the foundation crate `technique`. `timing` is "rationals
and time signatures", which they are not.

A temporary exception names the issue that removes it, and that issue removes the exception
(an exception that no dependency uses any more fails the check). There are none at the
moment.

The hosts skipped the composition layer until #375 (they used `engine`, `player`, `layout`
and `io-native` directly, #371); since then every UI command is in one table in `workspace`
(`workspace::app`), which both hosts map their transport onto, and they use only
`workspace`, `downloads` and their own host crates.

**4. `workspace` uses `document` and `io-native` only through `engine`** (owner,
2026-12-04, #372). The composition root glues the song to the player and to files; how a
song is stored is the engine's business. Since #414 it does: `engine::native` offers the file,
the journal and the shadow store, and `workspace` lists neither crate.

**5. Third-party fences.** Each heavy third-party crate has exactly one of our crates as its
direct user, enforced by `cargo deny check bans` with `wrappers` (#374): Loro only in
`document` (so import, layout and playback never depend on the CRDT library), cpal only in
`audio`, `clack-host` and `vst3` only in `plugins`, rustysynth only in `synth`, nam-rs only
in `amp`, Tauri only in `taktloft-desktop`. cargo-deny counts third-party parents too, so the crates that
build on a fenced one (`clack-extensions`, the Tauri plugins) are listed as its wrappers and
fenced to our crate in turn (`deny.toml`). The test plugin (`tools/testplugin`) also uses
`clack-extensions`: it is a plugin, not a host, and declares its ports and latency with it.

**6. Checks in `./build.sh check`, not a separate model.** The layers are declared in each
crate's `Cargo.toml` (`[package.metadata.taktloft] layer = "…"`) and the rules in one table
in the workspace `Cargo.toml`; `docgen check` reads `cargo metadata` and fails on a crate
without a layer or a dependency the table doesn't allow (#373). The picture in the plan is
generated from the same table (#380). We considered a separately maintained model
(Structurizr, C4 diagrams, ArchUnit-style test DSLs) and rejected it: a model nobody runs
drifts like the plan did, and two sources of truth disagree. Checks in the build that the
owner and every session already run cost nothing to keep current, and a failing check names
the offending edge.

The UI gets the same kind of rule for its folders (#377, #378).

## Consequences

- A new crate needs a layer before `./build.sh check` passes; a dependency that doesn't fit
  needs a decision (an exception here, with a reason) instead of slipping in.
- The plan's §7 and §19 describe the layers; once #380 generates the map they link to it.
