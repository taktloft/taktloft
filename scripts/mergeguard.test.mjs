// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Run: node --test scripts/*.test.mjs
import assert from "node:assert/strict";
import test from "node:test";
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  APPROVAL_LABEL,
  SIZE_CAP,
  assess,
  closedIssues,
  excludedFromSize,
  ownerPath,
  parseNumstat,
  signoffProblems,
  unsafeAdditions,
} from "./mergeguard.mjs";

const small = [{ path: "ui/src/main.ts", added: 10, deleted: 2 }];
const ok = { files: small, body: "Closes #12", labels: [], upToDate: true };

test("a small change that closes an issue and is up to date may be merged", () => {
  const v = assess(ok);
  assert.equal(v.ok, true, v.blocking.join("\n"));
});

test("the description must close an issue", () => {
  assert.equal(assess({ ...ok, body: "Some change" }).ok, false);
  assert.equal(assess({ ...ok, body: "Refs #12" }).ok, false);
  for (const body of ["closes #3", "Fixes #3", "Resolves #3 and Closes #4", "fixed #3"]) {
    assert.equal(assess({ ...ok, body }).ok, true, body);
  }
});

test("a stale branch may not be merged, not even with the owner's label", () => {
  const v = assess({ ...ok, upToDate: false, labels: [APPROVAL_LABEL] });
  assert.equal(v.ok, false);
  assert.match(v.blocking.join(), /merge `main`/);
});

test("risky paths need the owner's label", () => {
  for (const path of [".github/workflows/ci.yml", "build.sh", "CLAUDE.md", ".claude/settings.json", "deny.toml", ".cargo/mutants.toml", "crates/io-native/src/lib.rs", "crates/document/src/codec/beat.rs", "crates/io-gp/src/gp5.rs", "crates/audio/src/graph.rs", "scripts/cloud-setup.sh"]) {
    assert.ok(ownerPath(path), path);
    const files = [{ path, added: 1, deleted: 0 }];
    assert.equal(assess({ ...ok, files }).ok, false, path);
    assert.equal(assess({ ...ok, files, labels: [APPROVAL_LABEL] }).ok, true, path);
  }
  for (const path of ["ui/src/main.ts", "crates/engine/src/lib.rs", "handbook/src/content/docs/index.md", "build.shx", "crates/io-audio/src/lib.rs", "crates/document/src/ops.rs", "crates/document/tests/properties.rs"]) {
    assert.equal(ownerPath(path), null, path);
  }
});

test("the size cap counts code, not generated files, lockfiles, tests or change notes", () => {
  const big = [{ path: "ui/src/a.ts", added: SIZE_CAP, deleted: 1 }];
  assert.equal(assess({ ...ok, files: big }).ok, false);
  assert.equal(assess({ ...ok, files: big, labels: [APPROVAL_LABEL] }).ok, true);
  assert.equal(assess({ ...ok, files: [{ path: "ui/src/a.ts", added: SIZE_CAP, deleted: 0 }] }).ok, true);
  const excluded = [
    "Cargo.lock",
    "ui/package-lock.json",
    "lint-baseline.json",
    "ui/lint-baseline.json",
    "handbook/src/content/docs/developers/architecture.svg",
    "ui/src/bridge/api.gen.ts",
    "handbook/changes/12-thing.md",
    "handbook/src/content/docs/reference/keyboard-shortcuts.md",
    "crates/model/tests/roundtrip.rs",
    "crates/model/src/tests.rs",
    "scripts/update-manifest.test.mjs",
    "ui/scripts/keyboard.mjs",
    "docs/design/issues/12/a.png",
  ];
  for (const path of excluded) assert.ok(excludedFromSize(path), path);
  const files = excluded.map((path) => ({ path, added: 1000, deleted: 0 }));
  // Tests and the rest don't count; `scripts/` is an owner path, though.
  assert.equal(assess({ ...ok, files: files.filter((f) => !f.path.startsWith("scripts/")) }).ok, true);
  // Binary files have no line counts.
  assert.equal(assess({ ...ok, files: [{ path: "ui/public/a.png", added: null, deleted: null }] }).ok, true);
});

test("new unsafe code needs the owner, comments don't count", () => {
  const diff = [
    "+++ b/crates/model/src/a.rs",
    "@@ -1,0 +1,3 @@",
    "+// unsafe is not used here",
    "+    let x = unsafe { std::mem::zeroed() };",
    "+unsafe impl Send for X {}",
    "+++ b/crates/model/src/b.rs",
    "-    unsafe { old() }",
  ].join("\n");
  const found = unsafeAdditions(diff);
  assert.equal(found.length, 2);
  assert.match(found[0], /^crates\/model\/src\/a\.rs: let x = unsafe/);
  assert.equal(assess({ ...ok, unsafeLines: found }).ok, false);
  assert.equal(assess({ ...ok, unsafeLines: found, labels: [APPROVAL_LABEL] }).ok, true);
});

test("paths git would quote still need the owner (#657)", () => {
  const files = parseNumstat("1\t0\t.github/workflows/\u00e4.yml\x002\t1\t.github/a\tb.yml\x00-\t-\tdocs/x.png\x00");
  assert.deepEqual(files, [
    { path: ".github/workflows/\u00e4.yml", added: 1, deleted: 0 },
    { path: ".github/a\tb.yml", added: 2, deleted: 1 },
    { path: "docs/x.png", added: null, deleted: null },
  ]);
  assert.equal(assess({ ...ok, files }).ok, false);
});

test("the command line reads such paths from git unquoted (#657)", () => {
  const dir = mkdtempSync(join(tmpdir(), "mergeguard-"));
  const git = (...args) => execFileSync("git", ["-C", dir, "-c", "user.name=t", "-c", "user.email=t@t", ...args]);
  try {
    git("init", "-q");
    writeFileSync(join(dir, "a.txt"), "a\n");
    git("add", "-A");
    git("commit", "-q", "-m", "base");
    mkdirSync(join(dir, ".github", "workflows"), { recursive: true });
    writeFileSync(join(dir, ".github", "workflows", "\u00e4.yml"), "on: push\n");
    writeFileSync(join(dir, "body.md"), "Closes #1\n");
    git("add", ".github");
    git("commit", "-q", "-m", "head");
    const script = new URL("./mergeguard.mjs", import.meta.url).pathname;
    const run = () =>
      execFileSync("node", [script, "--base", "HEAD~1", "--head", "HEAD", "--body-file", join(dir, "body.md")], {
        cwd: dir,
        encoding: "utf8",
      });
    assert.throws(run, (e) => e.status === 1 && /need the owner/.test(e.stdout));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("each closed issue says when it is done (#634)", () => {
  assert.deepEqual(closedIssues("Closes #3, fixes #4 and refs #5"), [3, 4]);
  const done = { number: 12, text: "**Done when:** it works" };
  assert.equal(assess({ ...ok, issues: [done] }).ok, true);
  assert.equal(assess({ ...ok, issues: [{ number: 12, text: "x\n### When is it done?\nsoon" }] }).ok, true);
  const v = assess({ ...ok, issues: [{ number: 12, text: "Just a wish" }] });
  assert.equal(v.ok, false);
  assert.match(v.blocking.join(), /#12 doesn't say when it is done/);
  // The owner's label doesn't replace it, and an unreadable issue blocks too.
  assert.equal(assess({ ...ok, labels: [APPROVAL_LABEL], issues: [{ number: 12, text: "" }] }).ok, false);
  assert.equal(assess({ ...ok, issues: [{ number: 12, error: "is not an issue of this repository." }] }).ok, false);
  // Not fetched (no token): a note, not a failure.
  assert.match(assess(ok).notes.join(), /wasn't checked/);
});

test("every commit is signed off by its author, a person (#634)", () => {
  const me = "Ann Example <1+ann@users.noreply.github.com>";
  const commit = { sha: "abcdef1234567", name: "Ann Example", email: "1+ann@users.noreply.github.com", signoffs: [me] };
  assert.deepEqual(signoffProblems([commit]), []);
  assert.equal(assess({ ...ok, commits: [commit] }).ok, true);
  // The login instead of the name, as on 1e2e20c.
  assert.deepEqual(signoffProblems([{ ...commit, signoffs: ["ann <1+ann@users.noreply.github.com>"] }]), []);
  // Merging main in (also GitHub's "Update branch") needs no sign-off.
  assert.deepEqual(signoffProblems([{ ...commit, name: "GitHub", email: "noreply@github.com", parents: 2, signoffs: [] }]), []);
  const bad = [
    { ...commit, signoffs: [] },
    { ...commit, signoffs: ["Claude <noreply@anthropic.com>"] },
    { ...commit, name: "Claude", email: "noreply@anthropic.com", signoffs: ["Claude <noreply@anthropic.com>"] },
    { ...commit, email: "noreply@anthropic.com", signoffs: ["Ann Example <noreply@anthropic.com>"] },
  ];
  for (const c of bad) {
    assert.equal(signoffProblems([c]).length, 1, JSON.stringify(c));
    assert.equal(assess({ ...ok, labels: [APPROVAL_LABEL], commits: [c] }).ok, false);
  }
});

test("German handbook pages change only in the translation batch (#634, #407)", () => {
  const de = { path: "handbook/src/content/docs/de/how-to/enter-tab.md", added: 3, deleted: 1 };
  const v = assess({ ...ok, files: [...small, de] });
  assert.equal(v.ok, false);
  assert.match(v.blocking.join(), /German handbook pages/);
  assert.equal(assess({ ...ok, files: [de], body: "Closes #700, part of the translation batch #255" }).ok, true);
  // Generated pages follow the code, with any feature.
  assert.equal(assess({ ...ok, files: [{ ...de, path: "handbook/src/content/docs/de/reference/keyboard-shortcuts.md", generated: true }] }).ok, true);
});
