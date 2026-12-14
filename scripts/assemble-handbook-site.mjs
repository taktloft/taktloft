// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Assembles the handbook site that GitHub Pages serves (#595, #256) from `next` (built from main)
// and the `handbook-v<version>.zip` of every release (scripts/package-handbook.sh, #594):
//
//   node scripts/assemble-handbook-site.mjs --zips <dir> --next <dir> --out <dir> [--domain <host>]
//
//   /                 the latest stable version (its `root/` build); a redirect to /next/ while
//                     there is no stable release
//   /next/            main, unreleased
//   /vX.Y.Z/          every stable version, kept for good (older patch versions by URL only);
//                     the pages of all but the latest tell search engines the latest one's page
//                     is the real one (`pointToLatest`, #596)
//   /vX.Y.Z-rcN/      the newest pre-release, while it is newer than the latest stable version;
//                     every other pre-release is a redirect to its final version, to the newest
//                     pre-release, or to the latest stable version
//   /versions.json    what the version dropdown reads (#596), see `versionsJson` below
//   /CNAME            the custom domain
//
// Nothing here talks to GitHub: the workflow downloads the zips first. The version rules are
// plain functions (exported, tried by scripts/assemble-handbook-site.test.mjs).

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

// ---- versions ------------------------------------------------------------------------------

const VERSION = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$/;

export function parseVersion(text) {
  const match = VERSION.exec(text);
  if (!match) throw new Error(`'${text}' is not a version number`);
  const [, major, minor, patch, pre] = match;
  return { text, core: [+major, +minor, +patch], pre: pre ? pre.split(".") : [] };
}

// Identifiers are compared as in semver, except that digit runs inside one count as numbers:
// rc2 < rc10.
function compareIdentifiers(a, b) {
  const numeric = (x) => /^\d+$/.test(x);
  if (numeric(a) && numeric(b)) return Math.sign(+a - +b);
  if (numeric(a)) return -1;
  if (numeric(b)) return 1;
  const parts = (x) => x.match(/\d+|\D+/g) ?? [];
  const [pa, pb] = [parts(a), parts(b)];
  for (let i = 0; i < Math.min(pa.length, pb.length); i++) {
    if (pa[i] === pb[i]) continue;
    if (/^\d/.test(pa[i]) && /^\d/.test(pb[i])) return Math.sign(+pa[i] - +pb[i]);
    return pa[i] < pb[i] ? -1 : 1;
  }
  return Math.sign(pa.length - pb.length);
}

export function compareVersions(a, b) {
  const [x, y] = [parseVersion(a), parseVersion(b)];
  for (let i = 0; i < 3; i++) if (x.core[i] !== y.core[i]) return Math.sign(x.core[i] - y.core[i]);
  if (!x.pre.length || !y.pre.length) return Math.sign(y.pre.length - x.pre.length); // a release is newer than its pre-releases
  for (let i = 0; i < Math.min(x.pre.length, y.pre.length); i++) {
    const c = compareIdentifiers(x.pre[i], y.pre[i]);
    if (c) return c;
  }
  return Math.sign(x.pre.length - y.pre.length);
}

const core = (version) => version.split("-")[0];
const series = (version) => core(version).split(".").slice(0, 2).join(".");
const folderOf = (version) => `v${version}`;

/**
 * Which version goes where. `releases` is [{ version, prerelease }].
 * Returns { latest, shownPre, stable, redirects }: the newest stable version (or null), the one
 * pre-release that is shown (the newest one that is newer than `latest`, or null), every stable
 * version newest first, and the pre-releases that only redirect, with their target path.
 */
export function plan(releases) {
  const byNewest = (a, b) => compareVersions(b.version, a.version);
  const stable = releases.filter((r) => !r.prerelease).sort(byNewest);
  const pre = releases.filter((r) => r.prerelease).sort(byNewest);
  const latest = stable[0]?.version ?? null;
  const shownPre = pre.find((r) => latest === null || compareVersions(r.version, latest) > 0)?.version ?? null;
  const redirects = pre
    .filter((r) => r.version !== shownPre)
    .map((r) => {
      const final = stable.find((s) => s.version === core(r.version));
      const target = final
        ? `/${folderOf(final.version)}/`
        : shownPre
          ? `/${folderOf(shownPre)}/`
          : latest
            ? `/${folderOf(latest)}/`
            : "/next/";
      return { version: r.version, target };
    });
  return { latest, shownPre, stable: stable.map((r) => r.version), redirects };
}

/**
 * The file the version dropdown reads (#596), at /versions.json:
 *   latest      { version, path: "/" }, or null before the first stable release
 *   prerelease  { version, path } while a pre-release is newer than latest, else null
 *   next        { path: "/next/" }
 *   stable      one entry per minor series, newest first: the newest patch version of it, with
 *               its own folder as the path ({ version, series, path }); includes latest
 * A frozen old build reads this file from the site root, so it lists newer versions too.
 */
export function versionsJson({ latest, shownPre, stable }) {
  const seen = new Set();
  const entries = [];
  for (const version of stable) {
    if (seen.has(series(version))) continue;
    seen.add(series(version));
    entries.push({ version, series: series(version), path: `/${folderOf(version)}/` });
  }
  return {
    latest: latest ? { version: latest, path: "/" } : null,
    prerelease: shownPre ? { version: shownPre, path: `/${folderOf(shownPre)}/` } : null,
    next: { path: "/next/" },
    stable: entries,
  };
}

// ---- files ---------------------------------------------------------------------------------

export function redirectPage(target, domain) {
  const url = domain ? `https://${domain}${target}` : target;
  return `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>Taktloft handbook</title>
<meta name="robots" content="noindex">
<link rel="canonical" href="${url}">
<meta http-equiv="refresh" content="0; url=${target}">
<p>The handbook is at <a href="${target}">${target}</a>.</p>
</html>
`;
}

/**
 * A page of a version that isn't the latest stable one (#596): its canonical link goes to the
 * same page at the site root (only if the root has that page), and unless it is the latest
 * version's own folder (the same pages as the root) it is `noindex`. A frozen build can't know
 * that a newer version came after it, so this happens when the site is assembled.
 * `exists(path)` says whether the root has the page; the canonical link is that of Starlight,
 * `https://<host>/<folder>/<page>/`.
 */
export function pointToLatest(html, folder, { noindex, exists }) {
  let result = html.replace(/<link rel="canonical" href="([^"]*)"\s*\/?>/, (whole, href) => {
    let url;
    try {
      url = new URL(href);
    } catch {
      return whole;
    }
    if (!url.pathname.startsWith(`/${folder}/`)) return whole;
    const page = url.pathname.slice(folder.length + 1);
    if (!exists(page)) return whole;
    url.pathname = page;
    return whole.replace(href, url.href);
  });
  if (noindex && !/<meta name="robots"/.test(result)) {
    result = result.replace("</head>", '<meta name="robots" content="noindex"></head>');
  }
  return result;
}

function pointFolderToLatest(out, folder, noindex) {
  const exists = (page) => fs.existsSync(path.join(out, page, "index.html"));
  const visit = (dir) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const file = path.join(dir, entry.name);
      if (entry.isDirectory()) visit(file);
      else if (entry.name.endsWith(".html")) {
        const html = fs.readFileSync(file, "utf8");
        const changed = pointToLatest(html, folder, { noindex, exists });
        if (changed !== html) fs.writeFileSync(file, changed);
      }
    }
  };
  visit(path.join(out, folder));
}

function writeRedirect(dir, target, domain) {
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "index.html"), redirectPage(target, domain));
}

function readZips(zipsDir) {
  const found = [];
  for (const name of fs.readdirSync(zipsDir).sort()) {
    if (!/^handbook-v.*\.zip$/.test(name)) continue;
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "handbook-zip-"));
    execFileSync("unzip", ["-q", path.join(zipsDir, name), "-d", dir]);
    const manifest = JSON.parse(fs.readFileSync(path.join(dir, "manifest.json"), "utf8"));
    parseVersion(manifest.version);
    found.push({ ...manifest, dir });
  }
  return found;
}

export function assemble({ zips, next, out, domain }) {
  const releases = readZips(zips);
  const versions = plan(releases.map((r) => ({ version: r.version, prerelease: r.prerelease })));
  const release = (version) => releases.find((r) => r.version === version);

  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });
  fs.cpSync(next, path.join(out, "next"), { recursive: true });

  // Every stable version, and the pre-release that is shown.
  for (const version of [...versions.stable, ...(versions.shownPre ? [versions.shownPre] : [])]) {
    const r = release(version);
    fs.cpSync(path.join(r.dir, r.folder), path.join(out, r.folder), { recursive: true });
  }
  for (const { version, target } of versions.redirects) writeRedirect(path.join(out, folderOf(version)), target, domain);

  // The site root: the newest stable version's own root build, or a redirect to /next/.
  if (versions.latest) {
    const r = release(versions.latest);
    if (!r.root) throw new Error(`${r.folder}: the zip of a stable release has no root build`);
    fs.cpSync(path.join(r.dir, "root"), out, { recursive: true });
    // Every other version's pages point to the latest one's.
    for (const version of [...versions.stable, ...(versions.shownPre ? [versions.shownPre] : [])]) {
      pointFolderToLatest(out, folderOf(version), version !== versions.latest);
    }
  } else {
    writeRedirect(out, "/next/", domain);
    fs.copyFileSync(path.join(next, "404.html"), path.join(out, "404.html"));
  }

  fs.writeFileSync(path.join(out, "versions.json"), JSON.stringify(versionsJson(versions), null, 2) + "\n");
  if (domain) fs.writeFileSync(path.join(out, "CNAME"), `${domain}\n`);
  for (const r of releases) fs.rmSync(r.dir, { recursive: true, force: true });
  return versions;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = Object.fromEntries(
    process.argv.slice(2).reduce((pairs, arg, i, all) => (arg.startsWith("--") ? [...pairs, [arg.slice(2), all[i + 1]]] : pairs), []),
  );
  for (const key of ["zips", "next", "out"]) {
    if (!args[key]) {
      console.error("usage: assemble-handbook-site.mjs --zips <dir> --next <dir> --out <dir> [--domain <host>]");
      process.exit(2);
    }
  }
  const v = assemble({ zips: args.zips, next: args.next, out: args.out, domain: args.domain });
  console.log(`assemble-handbook-site: latest ${v.latest ?? "none"}, pre-release ${v.shownPre ?? "none"}, stable ${v.stable.join(", ") || "none"}`);
}
