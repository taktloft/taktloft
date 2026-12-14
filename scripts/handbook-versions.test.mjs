// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The rules of the handbook's version dropdown and banner (#596):
// node --test scripts/*.test.mjs
import assert from "node:assert/strict";
import test from "node:test";
import { banner, candidates, currentVersion, entries, fill, selected } from "../handbook/src/lib/versions.mjs";

const versions = {
  latest: { version: "1.2.2", path: "/" },
  prerelease: { version: "1.3.0-rc1", path: "/v1.3.0-rc1/" },
  next: { path: "/next/" },
  stable: [
    { version: "1.2.2", series: "1.2", path: "/v1.2.2/" },
    { version: "1.1.4", series: "1.1", path: "/v1.1.4/" },
    { version: "1.0.0", series: "1.0", path: "/v1.0.0/" },
  ],
};

test("a build knows which version it is from its base", () => {
  assert.deepEqual(currentVersion("", versions), { kind: "latest", version: "1.2.2" });
  assert.deepEqual(currentVersion("/v1.2.2", versions), { kind: "latest", version: "1.2.2" });
  assert.deepEqual(currentVersion("/next", versions), { kind: "next" });
  assert.deepEqual(currentVersion("/v1.3.0-rc1", versions), { kind: "prerelease", version: "1.3.0-rc1" });
  assert.deepEqual(currentVersion("/v1.1.4/", versions), { kind: "old", version: "1.1.4" });
});

test("the dropdown lists latest, the release candidate, next, then the older minor series", () => {
  const list = entries(versions, currentVersion("", versions));
  assert.deepEqual(list.map((e) => [e.id, e.version ?? null, e.path]), [
    ["latest", "1.2.2", "/"],
    ["prerelease", "1.3.0-rc1", "/v1.3.0-rc1/"],
    ["next", null, "/next/"],
    ["old", "1.1.4", "/v1.1.4/"],
    ["old", "1.0.0", "/v1.0.0/"],
  ]);
});

test("the dropdown needs two entries", () => {
  const first = { latest: null, prerelease: null, next: { path: "/next/" }, stable: [] };
  assert.deepEqual(entries(first, currentVersion("/next", first)), []);
  assert.deepEqual(entries(null, { kind: "next" }), []);
  const rc = { ...first, prerelease: { version: "1.0.0-rc1", path: "/v1.0.0-rc1/" } };
  assert.equal(entries(rc, currentVersion("/next", rc)).length, 2);
});

test("an older patch version that has no entry gets one, selected", () => {
  const current = currentVersion("/v1.1.2", versions);
  const list = entries(versions, current, "/v1.1.2");
  assert.equal(list.at(-1).version, "1.1.2");
  assert.equal(selected(list, current), list.at(-1));
});

test("the entry of the page being read is the selected one", () => {
  for (const [base, id] of [["", "latest"], ["/next", "next"], ["/v1.3.0-rc1", "prerelease"], ["/v1.0.0", "old"]]) {
    const current = currentVersion(base, versions);
    assert.equal(selected(entries(versions, current, base), current).id, id, base);
  }
});

test("the same page of another version, else the home page of the language, else of the version", () => {
  assert.deepEqual(candidates("/v1.1.4/how-to/lyrics/", "/v1.1.4", "/", "#x"), ["/how-to/lyrics/#x", "/"]);
  assert.deepEqual(candidates("/de/how-to/lyrics/", "", "/v1.0.0/"), ["/v1.0.0/de/how-to/lyrics/", "/v1.0.0/de/", "/v1.0.0/"]);
  assert.deepEqual(candidates("/next/de/", "/next", "/v1.2.2/"), ["/v1.2.2/de/", "/v1.2.2/"]);
  assert.deepEqual(candidates("/v1.2.2/", "/v1.2.2", "/next/"), ["/next/"]);
  assert.deepEqual(candidates("/delta/", "", "/next/"), ["/next/delta/", "/next/"]);
});

test("the banner: nothing on the latest version, a notice on every other", () => {
  assert.equal(banner(versions, currentVersion("", versions)), null);
  assert.equal(banner(null, { kind: "next" }), null);
  assert.deepEqual(banner(versions, currentVersion("/next", versions)), { kind: "next", latest: "1.2.2" });
  assert.deepEqual(banner(versions, currentVersion("/v1.3.0-rc1", versions)), { kind: "prerelease", version: "1.3.0-rc1", latest: "1.2.2" });
  assert.deepEqual(banner(versions, currentVersion("/v1.0.0", versions)), { kind: "old", version: "1.0.0", latest: "1.2.2" });
});

test("fill puts the version into a text", () => {
  assert.equal(fill("Latest stable (v{version})", "1.2.2"), "Latest stable (v1.2.2)");
  assert.equal(fill("Next (unreleased)", undefined), "Next (unreleased)");
});
