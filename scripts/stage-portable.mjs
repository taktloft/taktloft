// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Puts the desktop app and everything it needs into one folder that runs without an
// installer: the program, and the SoundFont, the drum kit and the licences where the app looks
// for them (`sounds/` next to the program, apps/desktop/README.md). CI uploads the folder of a
// pull request as the artifact `taktloft-windows-exe` (#584).
//
// The files are the installers' resources: the list comes from apps/desktop/tauri.bundle.json,
// so the two can't drift apart. Run it after `./build.sh desktop` (`.\build.ps1 desktop`),
// which builds the program and downloads the sounds.
//
//   node scripts/stage-portable.mjs BUILD_DIR DEST [--commit SHA]
//
// BUILD_DIR is where the program was built (target/release), DEST the folder to create.

import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const desktop = join(root, "apps", "desktop");

const args = process.argv.slice(2);
const commitAt = args.indexOf("--commit");
const commit = commitAt >= 0 ? args.splice(commitAt, 2)[1] : "";
const [buildDir, dest] = args;
if (!buildDir || !dest) {
    console.error("usage: node scripts/stage-portable.mjs BUILD_DIR DEST [--commit SHA]");
    process.exit(2);
}

const windows = process.platform === "win32";
const program = windows ? "taktloft-desktop.exe" : "taktloft-desktop";
const programPath = join(resolve(buildDir), program);
if (!existsSync(programPath)) {
    console.error(`${programPath} not found: build the desktop app first`);
    process.exit(1);
}

rmSync(dest, { recursive: true, force: true });
mkdirSync(dest, { recursive: true });
copyFileSync(programPath, join(dest, program));

const bundle = JSON.parse(readFileSync(join(desktop, "tauri.bundle.json"), "utf8"));
for (const [from, to] of Object.entries(bundle.bundle.resources)) {
    const source = resolve(desktop, from);
    if (!existsSync(source)) {
        console.error(`${source} not found (listed in tauri.bundle.json): run the sounds step`);
        process.exit(1);
    }
    const target = join(dest, to);
    mkdirSync(dirname(target), { recursive: true });
    copyFileSync(source, target);
}

const start = windows
    ? `Unpack the whole folder, then start ${program}. Windows may say "Windows protected your
PC" because the program isn't signed yet: click "More info", then "Run anyway". The
program needs the WebView2 runtime, which comes with Windows 10 and 11.`
    : `Start ${program} from this folder.`;
writeFileSync(
    join(dest, "README.txt"),
    `Taktloft: a test build of a pull request, not an installer.${commit ? `\nBuilt from commit ${commit}.` : ""}

${start}

Keep the "sounds" folder next to the program: the app looks for the SoundFont and the drum
kit there. The licences of the sounds and fonts are in "sounds" and "licenses".
`,
);
console.log(`Staged ${program} and ${Object.keys(bundle.bundle.resources).length} resources in ${dest}`);
