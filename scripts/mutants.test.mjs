// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Run: node --test scripts/*.test.mjs
import assert from "node:assert/strict";
import test from "node:test";
import { gatedPackages, report, zeroBased } from "./mutants.mjs";

test("only the Rust sources of the gated crates count, not their tests", () => {
  assert.deepEqual(
    gatedPackages([
      "crates/timing/src/lib.rs",
      "crates/document/src/ops/edit.rs",
      "crates/playback/tests/repeats.rs",
      "crates/model/Cargo.toml",
      "crates/engine/src/lib.rs",
      "ui/src/main.ts",
    ]),
    ["timing", "document"],
  );
  assert.deepEqual(gatedPackages(["crates/io-gp/tests/gp7.rs", "docs/PLAN.md"]), []);
});

test("shards are counted from 1 here and from 0 by cargo-mutants", () => {
  assert.equal(zeroBased("1/4"), "0/4");
  assert.equal(zeroBased("4/4"), "3/4");
  assert.throws(() => zeroBased("0/4"));
  assert.throws(() => zeroBased("5/4"));
  assert.throws(() => zeroBased("2"));
});

const run = { packages: ["timing"], caught: [], missed: [], timeout: [], unviable: [], status: 0, seconds: 3 };

test("all caught: passes, with the score", () => {
  const r = report({ ...run, caught: ["a", "b"], timeout: ["c"], unviable: ["d"] });
  assert.equal(r.ok, true);
  assert.match(r.markdown, /\*\*100\.0 %\*\*/);
  assert.match(r.markdown, /Every viable mutant was caught/);
});

test("a survivor fails and is listed", () => {
  const missed = "crates/timing/src/lib.rs:56:9: replace Rational::is_zero -> bool with true";
  const r = report({ ...run, caught: ["a"], missed: [missed], status: 2, shard: "2/4" });
  assert.equal(r.ok, false);
  assert.match(r.markdown, /\*\*50\.0 %\*\*/);
  assert.match(r.markdown, /shard 2\/4/);
  assert.ok(r.markdown.includes(`- \`${missed}\``));
});

test("no mutant in the diff passes", () => {
  const r = report(run);
  assert.equal(r.ok, true);
  assert.match(r.markdown, /No mutant in the changed code/);
});

test("a failed run fails even without survivors", () => {
  for (const status of [1, 4, null]) {
    const r = report({ ...run, caught: ["a"], status: status ?? 1 });
    assert.equal(r.ok, false, String(status));
    assert.match(r.markdown, /The run failed/);
  }
});

test("stopped when the time is up: passes without a survivor, and says what is left", () => {
  const r = report({ ...run, caught: ["a", "b"], unviable: ["c"], status: 1, stopped: true, total: 10 });
  assert.equal(r.ok, true);
  assert.match(r.markdown, /7 of 10 mutants not tested here/);
  assert.doesNotMatch(r.markdown, /The run failed|Every viable mutant/);
});

test("stopped with a survivor fails", () => {
  const r = report({ ...run, caught: ["a"], missed: ["b"], status: 1, stopped: true });
  assert.equal(r.ok, false);
  assert.match(r.markdown, /The rest not tested here/);
});
