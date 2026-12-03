<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: CC-BY-4.0
-->

# Taktloft handbook

The user handbook: a [Starlight](https://starlight.astro.build/) (Astro) site. Its content is
licensed CC-BY-4.0. What goes in it and the rules for keeping it current are in
`docs/PLAN.md` §18.1.

## Requirements

- Node.js 22.23.4 or newer, as Astro requires (CI uses Node 24).
- npm 9.6.5 or newer.

Run all commands below in `handbook/`.

## Run it locally while writing

```sh
npm ci          # once, and again after package-lock.json changes
npm run dev
```

This starts a dev server at <http://localhost:4321/> that reloads each page when you save it.

To open it from another device on your network, such as a phone or a second computer:

```sh
npm run dev -- --host
```

Astro then prints the network address to open. Anyone on the same network can open it, so
only use it on networks you trust.

## Build it

```sh
npm ci
npm run build
```

This writes the finished static site to `dist/`, which git ignores. The build fails on a
broken internal link or anchor (`starlight-links-validator`), so a successful build also means
the links are valid. The nightly CI run on `main` does the same build and uploads `dist/` as the `handbook` artifact.

To look at the built site exactly as it will be served:

```sh
npm run preview   # serves dist/ at http://localhost:4321/
```

## Where things are

- `src/content/docs/`: the pages, in Markdown or MDX. The sidebar follows the folders (see
  `astro.config.mjs`).
- `src/content/docs/de/`: German pages, at the same paths as the English ones. A page that
  isn't translated yet shows the English text with a "not translated yet" note.
- `examples/`: example songs the handbook offers. A test checks that each one opens.

Some reference pages are **generated** from the code by `tools/docgen`, and they say so at
the top. Don't edit them by hand: change the code's metadata, then run this from the
repository root:

```sh
cargo run -p docgen -- write   # rewrite the generated pages
cargo run -p docgen -- check   # also part of `./build.sh check` and the nightly CI run: fails if a generated page is out of date
```

## Publishing

The handbook isn't published yet. `dist/` is a plain static site that any static host can
serve. The plan is to publish it on GitHub Pages once the repository is public (plan §18.1).
At that point, set `site` in `astro.config.mjs` to the handbook's public URL.
