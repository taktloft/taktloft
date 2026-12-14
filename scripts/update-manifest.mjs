// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The update manifest of a release (#252): `latest.json`, which the app's updater reads to learn
// that this release exists, where each installer is and what signs it. The Release workflow
// makes it after signing the installers (`tauri signer sign`, one `<installer>.sig` beside each),
// and attaches it to the release; the app finds a release by this file (apps/desktop/src/
// releases.rs), so a release without one is never offered as an update.
//
// The manifest itself is not signed, so each installer is signed for its version (`--app-version`)
// and the app insists on that (#612); a signature for no or another version stops the run here.
//
//   node scripts/update-manifest.mjs <tag> <owner/repo> <folder with the installers and .sig> <output file>
//
// The format is Tauri's static update JSON. A platform is `<os>-<arch>-<bundle type>`, which is
// what the updater looks for first: the bundle type is what the running app was installed from
// (the NSIS setup program, the AppImage or the .deb), and each is replaced by the same kind.
// The functions are exported and tried by scripts/update-manifest.test.mjs.

import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

/** The installers an update can come from: file name pattern → platform key. */
export const PLATFORMS = [
  [/_x64-setup\.exe$/, "windows-x86_64-nsis"],
  [/_amd64\.AppImage$/, "linux-x86_64-appimage"],
  [/_amd64\.deb$/, "linux-x86_64-deb"],
];

/** The tag's version, or an error: a tag is `v1.2.3` or `v1.2.3-rc.1`. */
export function versionOfTag(tag) {
  const match = /^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/.exec(tag);
  if (!match) throw new Error(`'${tag}' is not a release tag (v1.2.3 or v1.2.3-rc.1)`);
  return match[1];
}

/** The version a signature was made for (`signer sign --app-version`), or null. A `.sig` file
 *  is the minisign signature in base64. */
export function signedVersion(signature) {
  const comment = Buffer.from(signature, "base64")
    .toString("utf8")
    .split("\n")
    .find((line) => line.startsWith("trusted comment: "));
  const field = comment?.slice("trusted comment: ".length).trim().split("\t").find((f) => f.startsWith("version:"));
  return field?.slice("version:".length) ?? null;
}

/**
 * The manifest. `files` are the paths of everything found (installers and `.sig` files);
 * `read` returns a file's text. Every platform needs exactly one installer with its signature.
 */
export function manifest({ tag, repo, files, read, now = new Date() }) {
  const version = versionOfTag(tag);
  const platforms = {};
  for (const [pattern, key] of PLATFORMS) {
    const found = files.filter((f) => pattern.test(path.basename(f)));
    if (found.length !== 1) throw new Error(`expected one installer for ${key}, found ${found.length}: ${found.join(", ") || "none"}`);
    const [installer] = found;
    const name = path.basename(installer);
    if (!name.includes(`_${version}_`)) throw new Error(`${name} is not the installer of ${tag}`);
    const signature = files.find((f) => f === `${installer}.sig`);
    if (!signature) throw new Error(`${name} has no signature (${name}.sig)`);
    const signed = read(signature).trim();
    if (signedVersion(signed) !== version) {
      throw new Error(`${name}.sig is not signed for ${version} (\`signer sign --app-version\`), so the app would refuse it`);
    }
    platforms[key] = {
      signature: signed,
      url: `https://github.com/${repo}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(name)}`,
    };
  }
  return {
    version,
    // The app shows the handbook's page of the version; this is for whoever reads the file.
    notes: `https://docs.taktloft.com/v${version}/whats-new/`,
    pub_date: now.toISOString(),
    platforms,
  };
}

function listFiles(folder) {
  return fs
    .readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.join(entry.parentPath, entry.name));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [tag, repo, folder, output] = process.argv.slice(2);
  if (!output) {
    console.error("usage: update-manifest.mjs <tag> <owner/repo> <folder> <output file>");
    process.exit(2);
  }
  try {
    const result = manifest({ tag, repo, files: listFiles(folder), read: (f) => fs.readFileSync(f, "utf8") });
    fs.writeFileSync(output, `${JSON.stringify(result, null, 2)}\n`);
    console.log(`${output}: ${tag}, ${Object.keys(result.platforms).join(", ")}`);
  } catch (error) {
    console.error(`update-manifest: ${error.message}`);
    process.exit(1);
  }
}
