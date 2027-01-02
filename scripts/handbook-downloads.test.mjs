// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The downloads of the handbook's installation page (#958):
// node --test scripts/*.test.mjs
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import test from "node:test";
import { detectSystem, downloadUrl, fileName, FILES, fillVersion, offeredVersion } from "../handbook/src/lib/downloads.mjs";

const root = new URL("../", import.meta.url);

test("the links lead to the files that the release workflow attaches", () => {
  const at = "https://github.com/taktloft/taktloft/releases/download";
  assert.equal(downloadUrl("windows", "0.1.0"), `${at}/v0.1.0/Taktloft_0.1.0_x64-setup.exe`);
  assert.equal(downloadUrl("deb", "0.1.0"), `${at}/v0.1.0/Taktloft_0.1.0_amd64.deb`);
  assert.equal(downloadUrl("appimage", "0.2.0-rc1"), `${at}/v0.2.0-rc1/Taktloft_0.2.0-rc1_amd64.AppImage`);
  // The bundler takes the first part of the names from here.
  const app = JSON.parse(readFileSync(new URL("apps/desktop/tauri.conf.json", root), "utf8"));
  assert.equal(app.productName, "Taktloft");
});

test("without a version, the links lead to the page with all releases", () => {
  for (const file of FILES) assert.equal(downloadUrl(file, undefined), "https://github.com/taktloft/taktloft/releases");
  assert.equal(fileName("deb", undefined), "Taktloft_…_amd64.deb");
});

test("the version goes into every file name of a command", () => {
  const command = "chmod +x Taktloft_…_amd64.AppImage\n./Taktloft_…_amd64.AppImage";
  assert.equal(fillVersion(command, "1.2.3"), "chmod +x Taktloft_1.2.3_amd64.AppImage\n./Taktloft_1.2.3_amd64.AppImage");
  assert.equal(fillVersion(command, undefined), command);
});

test("the installation pages name the installers as they are called", () => {
  for (const page of ["getting-started/install.mdx", "de/getting-started/install.mdx"]) {
    const text = readFileSync(new URL(`handbook/src/content/docs/${page}`, root), "utf8");
    const names = new Set(text.match(/Taktloft_…_[\w-]+\.[A-Za-z]+/g));
    assert.deepEqual([...names].sort(), FILES.map((file) => fileName(file)).sort(), page);
  }
});

test("/next/ offers the latest stable version, or the pre-release while there is none", () => {
  const prerelease = { version: "0.2.0-rc1", path: "/v0.2.0-rc1/" };
  assert.equal(offeredVersion({ latest: { version: "0.1.0", path: "/" }, prerelease }), "0.1.0");
  assert.equal(offeredVersion({ latest: null, prerelease }), "0.2.0-rc1");
  assert.equal(offeredVersion({ latest: null, prerelease: null }), undefined);
  assert.equal(offeredVersion(null), undefined);
});

test("the system comes from the browser's own data where it has it", () => {
  const system = (platform, mobile = false) => detectSystem({ userAgentData: { platform, mobile }, userAgent: "Windows NT" });
  assert.equal(system("Windows"), "windows");
  assert.equal(system("Linux"), "linux");
  assert.equal(system("macOS"), "macos");
  assert.equal(system("Android", true), null);
  assert.equal(system("Linux", true), null);
  assert.equal(system("Chrome OS"), null);
});

test("other browsers: the system comes from the user agent", () => {
  const system = (userAgent, maxTouchPoints = 0) => detectSystem({ userAgent, maxTouchPoints });
  assert.equal(system("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0", 10), "windows");
  assert.equal(system("Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0"), "linux");
  const mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
  assert.equal(system(mac), "macos");
  assert.equal(system(mac, 5), null, "an iPad that says it is a Mac");
  assert.equal(system("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148"), null);
  assert.equal(system("Mozilla/5.0 (Android 15; Mobile; rv:140.0) Gecko/140.0 Firefox/140.0"), null);
  assert.equal(system("Mozilla/5.0 (Linux; Android 15; Tablet) AppleWebKit/537.36"), null);
  assert.equal(system("Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36"), null);
  assert.equal(system("Mozilla/5.0 (X11; FreeBSD amd64; rv:140.0) Gecko/20100101 Firefox/140.0"), null);
  assert.equal(system(""), null);
});

test("a release's handbook needs a tag with its v, which the links contain", { skip: process.platform === "win32" }, () => {
  const run = spawnSync("bash", ["scripts/package-handbook.sh", "0.1.0", "stable"], { cwd: root, encoding: "utf8" });
  assert.equal(run.status, 1);
  assert.match(run.stderr, /'0\.1\.0' is not a release tag/);
});
