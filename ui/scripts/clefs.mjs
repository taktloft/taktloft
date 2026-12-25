// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Clefs (#177) in the edit panel's Bar tab and octave signs (#178) in its Note tab. Needs
// `tools/devserver --demo`.
//
//   node scripts/clefs.mjs [URL] [--shots DIR]

import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shots = process.argv.includes("--shots") ? process.argv[process.argv.indexOf("--shots") + 1] : null;
if (shots) mkdirSync(shots, { recursive: true });
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const results = [];
function check(name, ok, detail) {
  results.push(ok);
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
page.on("pageerror", (e) => check(`page error: ${e.message}`, false));
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
const shot = async (name) => shots && (await page.waitForTimeout(250), await page.screenshot({ path: join(shots, `${name}.png`) }));

const settled = () => page.evaluate(() => window.taktloft.view.settled());
const goTo = async (bar) => {
  await page.evaluate((b) => window.taktloft.editorApi.goTo(0, b), bar);
  await settled();
};
const inspect = async () => {
  await settled();
  return page.evaluate(() => window.taktloft.editorApi.inspect(true));
};
/** The clef of a bar of the first track, as "name octaves". */
const clefOf = async (bar) => {
  await goTo(bar);
  const { clef } = (await inspect()).bar;
  return clef && `${clef.name} ${clef.octaves}`;
};
const tab = (name) => page.click(`.edit-tabs [data-tab="${name}"]`);

// ---- Clefs -----------------------------------------------------------------------------------
await goTo(1);
await page.locator("#score").focus();
await tab("bar");
const clef = page.locator('.staff-tile[data-field="clef"]');
const clefIs = (name) => poll(async () => (await clef.getAttribute("aria-label")) === `Clef: ${name}`);
await clef.waitFor();
check("a guitar's clef has an 8 below", await clefIs("Treble, 8 below"), await clef.getAttribute("aria-label"));
const box = page.locator(".edit-popover");
const until = box.getByLabel("A change reaches");
const choose = (name) => box.getByRole("button", { name, exact: true }).click();
await clef.click();
await until.selectOption("bar");
await shot("clefs");
await choose("Bass, 8 below");
check("a click on a clef closes the box", await poll(async () => (await box.count()) === 0));
check("one bar gets the clef", (await clefOf(1)) === "bass -1", await clefOf(1));
check("the next one keeps its own", (await clefOf(2)) === "treble -1", await clefOf(2));
await shot("clef");
await goTo(2);
check("the tile follows the cursor", await clefIs("Treble, 8 below"));
await clef.click();
await until.selectOption("untilNextChange");
await choose("Treble");
check("up to the next change", (await clefOf(5)) === "treble 0", await clefOf(5));
check("and not the bars before", (await clefOf(1)) === "bass -1");
await page.locator("#score").focus();
await page.keyboard.press("Control+z");
await page.keyboard.press("Control+z");
check("undo takes both back", (await clefOf(1)) === "treble -1" && (await clefOf(5)) === "treble -1");

// ---- Octave signs ----------------------------------------------------------------------------
await goTo(1);
await tab("note");
const tile = (name) => page.getByRole("button", { name: `${name} (written`, exact: false });
const pressed = (name) => poll(async () => (await tile(name).getAttribute("aria-pressed")) === "true");
const octave = async () => (await inspect()).beats.octave;
const pitches = async () => JSON.stringify((await inspect()).notes);
const before = await pitches();
const all = page.locator('.palette-group[data-group="marks"] .palette-button[aria-haspopup]');
for (const name of ["8va", "8vb", "15ma", "15mb"]) {
  await all.click();
  await choose(name);
  check(`${name} is set`, (await octave()) === name, await octave());
}
check("the note is the same", (await pitches()) === before);
await tile("8va").click();
// The second click goes by what the tile shows.
await pressed("8va");
await shot("octave");
await tile("8va").click();
check("a second click takes it away", (await octave()) === null, await octave());

await browser.close();
const failed = results.filter((ok) => !ok).length;
console.log(`${results.length - failed} of ${results.length} checks passed`);
process.exit(failed ? 1 : 0);
