// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The installers the installation page offers (#958): their names, where they are, and which
// system the reader has. The handbook of a release links to that release's own files, so the
// links are written when it is built (HANDBOOK_VERSION). `/next/` has no version: there the
// browser fills in the one that `/versions.json` names.
//
// Plain functions, tried by scripts/handbook-downloads.test.mjs.

export const RELEASES = "https://github.com/taktloft/taktloft/releases";

/** Stands for the version in the pages' file names: `Taktloft_…_amd64.deb`. Without what follows,
 *  because the syntax colours can split the name there. */
const PLACEHOLDER = "Taktloft_…";

// As the Tauri bundler names them (release.yml attaches them under these names).
const ENDINGS = {
  windows: "x64-setup.exe",
  deb: "amd64.deb",
  appimage: "amd64.AppImage",
};

export const FILES = Object.keys(ENDINGS);

/** The name of an installer; without a version, with the placeholder. */
export const fileName = (file, version) => fillVersion(`${PLACEHOLDER}_${ENDINGS[file]}`, version);

/** Where an installer is; without a version, the page with all releases. */
export const downloadUrl = (file, version) =>
  version ? `${RELEASES}/download/v${version}/${fileName(file, version)}` : RELEASES;

/** Puts the version into the file names of a text. */
export const fillVersion = (text, version) =>
  version ? text.replaceAll(PLACEHOLDER, `Taktloft_${version}`) : text;

/** The version `/next/` offers: the latest stable one, or the pre-release while there is none. */
export const offeredVersion = (versions) => versions?.latest?.version ?? versions?.prerelease?.version;

/** The reader's system, from the browser's `navigator`: "windows", "linux", "macos", or null for
 *  a phone, a tablet and everything else Taktloft can't be installed on. */
export function detectSystem({ userAgentData, userAgent = "", maxTouchPoints = 0 }) {
  if (userAgentData?.platform) {
    if (userAgentData.mobile) return null;
    return { Windows: "windows", Linux: "linux", macOS: "macos" }[userAgentData.platform] ?? null;
  }
  if (/Android|iPhone|iPad|iPod|Mobile|CrOS/.test(userAgent)) return null;
  if (/Windows NT/.test(userAgent)) return "windows";
  // An iPad says it is a Mac; no Mac has a touch screen.
  if (/Macintosh/.test(userAgent)) return maxTouchPoints > 1 ? null : "macos";
  return /Linux/.test(userAgent) ? "linux" : null;
}
