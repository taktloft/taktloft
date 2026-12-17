---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Developers
description: Where Taktloft's code and decisions live, its architecture, and how to contribute.
sidebar:
  order: 1
---

This section is for people who work on Taktloft's code or this handbook. To use Taktloft, start
with [Getting started](/getting-started/install/).

## Where to start

- **Build it:** [Build from source](/developers/build-from-source/).
- **Contribute:** `CONTRIBUTING.md` in the [repository](https://github.com/taktloft/taktloft):
  an issue first, the checks, and the DCO sign-off.
- **Plan and decisions:** `docs/PLAN.md` holds the lasting decisions and architecture,
  `docs/adr/` one record per technical decision. What is planned, its order and its status are
  GitHub [milestones](https://github.com/taktloft/taktloft/milestones) and issues.

## Architecture

![The crate layers and the UI's folder layers as floors, highest first, with what is in each. Layers
that don't use each other stand side by side. An arrow points from a floor to a floor it may use;
where there is no arrow, it may not. Crates are coloured by whether they depend on the foundation
directly, only through other crates, or not at all.](./architecture.svg)

Taktloft's code is built in layers, and the build fails when a crate or a UI folder uses a layer
it may not. In the diagram each layer is a floor, the highest first; layers that don't use each
other stand side by side. An arrow points from a floor to a floor it may use; where there is no
arrow, it may not. An arrow down the side skips the floors between, and "and every floor below"
means the floor may use all of them.

The crates are coloured by their dependencies, read from `cargo metadata`: green for a crate that
depends on a foundation crate (`model`, `timing`, `technique`) directly, dashed light green for
one that reaches the foundation only through other crates, plain grey for one with no path to
it. The diagram is generated from the layer rules and the crates' manifests. The map with every
crate, what it is for and what it uses is `docs/architecture.md`; the reasons are in
`docs/adr/0009-architecture-rules.md`.

## The drum kit

The *Taktloft Rock Kit* is built by `tools/kitbuild` from the *MuldjordKit3* download
(CC BY 4.0): it mixes the kit's 16 microphones to stereo, picks velocity layers and alternating
hits, trims them, encodes them as FLAC and writes an SFZ kit in a zip that is the same on every
build. `crates/sampler` plays it (an SFZ subset). See `tools/kitbuild/README.md` and
`docs/adr/0006-virtual-instruments.md`; what was changed, for the licence, is in
[Credits and licences](/reference/credits/#the-taktloft-rock-kit-what-was-changed).

## Working on this handbook

The handbook is a [Starlight](https://starlight.astro.build/) site in `handbook/`;
`handbook/README.md` explains how to preview, build and publish it. Preview it while writing:

```sh
cd handbook && npm ci && npm run dev
```

- **Pages** are Markdown files in `handbook/src/content/docs/`; German pages go under `de/` at
  the same path.
- **Generated pages** say so at the top: change the code's metadata and run
  `cargo run -p docgen -- write`, never the page.
- **How a page is written:** what most readers came for first, details after; each thing
  explained on one page and linked from the others; only what Taktloft does now (history goes
  in *What's new*, missing features only as a link to their roadmap issue); users and
  developers apart.
- **Checks:** `./build.sh check` (and CI on every pull request) fails when a generated page is
  out of date, a link is broken, or a change to the app comes without a handbook change or a
  `Docs:` commit trailer.
