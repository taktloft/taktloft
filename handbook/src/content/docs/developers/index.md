---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Developers
description: Building Taktloft, its architecture, and how to contribute.
---

Everything about how Taktloft is built lives next to its source code:

- `README.md`: building and running the tests.
- `docs/PLAN.md`: the plan, its decisions and open questions.
- `docs/adr/`: one architecture decision record per technical decision.

## Working on this handbook

The handbook is a [Starlight](https://starlight.astro.build/) site in `handbook/`. To preview
it while writing:

```sh
cd handbook && npm ci && npm run dev
```

Pages are Markdown files in `handbook/src/content/docs/`; German pages go under `de/` with
the same path. Some reference pages are **generated** from the code by `tools/docgen` (they
say so at the top): change the code's metadata and run `cargo run -p docgen -- write`, never
the page itself. CI fails when a generated page is out of date, when a link is broken, or
when a change to the app comes without a handbook change or a `Docs:` commit trailer.
