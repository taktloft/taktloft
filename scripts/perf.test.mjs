// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Tests of the performance CI's verdict: node --test scripts/perf.test.mjs

import assert from "node:assert/strict";
import { test } from "node:test";
import { FAIL, judge, measured, median, report } from "./perf.mjs";

const run = (ms) => ({ song: "benchmark", tracks: 7, bars: 363, notes: 25878, ms: { import: ms }, best: { import: ms } });
/** Rounds of the import from [base, head] pairs in milliseconds. */
const rounds = (...pairs) => ({ benchmark: pairs.map(([base, head]) => ({ base: base === null ? null : run(base), head: run(head) })) });
const verdict = (...pairs) => judge(rounds(...pairs))[0].verdict;

test("medians", () => {
  assert.equal(median([3, 1, 2]), 2);
  assert.equal(median([4, 1, 2, 3]), 2.5);
});

test("the same speed is ok, a clear slowdown fails, one in between warns", () => {
  assert.equal(verdict([60, 61], [62, 60], [61, 61]), "ok");
  assert.equal(verdict([60, 90], [62, 92], [61, 91]), "fail");
  assert.equal(verdict([60, 70], [62, 71], [61, 72]), "warn");
  assert.equal(verdict([90, 60], [92, 62], [91, 61]), "ok");
});

test("a slow phase of the machine is no slowdown", () => {
  // Most of the change's runs were disturbed, but one shows it is as fast.
  assert.equal(verdict([60, 95], [61, 99], [60, 61], [62, 97]), "ok");
  // The base had one lucky run; next to each other the two are the same.
  assert.equal(verdict([40, 60], [61, 60], [60, 61], [62, 61]), "ok");
});

test("a difference nobody can feel is no slowdown", () => {
  assert.equal(verdict([0.1, 0.14], [0.1, 0.14], [0.1, 0.14]), "ok");
  assert.equal(verdict([0.4, 0.6], [0.4, 0.6], [0.4, 0.6]), "fail");
});

test("without a base the times are reported and nothing fails", () => {
  const results = { rounds: rounds([null, 60], [null, 700], [null, 700]), base: null, head: "0123456789", note: "Nothing to compare with." };
  assert.equal(judge(results.rounds)[0].verdict, "new");
  const { markdown, failed } = report(results);
  assert.equal(failed.length, 0);
  assert.match(markdown, /Nothing to compare with/);
  assert.match(markdown, /700 ms \| – \| – \| 500 ms \(over\)/);
  assert.doesNotMatch(markdown, /Nothing got slower/);
});

test("the report names what got slower and by how much", () => {
  const { markdown, failed } = report({ rounds: rounds([60, 90], [60, 90]), base: "aaaaaaaaaa", head: "bbbbbbbbbb", note: "" });
  assert.equal(failed.length, 1);
  assert.ok(failed[0].ratio > FAIL);
  assert.match(markdown, /Guitar Pro file → first page \(benchmark, \+50 %\)/);
  assert.match(markdown, /\| 60.0 ms \| 90.0 ms \| \+50 % \*\*slower\*\* \|/);
});

test("only changes to what is measured are measured", () => {
  assert.ok(measured(["crates/layout/src/page.rs"]));
  assert.ok(measured(["Cargo.lock", "README.md"]));
  assert.ok(measured(["crates/amp/vendor/NAM/dsp.cpp"]));
  assert.ok(!measured(["ui/src/main.ts", "handbook/changes/1-x.md", "tools/docgen/src/main.rs"]));
  assert.ok(!measured(["crates/layout/src/tests.rs", "crates/layout/src/tests/page.rs", "crates/engine/tests/golden.rs"]));
});
