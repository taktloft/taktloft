---
updated: 2026-12-05
area: rust, tooling
---

# TypeScript types from Rust types

**Summary:** For generating the UI's JSON API types from the engine's serde types (#376),
**ts-rs 12.0.1** (MIT) is the one that fits: stable, small (about 20 crates, all allowed by our
`deny.toml`), reads serde's `rename_all`, `tag`, `untagged`, `default` and `skip` attributes,
and gives `decl()` strings we can join into one checked-in file. **specta 2** is still a
release candidate (rc.28) whose API was renamed between candidates, and by default it refuses
`i64`/`u64`/`usize` and `serde_json::Value`, which our API uses. Our own generator in
`tools/docgen` would have to parse Rust source and re-implement serde's attribute rules.

**Used by:** #376 (the generated `ui/src/bridge/api.gen.ts`), `deny.toml` (fence for ts-rs)

**Related:** [rust-crates](rust-crates.md) (crates in use), [ui-tooling](ui-tooling.md) (the
TypeScript side)

## Findings

- ts-rs 12.0.1, released 2026-01-31, ~27 M downloads, MIT (crate and its macro crate). Its
  dependencies with features `serde-compat`, `serde-json-impl`, `no-serde-warnings`: about 20
  crates (serde, serde_json, syn, quote, thiserror, termcolor …); `cargo deny check licenses`
  passes against our policy. **verified**: crates.io API and a scratch crate with our
  `deny.toml`, checked 2026-12-05
- ts-rs output for `#[serde(tag = "op", rename_all = "camelCase", rename_all_fields =
  "camelCase")]`: `{ "op": "create", timeSig: [number, number] } | { "op": "remove" }`, as
  serde writes it; `Option<T>` is `T | null`, `[u8; 2]` a tuple. `serde(default)` does not make
  a field optional; `#[ts(optional)]` per field or `#[ts(optional_fields)]` per struct does
  (`Option<Option<T>>` becomes `field?: T | null`). `serde_json::Map` needs feature
  `serde-json-impl` (gives `{ [key in string]: JsonValue }`). `i64`/`u64` are `bigint` unless
  `Config::with_large_int("number")`. **verified**: scratch crate, 2026-12-05
- ts-rs API in 12: `TS::decl(&Config)`, `TS::docs()`, `TS::ident(&Config)`; generic types
  declare as `type Tri<T> = …`. `#[ts(type = "…")]` puts any TypeScript text in for a field.
  **verified**: ts-rs 12.0.1 source, 2026-12-05
- specta 2.0.0-rc.28 (2026-11-05; stable is still 1.0.5) with specta-typescript 0.0.15 and
  specta-serde 0.0.15, all MIT, ~22 crates, licences pass. `TypeCollection` of earlier
  candidates is now `Types`, and `export` takes a serde `Format` argument. Exporting a type
  with `serde_json::Value`, `i64` or `usize` fails ("Specta forbids exporting BigInt-style
  types") unless configured. Output otherwise like ts-rs. **verified**: scratch crate,
  2026-12-05
- typeshare 1.0.5 (1Password) needs its own CLI to parse the source; schemars 1.2.3 gives JSON
  Schema, which would need a second tool for TypeScript. **verified** (versions): crates.io
  API, 2026-12-05; not tried

## Dead ends

- specta 2 rc in this workspace: refuses our integer and `Value` fields by default; and an RC
  whose names change between candidates would churn our code (2026-12-05).
- A docgen generator: needs `syn` parsing of `api.rs` and every serde attribute rule ts-rs
  already implements; no gain over a derive (2026-12-05).

## Changelog

- 2026-12-05: created (#376: compared ts-rs, specta and an own generator; chose ts-rs)
