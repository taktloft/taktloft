// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Files of other programs (#154, #155, #158, #163, #165, #757): Open… and dropping take them, each in a tab of its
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
/** Waits until `name` is in front with these tracks (the tab comes before the score). */
async function opened(name, tracks) {
  const inFront = ([n, t]) =>
    document.querySelector('#song-tabs [role=tab][aria-selected="true"]')?.textContent.includes(n) &&
    window.taktloft.view.system?.tracks.map((track) => track.name).join() === t;
  const found = await page.waitForFunction(inFront, [name, tracks], { timeout: 10000 }).catch(() => null);
  await page.evaluate(() => window.taktloft.view.settled());
  return found !== null;
}
async function open(name, tracks) {
  const chooser = choosers.next();
  await page.keyboard.press("Control+o");
  await (await chooser).setFiles(join(files, name));
  return opened(name, tracks);
}

// Everything came over: no message.
check("a Guitar Pro 6 file with drums opens", await open("import-guitar-pro-6-drums.gpx", "Drums,Congas"));
await page.waitForTimeout(300);
check("nothing was left out, so nothing is said", !(await says(LEFT_OUT)));
const groove = () => window.taktloft.view.columns.get(0)?.beats.filter((b) => b.noteCount > 0).length === 8;
const played = await page.waitForFunction(groove, null, { timeout: 10000 }).catch(() => null);
check("the groove's eight beats have notes", played !== null);

const band = "Guitar,Bass,Drums";
check("a Guitar Pro 3 file opens", await open("import-guitar-pro-3.gp3", band));
const said = page.waitForFunction((t) => document.body.innerText.includes(t), `${LEFT_OUT} vibrato of whole beats.`, { timeout: 5000 });
check("the message names what is missing", (await said.catch(() => null)) !== null);
for (const name of ["import-guitar-pro-4.gp4", "import-tuxguitar.tg", "import-tuxguitar-1.2.tg"]) {
  check(`${name} opens`, await open(name, band));
}
check("a TuxGuitar file with reverb opens", await open("import-tuxguitar-reverb.tg", band));
const effects = page.getByText("chorus, reverb, phaser and tremolo of tracks").first();
check("the message names the effects", (await effects.waitFor({ timeout: 5000 }).catch(() => null)) !== null);
const muted = await page.evaluate(async () => (await (await fetch("api/mixer")).json()).tracks.map((t) => t.mute).join());
check("and the bass is muted", muted === "false,true,false", muted);
check("a MIDI file opens", await open("import-midi.mid", band));
check("a MusicXML file from MuseScore opens", await open("import-musicxml.mxl", "Voice,Piano"));
check("a MuseScore file opens", await open("import-musescore-3.mscz", "Guitar,Drums"));
const tabs = await page.evaluate(() => document.querySelectorAll("#song-tabs [role=tab]").length);
check("each file has a tab of its own", tabs >= 8, tabs);

// Dropping a file on the window is the same.
const bytes = [...readFileSync(join(files, "import-tuxguitar.tg"))];
await page.evaluate((b) => {
  const data = new DataTransfer();
  data.items.add(new File([new Uint8Array(b)], "dropped.tg"));
  for (const type of ["dragenter", "dragover", "drop"]) {
    document.body.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: data }));
  }
}, bytes);
check("a dropped TuxGuitar file opens", await opened("dropped.tg", band));

const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} of ${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);
