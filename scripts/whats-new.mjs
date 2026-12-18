// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Writes the handbook's "What's new" page (plan §18.1, #408, #665):
//
//   node scripts/whats-new.mjs [--root <repository>] [--out <file>]
//
// The page is not kept in the repository (it is git-ignored). `npm run build` and `npm run dev`
// in handbook/ write it first, from
//
//   - the entry files in handbook/changes/ (one per change: `issue`, `added`, optional `area`,
//     then the text), and
//   - the release tags: every stable tag `vX.Y.Z` is a section. Its entries are the files that
//     are in the tag's tree and in no earlier stable tag's tree, read from the first tag that
//     has them, so a released entry never changes. The date is the tagged commit's.
//
// "Not released yet" is every entry file of the working tree that no stable tag contains. It
// is left out when it is empty and there is a release, so the handbook of a release opens with
// its version. A pre-release (HANDBOOK_VERSION=1.2.0-rc1, set by scripts/package-handbook.sh)
// is never a section: its entries since the last stable tag sit under its own version.
//
// Nothing is committed when a release is published: the tag is the only record. A build
// without tags (a shallow clone, a source archive) lists every entry as not released yet; in
// CI that is an error instead, because it would put a wrong page into a release.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { compareVersions } from "./assemble-handbook-site.mjs";

const CHANGES = "handbook/changes";
const PAGE = "handbook/src/content/docs/whats-new/index.md";
const STABLE_TAG = /^v(\d+\.\d+\.\d+)$/;
const PRERELEASE = /^\d+\.\d+\.\d+-[0-9A-Za-z.-]+$/;

// ---- the entry files ----------------------------------------------------------------------

function splitFrontMatter(what, text) {
  if (!text.startsWith("---\n")) throw new Error(`${what}: must start with a \`---\` front matter block`);
  const rest = text.slice(4);
  let front;
  let body;
  const close = rest.indexOf("\n---\n");
  if (close >= 0) {
    front = rest.slice(0, close);
    body = rest.slice(close + 5);
  } else if (rest.endsWith("\n---")) {
    front = rest.slice(0, -4);
    body = "";
  } else {
    throw new Error(`${what}: the front matter block is not closed by \`---\``);
  }
  const fields = [];
  for (const raw of front.split("\n")) {
    const line = raw.trimEnd();
    if (line === "" || line.startsWith("#")) continue;
    const colon = line.indexOf(":");
    if (colon < 0) throw new Error(`${what}: front matter line \`${line}\` is not \`key: value\``);
    fields.push([line.slice(0, colon).trim(), line.slice(colon + 1).trim()]);
  }
  return { fields, body: body.trim() };
}

/** `YYYY-MM-DD`, or `YYYY-MM-DDTHH:MM` (UTC) to order entries of one day. */
export function isAdded(text) {
  return /^\d{4}-\d{2}-\d{2}(T\d{2}:\d{2})?$/.test(text);
}

/** One entry file: `{ name, issue, area, added, text }`. Errors name the file. */
export function parseFragment(name, text) {
  const what = `${CHANGES}/${name}.md`;
  const { fields, body } = splitFrontMatter(what, text.replaceAll("\r\n", "\n"));
  let issue = null;
  let area = null;
  let added = null;
  for (const [key, value] of fields) {
    if (key === "issue") {
      if (!/^\d+$/.test(value)) throw new Error(`${what}: \`issue: ${value}\` is not a number`);
      issue = Number(value);
    } else if (key === "area") {
      area = value;
    } else if (key === "added") {
      if (!isAdded(value)) throw new Error(`${what}: \`added: ${value}\` is not YYYY-MM-DD or YYYY-MM-DDTHH:MM`);
      added = value;
    } else {
      throw new Error(`${what}: unknown front matter field \`${key}\` (issue, area, added)`);
    }
  }
  if (added === null) throw new Error(`${what}: needs \`added: YYYY-MM-DD\``);
  if (body === "") throw new Error(`${what}: the entry has no text`);
  if (body.startsWith("- ")) throw new Error(`${what}: write the entry's text without the leading \`- \`; the page adds it`);
  return { name, issue, area, added, text: body };
}

/** Newest first: `added` descending, then the file name. */
export function sortEntries(entries) {
  return [...entries].sort((a, b) => (a.added < b.added ? 1 : a.added > b.added ? -1 : a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
}

// ---- git ----------------------------------------------------------------------------------

function git(root, args) {
  return execFileSync("git", ["-C", root, ...args], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], maxBuffer: 64 * 1024 * 1024 });
}

function inRepository(root) {
  try {
    git(root, ["rev-parse", "--git-dir"]);
    return true;
  } catch {
    return false;
  }
}

/** The stable release tags, oldest version first: `[{ version, tag }]`. */
export function stableTags(root) {
  return git(root, ["tag", "--list", "v*"])
    .split("\n")
    .map((tag) => tag.trim())
    .filter((tag) => STABLE_TAG.test(tag))
    .map((tag) => ({ version: STABLE_TAG.exec(tag)[1], tag }))
    .sort((a, b) => compareVersions(a.version, b.version));
}

/** The file names (without `.md`) of the entries in a tag's tree. */
function namesAtTag(root, tag) {
  return git(root, ["ls-tree", "--name-only", `refs/tags/${tag}`, `${CHANGES}/`])
    .split("\n")
    .filter((file) => file.startsWith(`${CHANGES}/`) && file.endsWith(".md"))
    .map((file) => path.posix.basename(file, ".md"));
}

function tagDate(root, tag) {
  const seconds = Number(git(root, ["log", "-1", "--format=%ct", `refs/tags/${tag}^{commit}`]).trim());
  return new Date(seconds * 1000).toISOString().slice(0, 10);
}

/**
 * The releases, newest first (`{ version, date, entries }`), and the names of every entry
 * some stable tag has. An entry belongs to the first stable tag whose tree has it; the text is
 * the one in that tree.
 */
export function releasesFromTags(root) {
  const seen = new Set();
  const releases = [];
  for (const { version, tag } of stableTags(root)) {
    const entries = [];
    const names = namesAtTag(root, tag);
    for (const name of names) {
      if (seen.has(name)) continue;
      entries.push(parseFragment(name, git(root, ["show", `refs/tags/${tag}:${CHANGES}/${name}.md`])));
    }
    releases.push({ version, date: tagDate(root, tag), entries: sortEntries(entries) });
    for (const name of names) seen.add(name);
  }
  return { releases: releases.reverse(), seen };
}

// ---- the page -----------------------------------------------------------------------------

/** The entry files of the working tree. */
export function readWorkingEntries(root) {
  const dir = path.join(root, CHANGES);
  if (!fs.existsSync(dir)) return [];
  return fs
    .readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".md"))
    .map((entry) => parseFragment(entry.name.slice(0, -3), fs.readFileSync(path.join(dir, entry.name), "utf8")));
}

/** One entry as a Markdown list item: `- ` before the first line, two spaces before the rest. */
function bullet(text) {
  return text
    .split("\n")
    .map((line, i) => (i === 0 ? `- ${line}` : line === "" ? "" : `  ${line}`))
    .join("\n");
}

function list(entries) {
  return entries.map((entry) => bullet(entry.text)).join("\n\n");
}

/**
 * The page's text. `releases` newest first, `unreleased` the entries no stable tag has,
 * `heading` the title of their section.
 */
export function page({ unreleased, releases, heading = "Not released yet" }) {
  let text =
    "---\n# Generated by scripts/whats-new.mjs from handbook/changes and the release tags (#665): not kept in the repository.\n" +
    "title: What's new\ndescription: Changes in each version of Taktloft.\n---\n";
  if (unreleased.length > 0) {
    text += `\n## ${heading}\n\n${list(sortEntries(unreleased))}\n`;
  } else if (releases.length === 0) {
    text += `\n## ${heading}\n\nNothing yet.\n`;
  }
  for (const release of releases) {
    const entries = release.entries.length > 0 ? list(release.entries) : "No changes users can see.";
    text += `\n## ${release.version} (${release.date})\n\n${entries}\n`;
  }
  return text;
}

/**
 * The page of the repository at `root`. `version` is the version being built when it is a
 * release (HANDBOOK_VERSION), `ci` says that a build without the tags is an error.
 */
export function generate({ root, version = "", ci = false, warn = () => {} }) {
  const working = readWorkingEntries(root);
  let releases = [];
  let released = new Set();
  if (!inRepository(root)) {
    warn("not a git repository: every entry is listed as not released yet");
  } else {
    const shallow = git(root, ["rev-parse", "--is-shallow-repository"]).trim() === "true";
    if (shallow && ci) {
      throw new Error("this is a shallow clone: the release tags are missing, so the What's new page would be wrong. Fetch the whole history (actions/checkout: fetch-depth: 0).");
    }
    if (shallow) {
      warn("shallow clone: the release tags are not available, every entry is listed as not released yet");
    } else {
      ({ releases, seen: released } = releasesFromTags(root));
      if (/^\d+\.\d+\.\d+$/.test(version) && !releases.some((r) => r.version === version)) {
        warn(`there is no tag v${version}: its entries are listed as not released yet`);
      }
    }
  }
  const unreleased = working.filter((entry) => !released.has(entry.name));
  const heading = PRERELEASE.test(version) ? `${version} (pre-release)` : "Not released yet";
  return page({ unreleased, releases, heading });
}

function main() {
  const args = Object.fromEntries(
    process.argv
      .slice(2)
      .reduce((pairs, arg, i, all) => (arg.startsWith("--") ? [...pairs, [arg.slice(2), all[i + 1]]] : pairs), []),
  );
  const root = path.resolve(args.root ?? path.join(path.dirname(fileURLToPath(import.meta.url)), ".."));
  const out = path.resolve(args.out ?? path.join(root, PAGE));
  const text = generate({
    root,
    version: process.env.HANDBOOK_VERSION ?? "",
    ci: Boolean(process.env.CI),
    warn: (message) => console.warn(`whats-new: ${message}`),
  });
  fs.mkdirSync(path.dirname(out), { recursive: true });
  fs.writeFileSync(out, text);
  const sections = [...text.matchAll(/^## (.+)$/gm)].map((m) => m[1]);
  console.log(`whats-new: wrote ${path.relative(root, out)} (${sections.join("; ")})`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    main();
  } catch (error) {
    console.error(`whats-new: ${error.message}`);
    process.exit(1);
  }
}
