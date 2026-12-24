// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What stretches, shortens or repeats time in the edit panel: the pickup bar (#399),
// fermatas (#175) and simile signs (#179). Needs `tools/devserver --demo`.
//
//   node scripts/time.mjs [URL] [--shots DIR]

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
const bar = async () => {
  await settled();
  return page.evaluate(async () => (await window.taktloft.editorApi.inspect(true)).bar);
};
/** Whether the Bar tab gets this title. */
const titled = (text) => poll(async () => (await page.locator(".edit-bar-title").first().innerText()) === text);
const tab = (name) => page.click(`.edit-tabs [data-tab="${name}"]`);

// ---- The pickup bar ------------------------------------------------------------------------------
await goTo(0);
await page.locator("#score").focus();
await tab("bar");
const pickup = page.getByLabel("Pickup bar");
await pickup.waitFor();
check("bar 1 can be a pickup bar", !(await pickup.isChecked()));
const widthOf = (column) => page.evaluate((c) => window.taktloft.view.offsets[c + 1] - window.taktloft.view.offsets[c], column);
const wide = await widthOf(0);
await pickup.check();
check("the tick is kept", (await bar()).pickup === true);
check("the pickup bar is number 0", await titled("Bar 0"));
await shot("pickup");
await goTo(1);
check("the bar after it is bar 1", await titled("Bar 1"));
check("only the first bar has the tick", (await pickup.count()) === 0);
await goTo(0);
await pickup.uncheck();
check("unticking makes it a bar like the others", (await bar()).pickup === false);
check("and bar 1 again", await titled("Bar 1"));
check("and as wide as before", Math.abs((await widthOf(0)) - wide) < 0.5, [wide, await widthOf(0)]);

// ---- Fermatas ------------------------------------------------------------------------------------
await goTo(1);
await page.locator("#score").focus();
const fermata = async () => {
  await settled();
  return page.evaluate(async () => (await window.taktloft.editorApi.inspect(true)).beats.fermata);
};
const seconds = () => page.evaluate(async () => (await window.taktloft.editorApi.inspect(true)).timing.songSeconds);
check("a beat starts without a fermata", (await fermata()) === null);
const before = await seconds();
await page.keyboard.press("Shift+H");
check("Shift+H sets one", (await fermata()) === "medium");
const held = await seconds();
check("the song takes longer", held > before, [before, held]);
await tab("note");
const tile = (name) => page.getByRole("button", { name });
const pressed = (name) => poll(async () => (await tile(name).getAttribute("aria-pressed")) === "true");
check("the Note tab shows it", await pressed(/^Fermata/));
await tile(/^Long fermata/).click();
check("another length takes its place", (await fermata()) === "long");
check("and is longer", (await seconds()) > held);
check("the Note tab follows", (await pressed(/^Long fermata/)) && !(await pressed(/^Fermata/)));
await shot("fermata");
await tile(/^Long fermata/).click();
check("a second click takes it away", (await fermata()) === null);
check("and the song is as long as before", (await seconds()) === before);

// ---- Simile signs --------------------------------------------------------------------------------
await goTo(2);
await page.locator("#score").focus();
await tab("bar");
const sign = (name) => page.getByRole("button", { name });
const single = sign(/^Simile sign/);
const double = sign(/^Double simile sign/);
const isPressed = (button) => poll(async () => (await button.getAttribute("aria-pressed")) === "true");
check("a bar starts without a sign", (await bar()).simile === null);
await single.click();
check("the single sign is set", (await bar()).simile === "single");
check("its button is pressed", await isPressed(single));
check("the song is as long as before", (await seconds()) === before);
await shot("simile");
await double.click();
check("the double sign takes its place", (await bar()).simile === "double");
check("and only its button is pressed", (await isPressed(double)) && (await single.getAttribute("aria-pressed")) === "false");
await shot("simile-double");
await goTo(3);
check("the next bar is its other half", (await bar()).simile === "double");
await double.click();
check("a second click takes it away", (await bar()).simile === null);
await goTo(2);
check("with its other half", (await bar()).simile === null);
await single.click();
await page.locator("#score").focus();
await page.keyboard.press("5");
check("a note typed into the bar ends the sign", (await bar()).simile === null);
await goTo(0);
await tab("bar");
await single.click();
check("the first bar can't have one", (await bar()).simile === null);
check("and says why", await poll(async () => (await page.locator("body").innerText()).includes("There are no bars before this one to repeat.")));

await browser.close();
const failed = results.filter((ok) => !ok).length;
console.log(`${results.length - failed} of ${results.length} checks passed`);
process.exit(failed ? 1 : 0);
