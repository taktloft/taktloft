---
updated: 2026-12-19
area: tooling
---

# Rust verification tools in CI: cargo-mutants, Kani, Miri, AddressSanitizer

**Summary:** Mutation testing (cargo-mutants) runs on the changed code of five crates, and the
`unsafe` code is checked three ways: AddressSanitizer on nightly with `-Zbuild-std`, Miri for
the pure-Rust `unsafe` modules, and Kani proofs of the pure helper functions. All four run on
GitHub's hosted Linux runners with pinned versions and passed on their first pull requests
(#681, #683). As of 2026-12-19.

**Used by:** `.github/workflows/ci.yml` (job `mutants`, #630), `.github/workflows/unsafe.yml`
(#631), `scripts/mutants.mjs`

**Related:** [ai-code-trust](ai-code-trust.md) (why mutation testing rather than coverage),
[github-actions](github-actions.md) (runners, sharding)

## Findings

- cargo-mutants 27.1.0 was the current release when #630 pinned it. **reported**: [cargo-mutants on crates.io](https://crates.io/crates/cargo-mutants), checked 2026-12-18
- `taiki-e/install-action@v2` installs cargo-mutants from a prebuilt binary (`tool: cargo-mutants@27.1.0`), so CI doesn't compile it. **verified**: [taiki-e/install-action](https://github.com/taiki-e/install-action) supported-tools list, checked 2026-12-18; the `mutants` jobs of #681 installed it this way
- `cargo mutants --in-diff` limits mutants to the changed lines, and `--shard k/n` splits them across jobs; `scripts/mutants.mjs` builds on both. **reported**: [cargo-mutants book](https://mutants.rs/), checked 2026-12-18
- Kani 0.68.0 was the current release when #631 pinned it. The GitHub action `model-checking/kani-github-action` v1.1 is commit `f838096619a707b0f6b2118cf435eaccfa33e51f`, and it takes `kani-version`. **reported**: [Kani releases](https://github.com/model-checking/kani/releases), [kani-github-action](https://github.com/model-checking/kani-github-action), checked 2026-12-19
- Kani 0.68.0 runs on CBMC 6.11.0. **unverified**: from the #631 work, not from the release page; the Kani release notes would confirm it
- Miri can't run foreign calls (device APIs, plugin libraries), so it only covers modules whose `unsafe` is pure Rust (`audio` pool, `plugins` `vst3::com`). **verified**: `miri` job of #683, 2026-12-19. Miri's float functions (`sin`, `cos`) are deliberately inexact, so DSP tests are slow and can fail there. **unverified**: the reason `unsafe.yml` (#631) gives for leaving those modules out; the [Miri README](https://github.com/rust-lang/miri) would confirm it
- AddressSanitizer needs nightly Rust, `-Zsanitizer=address` in both RUSTFLAGS and RUSTDOCFLAGS, and `-Zbuild-std` with the `rust-src` component. C++ built by `cc` must be compiled by clang with the same sanitizer, so its runtime matches LLVM's. LeakSanitizer is on by default on Linux. **verified**: `asan` job of #683, 2026-12-19; [rustc unstable book: sanitizer](https://doc.rust-lang.org/beta/unstable-book/compiler-flags/sanitizer.html), checked 2026-12-19
- Writing through `&mut [T]` over memory a foreign caller hands in uninitialised is undefined behaviour even if every element is written before it is read. `&mut [MaybeUninit<T>]` is the sound way (com.rs `getString`, #683). **verified**: [`MaybeUninit` docs](https://doc.rust-lang.org/std/mem/union.MaybeUninit.html), checked 2026-12-19

## Dead ends

- Installing cargo-mutants with `cargo install` in CI: it builds from source on every cold cache, which the prebuilt binary avoids. Not measured; **unverified** (2026-12-18)

## Open questions

- How long the `mutants` shards take on a large change to `model` or `io-gp`; check after the first such pull request

## Changelog

- 2026-12-19: sourcing tightened after the verifier's review of #691 (CBMC version, Miri floats, the dead end)
- 2026-12-19: created from the research of #630 (mutation testing) and #631 (unsafe checks)
