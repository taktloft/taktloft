<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0003: The document store (spike S1): Loro, one value per beat, our own IDs and undo

- **Status:** accepted, 2026-11-10. Measured on the Linux development VM, and on the Windows
  test machine on 2026-11-13 with the same results (within the budgets on both).
- **Spike:** S1 (plan §17)
- **Code:** `crates/document` (new), `crates/model` (IDs, meter regions), `tools/docbench`
  ([README](../../tools/docbench/README.md))

## Context

S1 decides whether the open-time promise survives storing the score in a CRDT (plan §20), and
how fine-grained the CRDT entries are (§9, rule 8). Exit criteria (§17): opening and importing
within the budgets of §16; the granularity decided; meter regions in the model, with tests.
The spike also had to show editing operations, undo and two replicas syncing, and to replace
the placeholder IDs of S0 (ADR 0001, decision 6).

Facts about Loro used here, with sources and our measurements:
[`knowledge/loro-crdt.md`](../../knowledge/loro-crdt.md).

## Decisions

1. **Loro stays** (1.18, MIT; 1.17 until 2026-11-19), used through maps and movable lists only. With the granularity
   of decision 2 it is far inside the budgets; Automerge, the plan's fallback, was not
   measured because nothing called for it.

2. **Granularity: one value per beat.** A beat with all its notes is one binary value; a
   voice of a bar is a movable list of beats. Measured before writing any real code, on the
   benchmark song / the monster (throwaway experiment, numbers in the Loro note):

   | Shape | Build the store | Open and read everything | Snapshot |
   |---|---|---|---|
   | One entry per note property | 238 ms / 2.1 s | 130 ms / 3.6 s | 2.2 / 17.9 MB |
   | Note as one value | 77 ms / 0.75 s | 40 ms / 1.1 s | 1.7 / 13.7 MB |
   | **Beat as one binary value** | **25 ms / 160 ms** | **8 ms / 100 ms** | **0.8 / 6.1 MB** |
   | Beat as one Loro map value | 42 ms / 388 ms | 21 ms / 326 ms | 0.8 / 6.3 MB |
   | Whole bar as one value | 3 ms / 25 ms | 4 ms / 29 ms | 0.6 / 5.1 MB |

   The first two break the monster's budgets on their own (import 1.5 s, open 1 s). The cost
   is per CRDT container and per entry, so the beat is the finest grain that is cheap; the
   bar would be cheaper still but would make two people working in the same bar overwrite
   each other.

   **What it means for merging:** changes to *different* beats of a bar merge. Two people
   changing the *same* beat at the same moment don't: the later change replaces the earlier
   one, on every replica (a beat is never half one and half the other). This is the trade
   rule 8 anticipated, one level up: per beat instead of per note.

3. **Every container is a named root container**, addressed by the IDs of what it holds, e.g.
   `v:<staff>:<bar>:<voice>` for a voice (layout in `crates/document/src/schema.rs`).
   Two people who fill the same empty bar then write into the same list, and both keep their
   notes. A list created as a child of a map entry exists once per creator and one of them
   wins: silent data loss. Loro's "mergeable" children solve the same problem but took 3.5
   times as long to build (574 ms instead of 161 ms on the monster). A marker in the staff's
   map (`v:<bar>:<voice>`) records which voices have a list, so opening doesn't have to probe
   four names per bar; markers are never removed.

4. **Bars are found by ID, never moved.** A staff's content is keyed by master bar ID (or
   local bar ID), so inserting, deleting or moving a master bar is one change to one list for
   all tracks (rule 3). A deleted bar's content stays in the store, invisible; it is back when
   the bar is, including what others wrote into it meanwhile. A section mark is stored with
   the master bar it starts at and a tempo change names its bar by ID, so both follow their
   bar.

5. **Our own IDs: `(origin, counter)`**, 12 bytes, stored inside the values. `origin` is 0
   for importers and otherwise the random number Loro draws per session (its peer ID);
   `counter` counts what that origin created. Loro's container IDs can't be the identity:
   values in lists have none, and a container deleted and restored by undo gets a new one
   (Loro documents this), which would break anything anchored to it, such as comments.
   Bars and voices have no ID of their own: a bar is (staff, master or local bar), a voice is
   (bar, slot 0–3).

6. **The read model is the plain `model::Score`**, not an arena with dense indices as rule 6
   proposed. The document re-reads exactly what Loro's change events name: one voice of one
   bar for a note edit. That costs about 10 µs per edit, and reading the whole monster takes
   60 ms, so the simpler structure is fast enough; an arena can replace it behind the same
   interface if layout (S2) needs one. The document reports what changed
   (`Document::take_changes`: this bar of this staff, the bar list, …), which is what
   incremental layout needs (§11).

7. **Operations name objects by ID and are resolved against the store**, not against
   positions in the read model. Local edits, undo and changes from other replicas all reach
   the read model the same way, through change events.

8. **Our own undo, not Loro's undo manager.** Performing an action returns the action that
   takes it back, by ID ("set this note's fret back to 5", "put this beat back in front of
   that one"); undo performs it as an ordinary operation. Loro's `UndoManager` was built in
   first and measured:

   | | Benchmark song | Monster |
   |---|---|---|
   | Loro undo, first step | 4.8 ms | 39 ms |
   | Loro undo, 100th step in a row | 1.6 ms | 153 ms |
   | Loro undo of the 32-bar paste | 9.5 ms | **1.6 s** |
   | Our undo, any step | 5 µs | 5 µs |
   | Our undo of the 32-bar paste | 3.8 ms | 16 ms |

   Loro's undo gets slower with every step taken in a row (in plain Loro, on 1,500 lists:
   0.3 ms for step 1, 12 ms for step 600) and with the number of containers; on the monster
   it misses the 8 ms keystroke budget by a factor of five to twenty. Ours costs what an
   edit costs. It is also more precise: because a beat is one value, Loro's undo of "change
   one fret" restores the whole beat as it was, discarding what a bandmate did to another
   note of the chord in the meantime; ours sets that one fret back. Where the target of an
   undo no longer exists, that part is skipped. Undo still only takes back the local
   replica's operations. The undo history is per session and not saved, as before.

9. **Values are packed by our own codec** (`codec.rs`): a format version byte, then fixed
   fields; enums by position in tables that are part of the format. A value with a newer
   version is refused, not guessed at.

10. **A separate crate, `document`**, instead of putting the CRDT binding into `model` as
    §19 proposed. Importers, layout and playback depend on `model` only and don't pull in
    Loro and its roughly 140 crates.

11. **Meter regions** are in the model (`model::MeterRegion`, plan §9) and in the store. A
    region is one value in its staff's map: first and last master bar by ID, and its local
    bars with ID, time signature and clef. The notes of local bars live in voice lists keyed
    by the local bar's ID, like those of any other bar, so every editing operation works in
    them unchanged. Nothing is enforced: `Score::region_problems` reports a region whose
    range is broken, that overlaps another, that crosses a section or whose bars don't add up
    to its master bars; `Score::staff_timeline` gives each staff's bars with exact start
    times, which is what time-aligned spacing needs (§11).

12. **The same object twice is shown once.** If two people undo the same deletion at the
    same time, each puts the beat (or master bar) back, and the list holds it twice. Reading
    shows the first, on every replica, and operations act on the first. The convergence test
    produces this regularly.

13. **Dependencies are optimized in debug builds** (`[profile.dev.package."*"]`): the corpus
    test of the document crate takes 6 s instead of 60 s. "Unmaintained" notices for crates
    that only Loro depends on are listed as exceptions in `deny.toml`, with the reason. Loro
    1.18 (adopted 2026-11-19) replaced `im`, `bitmaps` and `sized-chunks` by `imbl`, so
    only `atomic-polyfill` (via `heapless` 0.7, `postcard`) is left.

14. **A merge reports what it threw away** (added 2026-11-11). Last-writer-wins on a beat
    (decision 2) is acceptable; doing it silently is not. `Document::apply_updates` returns
    a list of `Override`s: each names a beat, where it is (staff, bar, voice), the session
    whose change is gone, the session whose change replaced it (or none, if the beat or its
    bar was deleted), and whether the lost change was made here. Both replicas report the
    same override, so the app can say "your change in bar 12 was replaced by Alex's" on one
    side and "Alex's change in bar 12 was replaced by yours" on the other.
    How (`merge.rs`): before the import the document notes its version; after it, the new
    changes and the local changes the sender hadn't seen are known. Only if both exist can
    anything have been overridden; then the beat values both sides wrote are read from
    Loro's operation log and compared with the merged beats. Reported: the same beat
    changed on both sides (with different results), and a beat changed on one side and
    deleted, alone or with its bar, on the other. Not reported yet: master bar properties,
    regions, staff properties and the other map entries, which are also last-writer-wins
    (they follow when their operations do, M2). Which person a session is belongs to the
    accounts of 2a.

15. **Format level and the editor's operations** (added 2026-11-19, M2). A `format` root map
    holds a key `level:<n>` for every format level a writer has reached; the document's level
    is the largest `n`, so concurrent writers merge to the union and the level never goes
    down. `document::FORMAT_LEVEL` (1) is what this version writes and reads: `from_score`
    and the first local operation of a session write it (in the same commit), and
    `Document::open` refuses a document above it (`Error::NewerFormat`). Rule: a change that
    older readers reject (a value version that adds fields) bumps the constant in the same
    commit; changes they can ignore (a new root container, a new staff key) don't. Beats are
    now value version 4 (a per-note dynamic, `NoteEffects::dynamic`, for the drum grid's
    velocity); older versions stay readable. A staff map has a `clef` key, the default clef of
    bars without a `b:<bar>` entry, so adding a track is O(1) and bars others insert
    meanwhile get the clef too. The full file-format decision follows in ADR 0006.
    **Level 2** (2026-11-20, M3): chords. A staff map has one `c:<chord>` entry per chord (name,
    diagram, shown or not; `codec::encode_chord`), and a beat refers to its chord by ID: beats
    with a chord are written as value version 5, all others stay version 4, so a song without
    chords keeps its size. Older readers would drop the reference, so `FORMAT_LEVEL` is 2 and
    they refuse the document. Chord operations (add, replace, remove) are last-writer-wins per
    chord; a beat's chord is a beat property (`SetBeatProperties`). Removing a chord leaves
    references on beats of others dangling, which the layout shows as no chord.
    **Lyrics** (2026-11-21, M3) stay in level 2, which is not released yet: a beat with lyrics is
    written as value version 6 (a flags byte for the chord reference, then the lyric lines, one
    string per line, up to five), and a reader of version 5 refuses it as too new instead of
    misreading it. Lyrics are a beat property (`SetBeatProperties`, undo included).
    **Grooves** (2026-11-21, M3) also stay in level 2: a section's groove (grid, swing as an
    exact fraction of 16-bit parts, template index, amount) is stored after the section's name
    in the master bar value, which is version 2 only for a bar whose section has one (flag
    `HAS_GROOVE`); a reader of version 1 refuses such a bar as too new. It is part of the
    section mark, so it moves, duplicates and merges with the section (`SetSectionGroove`, last
    writer wins per master bar; renaming a section keeps it, removing the section takes it).
    **Level 3** (2026-11-21, M3-7): automation lanes, in a new root container `automation` (ADR 0008).
    Older readers would ignore it silently, so the level was bumped.
    The operations added for the editor, each with its exact inverse, merge as follows:
    note effects, ties, beat properties, clearing and inserting beats: last-writer-wins per
    beat (inserts are always both kept); moving a note keeps its ID and fails with
    `Error::Occupied` if the target beat has a note on that string, pitch or piece; master bar
    properties and sections: last-writer-wins per master bar; tempo changes, song information,
    track properties, tuning and capo: last-writer-wins per map key (tempo changes added
    concurrently are both kept); adding tracks and inserting bars: both kept; removing a track
    only removes its ID from the list, so its maps and voices stay and undo (or a bandmate's
    concurrent edit) finds everything. Undo of a creation or deletion "puts back the same
    ID" (`PutTrack`, `PutSection`, `PutTempo`, `PutNotes`, `MoveNoteBack`); multi-object
    operations undo through `Action::Several`, which skips parts whose target is gone.
    `Document::created()` lists the IDs the last operation made, in order (the engine learns
    new beats and bars from it). `Change::MasterBar { bar }` reports a master bar whose
    properties or section changed without a new time or key signature, so layout only
    re-lays out that bar. The random convergence test covers all of them (80 seeds × 300
    steps passed).

## Results

Measured on 2026-11-10 with `docbench --repeat 20`, release build. Machine as in ADR 0001 (KVM
virtual machine, 4 vCPUs of an AMD Ryzen 7 3800X, rustc 1.99.1); it ran about a third slower
that day than on 2026-11-09 (the unchanged Guitar Pro import took 19.5 ms instead of 14.5 ms).
The Windows test machine (2026-11-13: Windows 11, the same Ryzen 7 3800X with all 8 cores,
the CI release build, `docbench` once per file) gives the same picture, slightly slower in the
store and faster in merges:

| Windows | Benchmark song | Monster |
|---|---|---|
| Guitar Pro import + into the store | 22 + 30 = **51 ms** | 100 + 218 = **317 ms** |
| Open a snapshot (store + read model) | **18 ms** | **133 ms** |
| Change a note: median / 99 % / slowest | 12 / 21 / 241 µs | 14 / 28 / 172 µs |
| Undo, redo: median | 7–8 µs | 7–8 µs |
| Paste 32 bars into all staves; undo | 4.7 ms; 4.3 ms | 19.4 ms; 18.9 ms |
| Save: first time / later / after the edits | 21.5 / 0.6 / 21.9 ms | 159 / 7 / 69 ms |
| ~950 offline edits against ~470; merging and reporting | 66 ms | **3.2 s** |

Linux VM:

| | Benchmark song | Monster | Budget (§16) |
|---|---|---|---|
| Notes | 25,407 | 203,256 | |
| Guitar Pro import + into the store | 20 + 27 = **46 ms** | 98 + 217 = **315 ms** | 500 ms / 1.5 s, including the first page |
| Open a snapshot (store + read model) | **17 ms** | **167 ms** | 300 ms / 1 s, including the first page |
| Change a note: median / 99 % / slowest | **9 / 60 / 116 µs** | **10 / 39 / 104 µs** | 8 ms, including layout and drawing |
| Type a note (new beat + note): median / 99 % | 12 / 114 µs | 14 / 62 µs | 8 ms |
| Undo, redo: median, any depth up to 1,000 | 5 µs | 5 µs | 8 ms |
| Insert a bar for all tracks / delete it | 0.28 / 0.24 ms | 1.6 / 1.4 ms | 8 ms |
| Paste 32 bars into all staves, one undo step | **4.5 ms** (7 staves) | **16 ms** (28 staves) | 50 ms, including layout |
| Save: first time / later / after ~5,000 edits | 25 / 0.8 / 23 ms | 179 / 7 / 74 ms | 100 / 200 ms |
| Snapshot with history (deflated) | 687 KB (374 KB) | 5.5 MB (3.0 MB) | |
| Snapshot without history | 370 KB | 3.0 MB | |
| Memory with the document open | 19 MB | 128 MB | 150 / 500 MB |
| One note change as a sync update; merging it | 145 bytes; 0.1 ms | 145 bytes; 0.13 ms | |
| ~5,000 edits as one update; merging it | 492 KB; 53 ms | 1.3 MB; 284 ms | |
| One edit crossing one from the other side; merging it | 0.1 ms | 0.1 ms | |
| ~950 offline edits against ~470 on the other side; merging and reporting them (2026-11-11) | 51–61 ms | **2.6–2.8 s** | |

- **Loro 1.18 (2026-11-19).** The benchmark song and the monster (`bench/corpus`, private)
  are not on the machine that made the update, so the table above is still 1.17's. On a small
  stand-in (alphaTab's `effects.gp5`, 32 bars, 121 notes; release build, 4 shared cores):
  change a note 6 µs median, type a note 22 µs, undo 14 µs, paste 16 bars 0.8 ms, open a
  snapshot 0.3 ms; no sign of a slowdown, but nothing that can be compared with the 10 %
  threshold either. **To do on the next run with the corpus:** `docbench --repeat 20` on both
  files and compare with the table. (On this tiny file docbench stops in its last step, the
  extra keystroke synced to a second replica, with "beat does not exist"; not investigated, the
  earlier steps of the run and the final read-model check passed.)
- **Exit criteria met.** Importing and opening leave more than 90 % (benchmark song) and
  about 80 % (monster) of their budgets to layout and drawing. The store's share of a
  keystroke is about a thousandth of the budget. Granularity is decided (decision 2). Meter
  regions are in the model and the store, with tests (decision 11).
- **The CRDT does not threaten the open-time promise** (plan §20), provided the grain is the
  beat.
- **Tests:** every operation with its undo and redo; two replicas for each kind of
  concurrent edit (different beats, the same beat, the same empty bar, a deleted bar that
  others wrote into, bars inserted at the same place, a moved bar, a region that stops
  fitting); a random test with three replicas, undo, redo and sync at random moments, which
  checks after every step that the read model equals a fresh read of the store, and at the
  end that all replicas agree (16 seeds × 300 steps in `cargo test`; 300 × 500 passed in a
  release build); and the corpus files, which must come back unchanged from the store.
- **What the random test found**, all fixed above: the voice marker must survive the undo of
  the operation that wrote it (otherwise a bandmate's beats in that voice vanish on reload);
  duplicate beats after two concurrent undos (decision 12).
- The document crate also **builds for WebAssembly** (`wasm32-unknown-unknown`), which the web
  viewer needs (§7); it was not run there.

## Consequences and open points

- **Same-beat conflicts are last-writer-wins** (decision 2), but no longer silent: the merge
  reports them (decision 14). Live co-editing (2b) should show where others are working, so
  that this stays rare; offline merges can hit it. The app has to show the report (2a,
  together with the visual diff, §14.1). If it turns out to matter, the merge can be made
  smarter per beat without changing the storage: the report already finds the beats where a
  three-way merge of the notes would help.
- **Merging large concurrent histories is slow on the monster**: about 950 offline edits
  against 470 on the other side take 2.6–2.8 s to merge, almost all of it inside Loro's
  import (finding the overrides costs under 1 ms). A single crossing edit takes 0.1 ms, so
  live editing is unaffected; a reconnect after a long offline session on a huge song is
  not. Merging belongs on a background thread anyway; the cause is to be profiled before 2a
  (Loro note, open questions).
- **Undo acts on the current state.** If A changes a fret from 5 to 7, B changes it to 9 and
  A undoes, the fret is 5: A's undo wins over B's later change to the very same note.
  Changes to anything else are untouched.
- **Format evolution** is settled at the level of the document (decision 15): an older app
  refuses a document whose format level is above its own instead of rewriting values it
  doesn't understand. The native file format (ADR 0006) describes it fully. The snapshot itself is Loro's format; that
  Loro 1.x keeps reading it is reported, not verified (Loro note).
- **History grows.** A snapshot keeps every change (the import alone is half of it). That is
  what versions and diffs (§14.1) need; when and how to trim it is a 2a decision. The compact
  snapshot exists for exports.
- **The first save of a freshly imported monster takes about 180–210 ms**, at the edge of the
  200 ms budget; later saves 7–74 ms. Saving belongs on a background thread anyway, and
  autosave can append updates (145 bytes per note change) instead of writing snapshots.
- **IDs make up a large part of the stored bytes** (12 bytes each, about 42,000 of them in
  the benchmark song). Storing the origin once per beat would shrink snapshots; only worth
  doing if cloud storage or sync size becomes a cost.
- **Who reads the read model, and from which thread,** is S2's question: layout runs in the
  background and playback compiles from it, while edits change it. The document hands out
  `&Score` and a list of changes; sharing bars cheaply between threads may need bars behind
  reference counts.
- **Loro is a heavy dependency**: about 140 crates, one of them unmaintained (decision 13),
  and its undo manager unusable for us. Its core (maps, movable lists, snapshots, sync) did
  everything asked of it, including 150,000 random concurrent steps without a divergence.
  Worth reporting upstream: the undo cost, and that the Rust API accepts container names
  with `/` that later make compact snapshots fail.
- **Operations cover the editor** (decision 15): notes and their effects, ties, moving,
  beats, voices, master bars and their properties, meter regions, sections, tempo, song
  information, tracks, tuning and capo. Merge reports (decision 14) still cover only beats;
  the other map entries follow.
- **Not done:** the Windows measurements; running under WebAssembly; a comparison with
  Automerge.
