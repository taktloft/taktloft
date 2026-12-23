// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Files of other programs (#158, #163, #165): Open… and dropping take them, each in a tab of its
// own, and a message says what the import left out, only when there is something. Needs
// `tools/devserver` with the demo song.
//
//   node scripts/imports.mjs [URL]

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileChoosers, launchBrowser } from "./browser.mjs";

const files = join(resolve(import.meta.dirname, "../.."), "docs/testing/m05/files");
const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 950 } });
page.on("pageerror", (e) => console.log("page error:", e.message));
const choosers = fileChoosers(page);
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

const LEFT_OUT = "Not in the song, because Taktloft can't take it over:";
const says = (text) => page.evaluate((t) => document.body.innerText.includes(t), text);
/** Waits until `name` is open in front; its track names. */
async function opened(name) {
  await page.waitForFunction((n) => document.querySelector('#song-tabs [role=tab][aria-selected="true"]')?.textContent.includes(n), name, { timeout: 10000 });
  await page.evaluate(() => window.taktloft.view.settled());
  return page.evaluate(() => window.taktloft.view.system.tracks.map((t) => t.name));
}
async function open(name) {
  const chooser = choosers.next();
  await page.keyboard.press("Control+o");
  await (await chooser).setFiles(join(files, name));
  return opened(name);
}

// Everything came over: no message.
const drums = await open("import-guitar-pro-6-drums.gpx");
check("a Guitar Pro 6 file with drums opens", drums.join() === "Drums,Congas", drums);
await page.waitForTimeout(300);
check("nothing was left out, so nothing is said", !(await says(LEFT_OUT)));
const played = await page.evaluate(() => window.taktloft.view.columns.get(0)?.beats.filter((b) => b.noteCount > 0).length ?? 0);
check("the groove's eight beats have notes", played === 8, played);

const band = "Guitar,Bass,Drums";
for (const name of ["import-guitar-pro-3.gp3", "import-guitar-pro-4.gp4", "import-tuxguitar.tg", "import-tuxguitar-1.2.tg"]) {
  const tracks = await open(name);
  check(`${name} opens`, tracks.join() === band, tracks);
}
check("the message names what is missing", await says(`${LEFT_OUT} texts above the bars.`));
const tabs = await page.evaluate(() => document.querySelectorAll("#song-tabs [role=tab]").length);
check("each file has a tab of its own", tabs >= 5, tabs);

// Dropping a file on the window is the same.
const bytes = [...readFileSync(join(files, "import-tuxguitar.tg"))];
await page.evaluate((b) => {
  const data = new DataTransfer();
  data.items.add(new File([new Uint8Array(b)], "dropped.tg"));
  for (const type of ["dragenter", "dragover", "drop"]) {
    document.body.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: data }));
  }
}, bytes);
const dropped = await opened("dropped.tg");
check("a dropped TuxGuitar file opens", dropped.join() === band, dropped);

const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} of ${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);
