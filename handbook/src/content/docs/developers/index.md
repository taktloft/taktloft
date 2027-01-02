---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Developers
description: Where Taktloft's code and decisions live, its architecture, and how to contribute.
sidebar:
  order: 1
---

These pages are for people who want to change Taktloft or this handbook. They are in English only. To use Taktloft, see
[Getting started](/getting-started/install/).

## Where to start

1. [Build Taktloft from source](/developers/build-from-source/).
2. Read [`CONTRIBUTING.md`](https://github.com/taktloft/taktloft/blob/main/CONTRIBUTING.md). It says how a change gets in:
   first an issue, then a pull request with signed-off commits.
3. Look for an [issue](https://github.com/taktloft/taktloft/issues), or open one.

| To find | Look in |
|---|---|
| What is planned, and in which order | The [milestones](https://github.com/taktloft/taktloft/milestones) and issues |
| Lasting decisions | `docs/PLAN.md` |
| The reason for one technical decision | `docs/adr/` |
| What each crate is for | `docs/architecture.md` |
| Results of research, with sources | `knowledge/` |

## Architecture

Taktloft is a Rust engine in `crates/` with a TypeScript interface in `ui/`. Both are built in layers. A crate or a UI folder may
use only the layers that its own layer allows, and the build fails if it uses another one.

![The crate layers and the UI's folder layers as floors, highest first, with what is in each. Layers
that don't use each other stand side by side. An arrow points from a floor to a floor it may use;
where there is no arrow, it may not. Crates are coloured by whether they depend on the foundation
directly, only through other crates, or not at all.](./architecture.svg)

Each floor is a layer. To read the diagram:

- **Arrow:** the floor may use the floor that the arrow points to. An arrow at the side skips floors.
- **"and every floor below":** the floor may use all floors below it.
- **Side by side:** these layers don't use each other.

The colours show how a crate depends on the foundation (`model`, `timing` and `technique`):

- **Green:** directly.
- **Light green, dashed:** only through other crates.
- **Grey:** not at all.

`docgen` draws the diagram from the layer rules and `cargo metadata`. For the reasons, see
`docs/adr/0009-architecture-rules.md`.

## The drum kit

`tools/kitbuild` makes the *Taktloft Rock Kit* from the recordings of *MuldjordKit3*. The result is a zip file with FLAC
samples and an SFZ file (a text format that says which sample a key plays). It is the same in every build. `crates/sampler`
plays it.

See `tools/kitbuild/README.md` and `docs/adr/0006-virtual-instruments.md`. The licence asks for a
[list of the changes](/reference/credits/#the-taktloft-rock-kit-what-was-changed).

## Working on this handbook

The handbook is a [Starlight](https://starlight.astro.build/) site in `handbook/`. To see your changes while you write, run:

```sh
cd handbook
npm ci
npm run dev
```

- **Pages** are Markdown files in `handbook/src/content/docs/`. German pages have the same path under `de/`. A change that
  users see needs both languages. Developer pages have no German version.
- **Generated pages** say so at the top. Change their source in the code, then run `cargo run -p docgen -- write`.
- **Writing rules** for both languages are in
  [`.claude/skills/handbook/`](https://github.com/taktloft/taktloft/blob/main/.claude/skills/handbook/SKILL.md). To find long
  sentences and words to avoid, run `node scripts/prose.mjs <page>`.
- **What's new** has one small file for each change, in `handbook/changes/`.

CI fails if a link is broken or a generated page is out of date. It also fails if the app changes without the handbook. If a
change needs no handbook text, say why in a `Docs:` trailer of the commit.

For more, see `handbook/README.md`.
