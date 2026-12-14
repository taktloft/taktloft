// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Run: node --test scripts/*.test.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { manifest, versionOfTag } from "./update-manifest.mjs";

const NAMES = (v) => [`Taktloft_${v}_x64-setup.exe`, `Taktloft_${v}_amd64.AppImage`, `Taktloft_${v}_amd64.deb`];
const withSignatures = (names) => names.flatMap((n) => [n, `${n}.sig`]);

/** What `tauri signer sign` writes for `file`, with the version when it got `--app-version`. */
const signature = (file, version) =>
  Buffer.from(
    `untrusted comment: signature\nAAAA\ntrusted comment: timestamp:1\tfile:${file}${version ? `\tversion:${version}` : ""}\nBBBB\n`,
  ).toString("base64");

test("a tag is a version with a v; a hyphen makes a pre-release", () => {
  assert.equal(versionOfTag("v1.2.3"), "1.2.3");
  assert.equal(versionOfTag("v0.1.0-pre2"), "0.1.0-pre2");
  for (const tag of ["1.2.3", "v1.2", "kit-rock-1", ""]) assert.throws(() => versionOfTag(tag), /not a release tag/);
});

test("every installer gets its URL on the release and its signature", () => {
  const files = withSignatures(NAMES("0.1.0-pre2").map((n) => `artifacts/${n}`));
  const read = (f) => `${signature(path.basename(f, ".sig"), "0.1.0-pre2")}\n`;
  const made = manifest({ tag: "v0.1.0-pre2", repo: "taktloft/taktloft", files, read, now: new Date("2026-12-14T10:00:00Z") });
  assert.equal(made.version, "0.1.0-pre2");
  assert.equal(made.pub_date, "2026-12-14T10:00:00.000Z");
  assert.deepEqual(Object.keys(made.platforms), ["windows-x86_64-nsis", "linux-x86_64-appimage", "linux-x86_64-deb"]);
  assert.deepEqual(made.platforms["windows-x86_64-nsis"], {
    signature: signature("Taktloft_0.1.0-pre2_x64-setup.exe", "0.1.0-pre2"),
    url: "https://github.com/taktloft/taktloft/releases/download/v0.1.0-pre2/Taktloft_0.1.0-pre2_x64-setup.exe",
  });
});

test("an installer without a signature, a missing platform or another version's file is an error", () => {
  const read = () => signature("f", "1.0.0");
  const all = withSignatures(NAMES("1.0.0"));
  assert.throws(() => manifest({ tag: "v1.0.0", repo: "a/b", files: all.filter((f) => f !== "Taktloft_1.0.0_amd64.deb.sig"), read }), /no signature/);
  assert.throws(() => manifest({ tag: "v1.0.0", repo: "a/b", files: all.filter((f) => !f.includes("AppImage")), read }), /linux-x86_64-appimage.*found 0/);
  assert.throws(() => manifest({ tag: "v1.0.1", repo: "a/b", files: all, read }), /not the installer of v1\.0\.1/);
  assert.throws(() => manifest({ tag: "v1.0.0", repo: "a/b", files: [...all, ...withSignatures(["Taktloft_1.0.0_amd64.deb"]).map((f) => `other/${f}`)], read }), /found 2/);
});

test("a signature for no version or another one is an error", () => {
  const files = withSignatures(NAMES("1.0.0"));
  for (const version of [null, "0.9.0"]) {
    const read = () => signature("f", version);
    assert.throws(() => manifest({ tag: "v1.0.0", repo: "a/b", files, read }), /not signed for 1\.0\.0/);
  }
});

test("the command line writes the file", () => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "manifest-"));
  for (const f of withSignatures(NAMES("2.0.0"))) {
    fs.mkdirSync(path.join(folder, "in", "x"), { recursive: true });
    fs.writeFileSync(path.join(folder, "in", "x", f), f.endsWith(".sig") ? `${signature("f", "2.0.0")}\n` : "binary");
  }
  const out = path.join(folder, "latest.json");
  execFileSync("node", [fileURLToPath(new URL("./update-manifest.mjs", import.meta.url)), "v2.0.0", "taktloft/taktloft", path.join(folder, "in"), out]);
  assert.equal(JSON.parse(fs.readFileSync(out, "utf8")).platforms["linux-x86_64-deb"].signature, signature("f", "2.0.0"));
  fs.rmSync(folder, { recursive: true });
});
