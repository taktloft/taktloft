// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Run: node --test scripts/*.test.mjs   (the handbook workflow runs it before it assembles the site, #595)
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { assemble, compareVersions, plan, pointToLatest, versionsJson } from "./assemble-handbook-site.mjs";

const stable = (version) => ({ version, prerelease: false });
const pre = (version) => ({ version, prerelease: true });

test("versions sort as semver, release candidates by number", () => {
  const sorted = ["1.10.0", "1.2.0", "1.2.0-rc10", "1.2.0-rc2", "1.2.0-beta.1", "1.2.1"].sort(compareVersions);
  assert.deepEqual(sorted, ["1.2.0-beta.1", "1.2.0-rc2", "1.2.0-rc10", "1.2.0", "1.2.1", "1.10.0"]);
});

test("before the first stable release the newest pre-release is shown", () => {
  const p = plan([pre("0.1.0-rc1"), pre("0.1.0-rc2")]);
  assert.equal(p.latest, null);
  assert.equal(p.shownPre, "0.1.0-rc2");
  assert.deepEqual(p.redirects, [{ version: "0.1.0-rc1", target: "/v0.1.0-rc2/" }]);
});

test("a pre-release ahead of the latest stable version is shown", () => {
  const p = plan([stable("1.2.0"), stable("1.2.1"), pre("1.3.0-rc1")]);
  assert.equal(p.latest, "1.2.1");
  assert.equal(p.shownPre, "1.3.0-rc1");
  assert.deepEqual(p.redirects, []);
});

test("once the final version ships its pre-releases redirect to it", () => {
  const p = plan([stable("1.2.1"), stable("1.3.0"), pre("1.3.0-rc1"), pre("1.3.0-rc2")]);
  assert.equal(p.latest, "1.3.0");
  assert.equal(p.shownPre, null);
  assert.deepEqual(p.redirects, [
    { version: "1.3.0-rc2", target: "/v1.3.0/" },
    { version: "1.3.0-rc1", target: "/v1.3.0/" },
  ]);
});

test("an abandoned pre-release redirects to the latest stable version", () => {
  const p = plan([stable("1.3.0"), pre("1.2.5-rc1")]);
  assert.equal(p.shownPre, null);
  assert.deepEqual(p.redirects, [{ version: "1.2.5-rc1", target: "/v1.3.0/" }]);
});

test("the dropdown lists the newest patch version of each minor series", () => {
  const json = versionsJson(plan([stable("1.2.0"), stable("1.2.1"), stable("1.1.4"), stable("1.2.2"), pre("1.3.0-rc1")]));
  assert.deepEqual(json.latest, { version: "1.2.2", path: "/" });
  assert.deepEqual(json.prerelease, { version: "1.3.0-rc1", path: "/v1.3.0-rc1/" });
  assert.deepEqual(json.next, { path: "/next/" });
  assert.deepEqual(json.stable, [
    { version: "1.2.2", series: "1.2", path: "/v1.2.2/" },
    { version: "1.1.4", series: "1.1", path: "/v1.1.4/" },
  ]);
});

// A site from fake zips: one tiny page per folder.
function fakeZip(dir, version, prerelease) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "fake-"));
  const folder = `v${version}`;
  const page = (name) => {
    fs.mkdirSync(path.join(work, name), { recursive: true });
    fs.writeFileSync(path.join(work, name, "index.html"), `<p>${name}</p>`);
  };
  page(folder);
  if (!prerelease) page("root");
  fs.writeFileSync(path.join(work, "manifest.json"), JSON.stringify({ version, folder, prerelease, root: !prerelease }));
  execFileSync("zip", ["-qr", path.join(dir, `handbook-${folder}.zip`), "."], { cwd: work });
}

test("assemble builds the site folders, the root, the redirects, versions.json and CNAME", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "assemble-"));
  const zips = path.join(tmp, "zips");
  const next = path.join(tmp, "next");
  const out = path.join(tmp, "out");
  fs.mkdirSync(zips);
  fs.mkdirSync(next);
  fs.writeFileSync(path.join(next, "index.html"), "<p>next</p>");
  fs.writeFileSync(path.join(next, "404.html"), "<p>404</p>");
  fakeZip(zips, "1.0.0", false);
  fakeZip(zips, "1.1.0", false);
  fakeZip(zips, "1.1.0-rc1", true);
  fakeZip(zips, "1.2.0-rc1", true);

  assemble({ zips, next, out, domain: "docs.example.org" });
  const read = (p) => fs.readFileSync(path.join(out, p), "utf8");
  assert.equal(read("index.html"), "<p>root</p>");
  assert.equal(read("next/index.html"), "<p>next</p>");
  assert.equal(read("v1.0.0/index.html"), "<p>v1.0.0</p>");
  assert.equal(read("v1.1.0/index.html"), "<p>v1.1.0</p>");
  assert.equal(read("v1.2.0-rc1/index.html"), "<p>v1.2.0-rc1</p>");
  assert.match(read("v1.1.0-rc1/index.html"), /url=\/v1\.1\.0\//);
  assert.equal(read("CNAME"), "docs.example.org\n");
  const json = JSON.parse(read("versions.json"));
  assert.equal(json.latest.version, "1.1.0");
  assert.equal(json.prerelease.version, "1.2.0-rc1");
  assert.deepEqual(json.stable.map((s) => s.version), ["1.1.0", "1.0.0"]);
});

test("without a stable release the root redirects to /next/", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "assemble-"));
  const zips = path.join(tmp, "zips");
  const next = path.join(tmp, "next");
  fs.mkdirSync(zips);
  fs.mkdirSync(next);
  fs.writeFileSync(path.join(next, "index.html"), "<p>next</p>");
  fs.writeFileSync(path.join(next, "404.html"), "<p>404</p>");
  assemble({ zips, next, out: path.join(tmp, "out"), domain: "docs.example.org" });
  assert.match(fs.readFileSync(path.join(tmp, "out", "index.html"), "utf8"), /url=\/next\//);
  assert.equal(JSON.parse(fs.readFileSync(path.join(tmp, "out", "versions.json"), "utf8")).latest, null);
});

// ---- the canonical link and noindex of the versions that aren't the latest (#596) ----------

const starlightPage = (folder, page) =>
  `<!doctype html><html><head><meta charset="utf-8"><link rel="canonical" href="https://docs.example.org/${folder}/${page}"/></head><body>${folder}/${page}</body></html>`;

test("pointToLatest sends the canonical link to the root's page and adds noindex", () => {
  const html = starlightPage("v1.0.0", "how-to/lyrics/");
  const done = pointToLatest(html, "v1.0.0", { noindex: true, exists: () => true });
  assert.match(done, /<link rel="canonical" href="https:\/\/docs\.example\.org\/how-to\/lyrics\/"\/>/);
  assert.match(done, /<meta name="robots" content="noindex"><\/head>/);
});

test("pointToLatest keeps the canonical link of a page the root doesn't have", () => {
  const html = starlightPage("v1.0.0", "old-page/");
  const done = pointToLatest(html, "v1.0.0", { noindex: true, exists: () => false });
  assert.match(done, /href="https:\/\/docs\.example\.org\/v1\.0\.0\/old-page\/"/);
  assert.match(done, /noindex/);
});

test("pointToLatest leaves the latest version's own pages indexable", () => {
  const done = pointToLatest(starlightPage("v1.1.0", "a/"), "v1.1.0", { noindex: false, exists: () => true });
  assert.match(done, /href="https:\/\/docs\.example\.org\/a\/"/);
  assert.doesNotMatch(done, /noindex/);
});

test("assemble marks the older versions and the release candidate, not the latest", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "assemble-"));
  const zips = path.join(tmp, "zips");
  const next = path.join(tmp, "next");
  fs.mkdirSync(zips);
  fs.mkdirSync(next);
  fs.writeFileSync(path.join(next, "index.html"), "<p>next</p>");
  const fake = (version, prerelease) => {
    const work = fs.mkdtempSync(path.join(os.tmpdir(), "fake-"));
    const write = (folder, base) => {
      fs.mkdirSync(path.join(work, folder), { recursive: true });
      fs.writeFileSync(path.join(work, folder, "index.html"), starlightPage(base, ""));
    };
    write(`v${version}`, `v${version}`);
    if (!prerelease) write("root", "");
    fs.writeFileSync(path.join(work, "manifest.json"), JSON.stringify({ version, folder: `v${version}`, prerelease, root: !prerelease }));
    execFileSync("zip", ["-qr", path.join(zips, `handbook-v${version}.zip`), "."], { cwd: work });
  };
  fake("1.0.0", false);
  fake("1.1.0", false);
  fake("1.2.0-rc1", true);
  const out = path.join(tmp, "out");
  assemble({ zips, next, out, domain: "docs.example.org" });
  const read = (p) => fs.readFileSync(path.join(out, p, "index.html"), "utf8");
  for (const old of ["v1.0.0", "v1.2.0-rc1"]) {
    assert.match(read(old), /noindex/, old);
    assert.match(read(old), /<link rel="canonical" href="https:\/\/docs\.example\.org\/"\/>/, old);
  }
  assert.doesNotMatch(read("v1.1.0"), /noindex/);
  assert.match(read("v1.1.0"), /<link rel="canonical" href="https:\/\/docs\.example\.org\/"\/>/);
  assert.doesNotMatch(read(""), /noindex/);
  assert.doesNotMatch(read("next"), /noindex/);
});
