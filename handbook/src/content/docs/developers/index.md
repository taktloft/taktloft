---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Developers
description: Building Taktloft, its architecture, and how to contribute.
---

Everything about how Taktloft is built lives next to its source code:

- `README.md`: building and running the tests.
- `docs/PLAN.md`: the plan's decisions and architecture. The roadmap and open questions are
  GitHub milestones and issues.
- `docs/adr/`: one architecture decision record per technical decision.

## Architecture

![The crate layers and the UI's folder layers as floors, highest first, with what is in each. Layers
that don't use each other stand side by side. An arrow points from a floor to a floor it may use;
where there is no arrow, it may not. Crates are coloured by whether they depend on the foundation
directly, only through other crates, or not at all.](./architecture.svg)

Taktloft's code is built in layers, and the build fails when a crate or a UI folder uses a layer
it may not. In the diagram each layer is a floor, the highest first, and layers that don't use
each other stand side by side, so the stack branches out where the rules do. An arrow points from
a floor to a floor it may use; where there is no arrow, it may not. An arrow down the side skips
the floors between, and "and every floor below" means the floor may use all of them.

The crates are coloured by their real dependencies, read from `cargo metadata`: green for a crate
that depends on a foundation crate (`model`, `timing`, `technique`) directly, dashed light green
for one that reaches the foundation only through other crates, and plain grey for one that has no
path to it. The diagram is generated from the layer rules and the crates' manifests, so it is
always current. The map with every crate, what it is for and what it uses is
`docs/architecture.md`; the reasons are in `docs/adr/0009-architecture-rules.md`.

## The drum kit

The drum sounds come from the *Taktloft Rock Kit*, which `tools/kitbuild` builds from the
*MuldjordKit3* download (CC BY 4.0): it mixes the kit's 16 microphones to stereo, picks
velocity layers and alternating hits, trims and encodes them as FLAC and writes an SFZ kit in
a zip that is the same on every build. The sampler that plays it is `crates/sampler`
(an SFZ subset). See `tools/kitbuild/README.md` and `docs/adr/0006-virtual-instruments.md`.

## Working on this handbook

The handbook is a [Starlight](https://starlight.astro.build/) site in `handbook/`. To preview
it while writing:

```sh
cd handbook && npm ci && npm run dev
```

Pages are Markdown files in `handbook/src/content/docs/`; German pages go under `de/` with
the same path. Some reference pages are **generated** from the code by `tools/docgen` (they
say so at the top): change the code's metadata and run `cargo run -p docgen -- write`, never
the page itself. `./build.sh check` fails when a generated page is out of date, when a link is
broken, or when a change to the app comes without a handbook change or a `Docs:` commit
trailer. Pull requests start no CI run; the same checks run again nightly on `main`, and only
on nights when `main` has changed.
