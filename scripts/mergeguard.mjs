// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The merge guard (#632): whether a pull request may be merged without the owner, decided by
// rule, not by its author. `.github/workflows/merge-guard.yml` runs it on every pull request
// (and when its labels or description change).
//
// - Risky paths (OWNER_PATHS) and new `unsafe` code need the owner: the label `owner-approved`,
//   which only the owner sets (CLAUDE.md).
// - A pull request over SIZE_CAP changed lines, without generated files, lockfiles, tests
//   and handbook change notes, needs the owner too, or is split.
// - Always: the description closes an issue (`Closes #n`), and the branch contains its base
//   (it is up to date with `main`: no merge of a stale tree, #45).
//
//   node scripts/mergeguard.mjs --base REF --head REF [--body-file F] [--labels a,b] [--summary F]
//
// Exit code 1 when the pull request may not be merged as it is; the reasons are printed (and
// appended to --summary as Markdown, for the job summary).

import { execFileSync } from "node:child_process";
import { appendFileSync, readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

export const SIZE_CAP = 800;
export const APPROVAL_LABEL = "owner-approved";

// Paths whose changes need the owner, with why. A trailing / means everything below.
export const OWNER_PATHS = [
  [".github/", "CI, release and repository settings"],
  ["build.sh", "the build and check script"],
  ["build.ps1", "the build and check script"],
  ["scripts/", "build, release and CI scripts"],
  ["deny.toml", "the licence and advisory policy"],
  ["size-limits.toml", "the file size limits"],
  [".cargo/mutants.toml", "the mutants left out of mutation testing"],
  ["REUSE.toml", "licensing"],
  ["LICENSES/", "licensing"],
  ["CLAUDE.md", "the rules for agents"],
  [".claude/", "the agents' settings, hooks and skills"],
  ["crates/io-native/", "the Taktloft file format"],
  ["crates/io-gp/", "the Guitar Pro import"],
  ["crates/audio/", "the audio thread"],
];

/** Files that don't count towards the size: generated, lockfiles, tests, change notes, images. */
export function excludedFromSize(path) {
  return (
    /(^|\/)(Cargo\.lock|package-lock\.json)$/.test(path) ||
    /(^|\/)lint-baseline\.json$/.test(path) || // the lint baselines (#633), generated
    /\.gen\.ts$/.test(path) ||
    /^handbook\/src\/content\/docs\/(.+\/)?reference\/(file-formats|keyboard-shortcuts)\.md$/.test(path) ||
    /^handbook\/src\/content\/docs\/developers\/architecture\.svg$/.test(path) || // docgen
    path.startsWith("handbook/changes/") ||
    /(^|\/)tests?\//.test(path) ||
    /(^|\/)tests?\.rs$/.test(path) ||
    /_tests?\.rs$/.test(path) ||
    /\.test\.m?[jt]s$/.test(path) ||
    path.startsWith("ui/scripts/") ||
    path.startsWith("docs/design/")
  );
}

/**
 * The files of a `git diff --numstat -z --no-renames`: NUL-separated, so paths come unquoted.
 * Without -z git quotes a path with a tab, a newline or a non-ASCII byte (`".github/\303\244.yml"`),
 * and the quoted path would escape OWNER_PATHS (#657).
 */
export function parseNumstat(text) {
  return text
    .split("\0")
    .filter(Boolean)
    .map((record) => {
      const [added, deleted, ...rest] = record.split("\t");
      const path = rest.join("\t");
      return { path, added: added === "-" ? null : Number(added), deleted: deleted === "-" ? null : Number(deleted) };
    });
}

export function ownerPath(path) {
  for (const [prefix, why] of OWNER_PATHS) {
    if (prefix.endsWith("/") ? path.startsWith(prefix) : path === prefix) return why;
  }
  return null;
}

/** Added lines of Rust code (not comments) that use `unsafe`, from a `git diff -U0` of .rs files. */
export function unsafeAdditions(diff) {
  const found = [];
  let file = null;
  for (const line of diff.split("\n")) {
    if (line.startsWith("+++ ")) {
      file = line.replace(/^\+\+\+ (b\/)?/, "");
      continue;
    }
    if (!line.startsWith("+") || line.startsWith("+++")) continue;
    const code = line.slice(1).trim();
    if (code.startsWith("//")) continue;
    if (/\bunsafe\b/.test(code)) found.push(`${file}: ${code.slice(0, 80)}`);
  }
  return found;
}

/**
 * The verdict for a pull request.
 * files: [{ path, added, deleted }] (added/deleted null for binary files);
 * body: its description; labels: its label names; upToDate: whether the branch contains its
 * base; unsafeLines: from unsafeAdditions.
 * Returns { ok, blocking: [reasons], approved: [reasons the label covers], notes: [...] }.
 */
export function assess({ files, body, labels, upToDate, unsafeLines = [] }) {
  const blocking = [];
  const needsOwner = [];
  const notes = [];

  if (!/\b(close[sd]?|fix(e[sd])?|resolve[sd]?)\s+#\d+/i.test(body ?? "")) {
    blocking.push("The description doesn't close an issue: add `Closes #n` (CLAUDE.md: every change starts as an issue).");
  }
  if (!upToDate) {
    blocking.push("The branch doesn't contain the latest base: merge `main` into it (never rebase a pushed branch), then push.");
  }

  const risky = new Map();
  for (const f of files) {
    const why = ownerPath(f.path);
    if (why) risky.set(f.path, why);
  }
  if (risky.size > 0) {
    needsOwner.push(
      `Changes paths that need the owner: ${[...risky].map(([p, why]) => `\`${p}\` (${why})`).join(", ")}.`,
    );
  }
  if (unsafeLines.length > 0) {
    needsOwner.push(`Adds \`unsafe\` code: ${unsafeLines.slice(0, 5).map((l) => `\`${l}\``).join("; ")}${unsafeLines.length > 5 ? " …" : ""}.`);
  }

  const counted = files.filter((f) => f.added !== null && !excludedFromSize(f.path));
  const size = counted.reduce((sum, f) => sum + f.added + f.deleted, 0);
  const all = files.reduce((sum, f) => sum + (f.added ?? 0) + (f.deleted ?? 0), 0);
  notes.push(`Size: ${size} changed lines counted (cap ${SIZE_CAP}); ${all} with generated files, lockfiles, tests and change notes.`);
  if (size > SIZE_CAP) {
    needsOwner.push(`Changes ${size} lines (cap ${SIZE_CAP}, without generated files, lockfiles, tests and change notes): split it, or ask the owner.`);
  }

  const approved = labels.includes(APPROVAL_LABEL);
  if (approved) notes.push(`The owner approved it (label \`${APPROVAL_LABEL}\`).`);
  else blocking.push(...needsOwner.map((r) => `${r} The owner approves with the label \`${APPROVAL_LABEL}\`.`));
  return { ok: blocking.length === 0, blocking, approved: approved ? needsOwner : [], notes };
}

// --- Command line --------------------------------------------------------------------------

function git(...args) {
  return execFileSync("git", args, { encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
}

function main(argv) {
  const value = (name) => (argv.includes(name) ? argv[argv.indexOf(name) + 1] : undefined);
  const base = value("--base");
  const head = value("--head") ?? "HEAD";
  if (!base) {
    console.error("mergeguard: --base REF is needed");
    return 2;
  }
  const mergeBase = git("merge-base", base, head).trim();
  const files = parseNumstat(git("diff", "--numstat", "-z", "--no-renames", `${mergeBase}`, head));
  let upToDate = true;
  try {
    git("merge-base", "--is-ancestor", base, head);
  } catch {
    upToDate = false;
  }
  const unsafeLines = unsafeAdditions(git("diff", "-U0", mergeBase, head, "--", "*.rs"));
  const body = value("--body-file") ? readFileSync(value("--body-file"), "utf8") : "";
  const labels = (value("--labels") ?? "").split(",").map((l) => l.trim()).filter(Boolean);

  const verdict = assess({ files, body, labels, upToDate, unsafeLines });
  const lines = [
    `### Merge guard: ${verdict.ok ? "may be merged once CI passes" : "not yet"}`,
    "",
    ...verdict.blocking.map((r) => `- ❌ ${r}`),
    ...verdict.approved.map((r) => `- ✅ ${r} (approved)`),
    ...verdict.notes.map((r) => `- ${r}`),
  ];
  console.log(lines.join("\n"));
  if (value("--summary")) appendFileSync(value("--summary"), `${lines.join("\n")}\n`);
  return verdict.ok ? 0 : 1;
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) process.exit(main(process.argv.slice(2)));
