---
updated: 2026-11-20
area: collaboration
---

# Loro (CRDT library): API facts, costs and limits

**Summary:** Loro 1.18.0 (MIT; measurements below are mostly from 1.17.1) stores our score well if a beat with its notes is one binary
value in a movable list per voice: 27 ms to build and 17 ms to open the benchmark song, about
10 µs per edit. Cost is per container and per entry, so one entry per note property is ten
times slower and breaks the budgets on the monster. Its undo manager gets slower with every
consecutive step and with the number of containers (39–153 ms per undo on the monster), so we
don't use it. Containers created as map children are lost when two peers create the same one
at once; root containers addressed by name merge.

**Used by:** [ADR 0003](../docs/adr/0003-document-store.md), `docs/PLAN.md` §8 (CRDT row),
§9 (rules 1, 5, 6, 8), §16 (measurements), §20 (Loro dependency risk), `deny.toml`
(advisory exceptions)

**Related:** [rust-crates](rust-crates.md) (version, licence, dependency footprint),
[aws-hosting-costs](aws-hosting-costs.md) (document size per song)

## Findings

### The library

- We use `loro` 1.18.0 since 2026-11-19 (1.17.1 before; the API we use did not change, the
  tests incl. merge overrides pass). `loro` 1.17.1 on crates.io was, on 2026-11-10, licence MIT, repository github.com/loro-dev/loro. Features:
  `counter` (default), `jsonpath`, `logging`; we build with `default-features = false`.
  **verified**: `cargo info loro`, 2026-11-10
- GitHub lists `loro-crdt@1.17.1` as the latest release, dated "22 Oct" (the page shows no
  year); 1.17.0 the same day, 1.16.4 on "30 Sep". **verified**:
  [releases page](https://github.com/loro-dev/loro/releases), fetched 2026-11-10 (top of the
  page read verbatim, the rest only as a summary)
- The 1.0 announcement describes a stable data and encoding format. **reported**: search
  result summary of [loro.dev/blog/v1.0](https://loro.dev/blog/v1.0), 2026-11-10; the page
  itself could not be read (see dead ends). A changelog mirror says 1.9.0 removed the
  reading of pre-1.0 (v0.x) documents. **unverified**: seen only in a search summary of a
  third-party mirror, 2026-11-10; not on the part of the releases page we could read. Neither
  affects us (we start at 1.17), but "1.x keeps reading 1.x" is the promise our native file
  format rests on and should be read in the original before M2.
- Encoded blobs start with the magic bytes `loro`, a 16-byte checksum and a 2-byte encoding
  method. **verified**: `Encoding.md` and `src/encoding.rs` in the `loro-internal` 1.17.1
  source, 2026-11-10
- Depends on about 140 crates (`cargo tree -p document`). On 1.17.1 among them `im` 15.1,
  `bitmaps` and `sized-chunks` (all MPL-2.0+) and `atomic-polyfill` (via `heapless` 0.7 ←
  `postcard`), for which RustSec has "unmaintained" advisories: RUSTSEC-2026-0248, -0247,
  -0251 and RUSTSEC-2023-0089. On 1.18.0 `im` is replaced by `imbl` 7 (no advisory), so the
  first three exceptions are gone from `deny.toml`; `atomic-polyfill` (RUSTSEC-2023-0089)
  remains. No vulnerability advisories. All licences pass our policy. **verified**:
  `cargo deny check`, 2026-11-10 (1.17.1) and 2026-11-19 (1.18.0)
- Builds for `wasm32-unknown-unknown` (our `document` crate, release). Not run there.
  **verified**: own build, 2026-11-10

### API facts we rely on (read in the 1.17.1 source and confirmed by experiment)

- Container types: map (last writer wins per key), list, movable list (`set` replaces a value
  in place, `mov` moves it), text, tree, counter. Values: null, bool, f64, i64, **binary**,
  string, list, map. **verified**: `loro` `src/lib.rs`, `loro-common` `src/value.rs`
- **Root containers** are created implicitly by name (`doc.get_map("name")`) and have the
  same identity on every peer. Names must not be empty, contain `/` or NUL, or start with the
  prefix reserved for mergeable children. The Rust `get_*` functions **don't reject** a `/`:
  everything works until a shallow or state-only export fails with a `DecodeError` about a
  missing parent. **verified**: `check_root_container_name` in `loro-common`; own experiment
  (root map named `staff/1` holding a mergeable child), 2026-11-10
- A container inserted with `insert_container` gets an ID from the peer that created it. If
  two peers create "the same" child under one map key concurrently, the key keeps one of them
  and the other's content is invisible. **verified**: own experiment, 2026-11-10
- **Mergeable children** (`LoroMap::ensure_mergeable_*`) have an ID derived from parent, key
  and type, so concurrent creation merges; internally a marker value in the parent map plus a
  root-like container. They work, but creating them is slow (see measurements).
  **verified**: `loro` docs in `src/lib.rs`, own experiment, 2026-11-10. The 1.17.0 and
  1.16.4 release notes list fixes for them, so the feature is recent. **reported**: releases
  page, 2026-11-10
- Concurrent `set` on the same movable-list element: one value wins on all peers. `set`
  against a concurrent `delete`: the element is gone. `set` against a concurrent `mov`: both
  apply. **verified**: own experiment, 2026-11-10
- Events: `subscribe_root` delivers, at commit and at import, one diff per changed container
  with the container's ID (for roots: the name) and, for maps, the changed keys. Local
  changes, imports and undo all produce them. **verified**: own experiment; our read model is
  built on it and checked by the convergence test
- Each `LoroDoc` gets a random 64-bit peer ID per instance; Loro's docs warn against reusing
  one across sessions. `set_peer_id` exists (we use it only to make tests repeatable).
  **verified**: `loro` `src/lib.rs`
- Export modes: `Snapshot` (state + full history), `shallow_snapshot(frontiers)` (state, no
  history before the frontiers), `updates(version vector)` (what the other side lacks).
  Importing a snapshot is lazy: `import` returns in about a millisecond and the cost appears
  when containers are first read. `LoroDoc::from_snapshot` is a little faster than
  `new()` + `import`. Updates whose predecessors are missing are kept pending and applied
  when those arrive. **verified**: `loro` docs; own measurements and tests, 2026-11-10
- Undoing the deletion of a regular child container recreates it **with a new ID** (Loro's
  own documentation of `UndoManager`). One reason our object IDs can't be Loro's container
  IDs. **verified**: `loro` `src/lib.rs`, 2026-11-10
- **Reading what a merge brought in:** `oplog_vv()` before and after `import`, then
  `VersionVector::sub_iter` gives the new spans per peer. `frontiers_to_vv` of the newest new
  op per peer gives everything the sender had seen; `before.sub_iter(&that)` gives the local
  changes the sender hadn't seen (concurrent ones). `export_json_in_id_span(span)` returns
  those changes as `JsonChange`s with real peer IDs, Lamport time and each op's container
  and content; a movable-list `set` carries the new value, an `insert` the inserted values.
  The JSON types are exported with `default-features = false`. **verified**: `loro` 1.17.1
  `src/lib.rs`, `loro-internal` `encoding/json_schema.rs` and `version.rs`; own tests
  (`crates/document/src/merge.rs`), 2026-11-11
- `UndoManager::add_exclude_origin_prefix` keeps commits with a given origin out of the undo
  history (`commit_with(CommitOptions::new().origin(..))`). Worked as described; no longer
  used. **verified**: own experiment, 2026-11-10

### Measurements (own, 2026-11-10)

Release builds on the development VM (4 vCPUs of a Ryzen 7 3800X, KVM, rustc 1.99.1), which
ran about a third slower that day than on 2026-11-09. Benchmark song (25,407 notes, 16,677
beats, 1,553 voices) / monster (203,256 notes). The first two tables come from throwaway
experiments that are not in the repository; the third from `tools/docbench`.

**Granularity** (build = write everything + commit; open = import a snapshot and read all):

| Shape | Loro ops | Build | Open | Snapshot | Live heap after build |
|---|---|---|---|---|---|
| Entry per note property (map per beat and note) | 145,839 / 1,166,684 | 238 ms / 2.1 s | 130 ms / 3.6 s | 2.2 / 17.9 MB | 53 / 420 MB |
| Note as one binary value in a map per beat | 77,887 / 623,068 | 77 ms / 0.75 s | 40 ms / 1.1 s | 1.7 / 13.7 MB | 28 / 227 MB |
| Beat as one binary value in a list per voice | 18,237 / 145,868 | 25 ms / 160 ms | 8 ms / 100 ms | 0.8 / 6.1 MB | 9 / 69 MB |
| Beat as one `LoroValue::Map` in a list per voice | same | 42 ms / 388 ms | 21 ms / 326 ms | 0.8 / 6.3 MB | 24 / 195 MB |
| Bar as one binary value in a map per staff | 2,548 / 20,356 | 3 ms / 25 ms | 4 ms / 29 ms | 0.6 / 5.1 MB | 1.4 / 11 MB |

- A single edit plus commit takes 3–5 µs in every shape (the first edit after opening
  0.1–0.6 ms).
- Opening from a shallow snapshot (import is slower, reading faster) took 73 ms instead of
  100 ms for the chosen shape on the monster in this experiment; in our document crate the
  two are the same (164 and 167 ms).

**Voice lists as different kinds of container** (beat-as-value shape, monster): regular map
children 165 ms build / 109 ms open; mergeable children 574 ms / 129 ms; root containers
plus a marker entry 161 ms / 101 ms. Listing 12,425 root containers with `get_value()` takes
78 ms, which is why we keep markers instead.

**Loro's undo manager** (our operations on top of it, `docbench`, before we replaced it):

| | Benchmark song | Monster |
|---|---|---|
| First undo | 4.8 ms | 39 ms |
| Median of 100 undos in a row; the 100th | 0.85 ms; 1.6 ms | 79 ms; 153 ms |
| Median of 1,000 undos in a row | 8.9 ms | not finished after 9 minutes |
| Undo of a 32-bar paste (128 / 512 voices) | 9.5 ms | 1.6 s |
| First undo in a document opened from a snapshot | 4.8 ms | 41 ms |

- In plain Loro (1,500 root movable lists of 10 values, one `set` per commit, 1,000 edits,
  then undo): step 1 0.3 ms, step 100 1.2 ms, step 300 4.8 ms, step 600 11.6 ms, step 999
  17 ms. With 12,000 lists the first steps take 0.7–1.6 ms, and 13–31 ms when the document
  was loaded from a snapshot. So the cost grows with the number of undos taken in a row and
  with the number of containers.
- The 1.17.0 release notes mention a movable-list undo change that avoids "work proportional
  to a large unchanged list"; what we measured on 1.17.1 is a different growth.
  **reported**: releases page, 2026-11-10

**Our document crate on Loro** (final design, `docbench --repeat 20`):

| | Benchmark song | Monster |
|---|---|---|
| Score → store | 27 ms | 217 ms |
| Snapshot → document with read model | 17 ms | 167 ms |
| Change a note (operation → read model updated): median / 99 % / slowest | 9 / 60 / 116 µs | 10 / 39 / 104 µs |
| Our undo, any depth | 5 µs | 5 µs |
| Insert a master bar | 0.28 ms | 1.6 ms |
| Snapshot export: first / later | 25 / 0.8 ms | 179 / 7 ms |
| Snapshot: with history / without / with history, deflated (`gzip -9`) | 687 / 370 / 374 KB | 5.5 / 3.0 / 3.0 MB |
| Update for one note change | 145 bytes | 145 bytes |
| Process memory growth with the document open | 19 MB | 128 MB |

**Merging concurrent changes** (`docbench --repeat 1`, 2026-11-11, same machine):

| | Benchmark song | Monster |
|---|---|---|
| One note change crossing one from the other side (live editing with a delay) | 0.1 ms | 0.1 ms |
| ~930–950 offline note changes against ~470 on the other side, all on beats both changed | 51–61 ms | **2.6–2.8 s** |
| For comparison: ~5,000 edits as one update, other side unchanged (2026-11-10) | 53 ms | 284 ms |
| Of that, our search for overridden changes (reading both sides' ops as JSON) | < 1 ms | < 1 ms |

- Nearly all of the 2.6–2.8 s is inside `LoroDoc::import` (1.6–2.6 s measured around the
  call), not in our code. Why concurrent history is so much dearer than a larger
  non-concurrent update was not investigated. **verified** (the numbers); cause unknown
- Correctness: 300 seeds × 500 random steps on three replicas (edits, our undo and redo,
  sync at random moments) converged, and the read model always matched the store.
  **verified**: `CONVERGENCE_SEEDS=300 CONVERGENCE_STEPS=500 cargo test --release -p
  document --test convergence`, 2026-11-10
- Loro in an unoptimized build is roughly ten times slower: our corpus test took 60 s, and
  6 s with `[profile.dev.package."*"] opt-level = 2`. **verified**: own measurement

## Dead ends

- `https://loro.dev/blog/v1.0` answers automated fetches with HTTP 403 (2026-11-10). Read it
  in a browser, or use the repository's docs.
- `https://crates.io/api/v1/crates/loro` returned no JSON to a plain `curl` (2026-11-10), so
  release years come from nowhere yet; `cargo info` gives versions but no dates.
- The GitHub releases page is long; the fetch tool returned only its first part verbatim and
  a summary of the rest, and the summary contradicted the verbatim part about the newest
  version. Only the verbatim part is used above.
- Using Loro's container IDs as our object IDs: values in lists have none, and undo of a
  deletion changes them.
- Mergeable children for the voice lists: correct, but 3.5 times slower to build than root
  containers.
- Probing root containers by name to find out which exist: `get_*` creates the handle, and
  the name then shows up in `get_value()`.
- Loro's `UndoManager` for our undo: see the measurements.

## Open questions

- Does Loro state in a primary source that every 1.x release reads documents written by
  earlier 1.x releases? Still open (2026-11-20). What we know: `encoding.rs` on Loro's main
  branch refuses obsolete encoding modes and answers a newer mode with
  `IncompatibleFutureEncodingError`, so an old reader fails cleanly instead of misreading.
  **reported**: the file on GitHub, read by a subagent on 2026-11-20. Dead end: the loro.dev
  1.0 post returned 403 to our fetcher (2026-11-20). Our native format (ADR 0007) also
  refuses documents with a newer format level of its own, so a misread can't happen silently
  on our side either.
- (Answered 2026-11-19: Loro 1.18.0 adopted; it no longer depends on `im`, `bitmaps` or
  `sized-chunks`, and their `deny.toml` exceptions are removed. Whether 1.18 changed the
  undo cost or the concurrent-merge cost on the monster is not re-measured: the benchmark
  songs are not on the machine that updated.)
- Is the undo cost known upstream? Not searched. Worth an issue with our reproduction, also
  about `/` in root names being accepted by the Rust API.
- How do the numbers look on the Windows test machine and under WebAssembly?
- Automerge on the same data: not measured, since Loro fits.
- Why does importing ~950 changes that are concurrent with ~470 local ones take 2.6 s on the
  monster, ten times a larger non-concurrent update? Does it grow with the size of the
  document, the number of concurrent ops, or the history? Profile before 2a (offline merge on
  reconnect); possibly an upstream issue.

## Changelog

- 2026-11-19: adopted 1.18.0 (deny exceptions removed, document format level and 19 new
  operations on top; benchmark numbers in the ADR); note reviewed, summary and dependency
  facts corrected
- 2026-11-19: Loro 1.18.0 drops `im` (open question answered)
- 2026-11-11: reading a merge's ops (for reporting overridden changes); cost of merging
  concurrent changes
- 2026-11-10: created during spike S1 (choice of granularity, container layout, undo)
- 2026-11-20: snapshot compatibility across versions: what `encoding.rs` shows (reported), loro.dev 403 as a dead end; still open
