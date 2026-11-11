<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Vendored C++: NAM core and what it needs

`build.rs` compiles these with our bridge (`../cpp/nam_bridge.cpp`) when the `nam-core`
feature is on (the default); see ADR 0005 for why. All files are **unchanged copies** of the
upstream files; each keeps its own licence notice. Nothing here is our code.

| Folder | What | Version | Licence | From |
|---|---|---|---|---|
| `nam/NAM/` | NAM core: loading and running `.nam` models | v0.6.0 (commit `0b3d3c9`) | MIT (`nam/LICENSE`, Steven Atkinson) | [sdatkinson/NeuralAmpModelerCore](https://github.com/sdatkinson/NeuralAmpModelerCore/tree/v0.6.0), folder `NAM/` |
| `eigen/Eigen/`, `eigen/unsupported/Eigen/FFT` + `src/FFT/` | Eigen, the linear algebra NAM core is written in | 3.5.0 (commit `bc3b398`, NAM core's submodule) | MPL-2.0, some files BSD/Apache/MINPACK (`eigen/COPYING.*`) | [libeigen/eigen](https://gitlab.com/libeigen/eigen), folders `Eigen/` and the FFT module of `unsupported/` |
| `nlohmann/json.hpp` | JSON parser NAM core reads models with | 3.12.0 | MIT (SPDX header in the file) | NAM core's `Dependencies/nlohmann/` (from [nlohmann/json](https://github.com/nlohmann/json) `single_include/`) |

Left out: NAM core's tools, tests, docs and example models; Eigen's tests, docs, benchmarks and
the rest of `unsupported/`; NAM core's `AudioDSPTools` (only its tools use it). Two example
models (`wavenet.nam`, `lstm.nam`, MIT, from NAM core's `example_models/`) are test fixtures in
`../tests/models/`. Licences and why they fit GPL-3.0: `knowledge/open-source-licences.md`.

## Updating

1. Clone NAM core at the new release with its submodules
   (`git clone --branch vX.Y.Z --recurse-submodules …`).
2. Replace `nam/NAM/` and `nam/LICENSE`; replace `eigen/Eigen/`, `eigen/COPYING.*` and the FFT
   files from the submodule's `Eigen/` and `unsupported/Eigen/`; replace `nlohmann/json.hpp`.
   Check `#include` lines in `NAM/` for anything new outside these folders.
3. Update the table above, run `cargo test -p amp` (both engines must still agree) and
   `tonecheck bench --amp …`, and note the change in ADR 0005 or its successor.
