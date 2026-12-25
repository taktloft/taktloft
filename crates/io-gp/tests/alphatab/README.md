<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# alphaTab's test files

Small Guitar Pro files, each showing one feature (repeats, endings, bends, tuplets, …), in
the formats we import: `gp3/`, `gp4/` and `gp5/` (Guitar Pro 3, 4 and 5), `gpx/` (Guitar Pro 6) and `gp/` (Guitar Pro 7).
`tests/alphatab.rs` imports all of them.

- **Source:** [alphaTab](https://github.com/CoderLine/alphaTab),
  `packages/alphatab/test-data/guitarpro3` to `guitarpro7`, commit
  `5f50046a0e76229af5509f5a28e9567d5af634f0` (2026-11-12), downloaded 2026-11-16 (`gp3/`, `gp4/`: 2026-12-23).
- `gp/beat-slash.gp`, `gp/golpe.gp` and `gp/rasgueado.gp` (written by Guitar Pro 8.1) come from
  `packages/alphatab/test-data/visual-tests/`, downloaded 2026-12-25.
- **Licence:** MPL-2.0 (`LICENSES/MPL-2.0.txt`), © Daniel Kuschny and contributors. The files
  are unchanged; MPL-2.0 allows shipping them next to GPL code as long as they stay under
  MPL-2.0.
- **Left out:** files that are arrangements of real songs (`canon`, `chord-name-overflow`,
  `fade-to-black`, `nightwish`, `serenade`): their music belongs to its authors, not to alphaTab.
