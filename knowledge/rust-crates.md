---
updated: 2026-11-09
area: rust
---

# Rust crates in use and considered

**Summary:** The workspace (spike S0) depends on `roxmltree` 0.21 (XML), `zip` 9.5 (ZIP,
DEFLATE only), `thiserror` 2, `anyhow` 1 and `clap` 4.6; all are MIT and/or Apache-2.0 and pass
our `cargo-deny` policy. `roxmltree` parses the 1.3 MB benchmark score in about 9 ms. The crate
name `time` is taken by a widely used crates.io crate, so our time crate is called `timing`.

**Used by:** [ADR 0001](../docs/adr/0001-gp-import.md) (S0 crate choices), `docs/PLAN.md` §8
(licence policy), §19 (crate names), `deny.toml`

**Related:** [gp-file-format](gp-file-format.md) (what we parse with these crates),
[open-source-licences](open-source-licences.md) (which licences are compatible)

## Findings

### Crates in the workspace (versions as resolved on 2026-11-09)

| Crate | Version | Licence | Use |
|---|---|---|---|
| roxmltree | 0.21.2 | MIT OR Apache-2.0 | GPIF XML, read-only DOM with byte ranges per node |
| zip | 9.5.0 | MIT | `.gp` container; repository zip-rs/zip2; needs Rust 1.88 |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | error types in libraries |
| anyhow | 1.0.104 | MIT OR Apache-2.0 | errors in binaries |
| clap | 4.6.7 | MIT OR Apache-2.0 | `gpstat` command line |

**verified**: `cargo search`, `cargo info` and `cargo deny list` against crates.io, 2026-11-09

- `zip`'s default features are aes-crypto, bzip2, deflate64, deflate (= zopfli + flate2 with
  zlib-rs), lzma, ppmd, time, zstd, xz. `default-features = false` with
  `deflate-flate2-zlib-rs` reads and writes DEFLATE with a pure-Rust backend. Even then it pulls
  in `getrandom` (and through it `js-sys`, `nix` and others). **verified**: `cargo info zip@9.5.0`,
  `cargo tree -i getrandom`, 2026-11-09
- `roxmltree`'s default features are `std` and `positions`; `positions` gives each node its
  byte range in the source, which the monster generator uses to copy elements verbatim.
  **verified**: `cargo info roxmltree`, 2026-11-09
- Considered and not used: `quick-xml` 0.42.0 (MIT; streaming reader and writer, faster but
  more code for a reader that looks up children by name); `flate2` 1.1.11 directly (would need
  our own ZIP directory parsing). **verified** (versions): `cargo search`, 2026-11-09
- A crates.io crate named `time` exists and is widely depended on; a workspace package with
  the same name would make `cargo tree -p time` and dependency specs ambiguous. **verified**:
  `cargo search` lists it; that Tauri depends on it is **unverified** (from memory)

### Tools

- `cargo-deny` 0.20.2 (installed locally): `[licenses] unused-allowed-license = "allow"`
  silences warnings for allowed licences no dependency uses; `[bans] allow-wildcard-paths =
  true` permits version-less path dependencies between unpublished workspace crates.
  **verified**: ran `cargo deny check` with this configuration, 2026-11-09
- Toolchain on the development machine: rustc and cargo 1.99.1 (stable), via rustup in
  `~/.cargo`; zsh doesn't source `~/.cargo/env` (only `~/.profile` does), so non-login shells
  need `source ~/.cargo/env`. **verified**: own check, 2026-11-09

### Measurements

- `roxmltree::Document::parse` on the 1.3 MB benchmark score: ≈ 9 ms (≈ 145 MB/s); on the
  4.2 MB monster score: ≈ 29 ms. Release build, KVM VM with 4 vCPUs of a Ryzen 7 3800X.
  **verified**: own measurement, `gpstat stats --repeat 50`, 2026-11-09

## Open questions

- How much faster would a `quick-xml` streaming reader be on the same file? Only worth
  measuring if the import becomes a bottleneck (ADR 0001).

## Changelog

- 2026-11-09: created during spike S0 (crate choices for the Guitar Pro importer)
