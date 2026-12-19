// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Run: node --test scripts/*.test.mjs
import assert from "node:assert/strict";
import test from "node:test";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { addedLines, containsName, corpusNames, findNames } from "./corpusnames.mjs";

test("corpus names are the file stems, lower case, without short ones", () => {
  const dir = mkdtempSync(join(tmpdir(), "corpusnames-"));
  try {
    mkdirSync(join(dir, "sub"));
    for (const f of ["Some Song.gp", "sub/other_tune.gp5", "ab.gp", ".hidden.gp"]) writeFileSync(join(dir, f), "");
    assert.deepEqual(corpusNames(dir).sort(), ["other_tune", "some song"]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a name counts as a whole, ignoring case", () => {
  assert.ok(containsName("Imports SOME SONG.gp fine", "some song"));
  assert.ok(containsName("(other_tune)", "other_tune"));
  assert.ok(!containsName("awesome songs", "some song"));
  assert.ok(!containsName("nothing here", "some song"));
});

test("added lines and paths of a diff are searched, with their line numbers", () => {
  const diff = [
    "diff --git a/docs/a.md b/docs/a.md",
    "--- a/docs/a.md",
    "+++ b/docs/a.md",
    "@@ -3,0 +4,2 @@",
    "+fine",
    "+the other_tune bar",
    "-other_tune was here",
    "+++ b/docs/other_tune.md",
    "@@ -0,0 +1 @@",
    "+x",
  ].join("\n");
  assert.deepEqual(findNames(addedLines(diff), ["other_tune"]), ["docs/a.md:5", "docs/other_tune.md:0"]);
});
