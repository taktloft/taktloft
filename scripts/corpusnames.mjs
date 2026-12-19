// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// No corpus names in what is about to be pushed (#634; CLAUDE.md: songs in bench/corpus/ are
// private, their file names too). Local only: the corpus is git-ignored, so CI has none. Looks
// at the changes since the merge base with --base (default origin/main): the added lines and
// paths of the working tree against it, untracked files and the commit messages. It prints
// where a name appears, never the name.
//
//   node scripts/corpusnames.mjs [--base REF] [--corpus DIR]
//
// Exit code 1 when a corpus name appears; 0 (with a note) when there is no corpus.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { basename, dirname, extname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

/** Names shorter than this are too common to tell apart from ordinary words. */
export const MIN_LENGTH = 4;

/** The file stems below a corpus directory, lower case, without too short ones. */
export function corpusNames(dir) {
  const names = new Set();
  const walk = (d) => {
    for (const entry of readdirSync(d, { withFileTypes: true })) {
      if (entry.name.startsWith(".")) continue;
      if (entry.isDirectory()) walk(join(d, entry.name));
      else {
        const stem = basename(entry.name, extname(entry.name)).trim().toLowerCase();
        if (stem.length >= MIN_LENGTH) names.add(stem);
      }
    }
  };
  walk(dir);
  return [...names];
}

/** Whether a name appears in a line as a whole (not inside a longer word), ignoring case. */
export function containsName(line, name) {
  const text = line.toLowerCase();
  for (let i = text.indexOf(name); i >= 0; i = text.indexOf(name, i + 1)) {
    const before = text[i - 1] ?? " ";
    const after = text[i + name.length] ?? " ";
    if (!/[\p{L}\p{N}]/u.test(before) && !/[\p{L}\p{N}]/u.test(after)) return true;
  }
  return false;
}

/**
 * Where names appear: [{ where: "file:line" }]. sources: [{ file, lines: [[number, text]] }].
 */
export function findNames(sources, names) {
  const found = [];
  for (const { file, lines } of sources) {
    for (const [number, text] of lines) {
      if (names.some((n) => containsName(text, n))) found.push(`${file}:${number}`);
    }
  }
  return found;
}

/** Added lines per file from a `git diff -U0`, with their line numbers; paths count as line 0. */
export function addedLines(diff) {
  const sources = [];
  let current = null;
  let line = 0;
  for (const text of diff.split("\n")) {
    if (text.startsWith("+++ ")) {
      const file = text.replace(/^\+\+\+ (b\/)?/, "");
      current = { file, lines: file === "/dev/null" ? [] : [[0, file]] };
      sources.push(current);
    } else if (text.startsWith("@@")) {
      line = Number(/\+(\d+)/.exec(text)?.[1] ?? 0);
    } else if (current && text.startsWith("+")) {
      current.lines.push([line++, text.slice(1)]);
    }
  }
  return sources;
}

// --- Command line --------------------------------------------------------------------------

function git(...args) {
  return execFileSync("git", args, { encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
}

/** bench/corpus of this checkout, or of the main checkout when this is a worktree. */
function findCorpus() {
  const roots = [git("rev-parse", "--show-toplevel").trim(), dirname(resolve(git("rev-parse", "--git-common-dir").trim()))];
  return roots.map((r) => join(r, "bench", "corpus")).find((d) => existsSync(d));
}

function main(argv) {
  const value = (name) => (argv.includes(name) ? argv[argv.indexOf(name) + 1] : undefined);
  const corpus = value("--corpus") ?? findCorpus();
  if (!corpus || !existsSync(corpus)) {
    console.log("corpusnames: no bench/corpus here, nothing to check");
    return 0;
  }
  const names = corpusNames(corpus);
  const mergeBase = git("merge-base", value("--base") ?? "origin/main", "HEAD").trim();
  const sources = addedLines(git("diff", "-U0", "--no-color", "--no-ext-diff", "--text", mergeBase));
  for (const file of git("ls-files", "--others", "--exclude-standard", "-z").split("\0").filter(Boolean)) {
    if (statSync(file).size > 1024 * 1024) continue;
    const lines = readFileSync(file, "utf8").split("\n").map((t, i) => [i + 1, t]);
    sources.push({ file, lines: [[0, file], ...lines] });
  }
  for (const sha of git("rev-list", `${mergeBase}..HEAD`).split("\n").filter(Boolean)) {
    const lines = git("log", "-1", "--format=%B", sha).split("\n").map((t, i) => [i + 1, t]);
    sources.push({ file: `commit ${sha.slice(0, 9)} message`, lines });
  }
  const found = findNames(sources, names);
  for (const where of found) console.log(`a corpus name appears in ${where}`);
  console.log(`corpusnames: ${names.length} names checked, ${found.length} found`);
  return found.length > 0 ? 1 : 0;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) process.exit(main(process.argv.slice(2)));
