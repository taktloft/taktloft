// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What stretches, shortens or repeats time in the edit panel: the pickup bar (#399),
// fermatas (#175), simile signs (#179) and tuplets of any ratio (#181). Needs `tools/devserver --demo`.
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
const titled = (text) => poll(async () => (await page.locator(".edit-crumbs").innerText()).endsWith(text));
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
check("and as wide as before", await poll(async () => Math.abs((await widthOf(0)) - wide) < 0.5), [wide, await widthOf(0)]);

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
/** The ▾ of the marks, and one of them by its name. */
const mark = async (name) => {
  await page.locator('.palette-group[data-group="marks"] .palette-button[aria-haspopup]').click();
  await page.locator(".edit-popover").getByRole("button", { name, exact: true }).click();
};
await mark("Long fermata");
check("another length takes its place", (await fermata()) === "long");
check("and is longer", (await seconds()) > held);
check("the Note tab follows", await poll(async () => (await page.locator('.palette-group[data-group="marks"] .palette-button[data-hint]').count()) === 1));
await shot("fermata");
await mark("Long fermata");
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

// ---- Tuplets of any ratio (#181) --------------------------------------------------------------------
await goTo(1);
await page.locator("#score").focus();
await tab("note");
const tuplets = async () => {
  await settled();
  const { duration } = (await page.evaluate(async () => (await window.taktloft.editorApi.inspect(true)).beats)) ?? {};
  return [duration.tuplet, duration.outerTuplet].map((t) => t?.join(":") ?? "-").join(" in ");
};
const other = tile(/^Any tuplet/);
check("a beat starts without a tuplet", (await tuplets()) === "- in -", await tuplets());
await other.click();
const form = page.locator(".edit-tuplet");
const inside = form.getByLabel("Inside the tuplet around it");
const ratio = async (actual, normal) => {
  await form.getByLabel("Notes in the tuplet").fill(String(actual));
  await form.getByLabel("In the time of").fill(String(normal));
};
check("the tile opens its box", (await form.isVisible()) && (await other.getAttribute("aria-expanded")) === "true");
check("there is nothing to be inside of", await inside.isDisabled());
check("the first number has the focus", await form.getByLabel("Notes in the tuplet").evaluate((e) => e === document.activeElement));
await ratio(1, 4);
await form.getByRole("button", { name: "Set" }).click();
check("one note is no tuplet", (await tuplets()) === "- in -", await tuplets());
await ratio(7, 5);
await page.keyboard.press("Enter");
check("Enter closes the box", await poll(async () => (await form.count()) === 0));
check("Enter sets any ratio", (await tuplets()) === "7:5 in -", await tuplets());
check("its tile is pressed", await pressed(/^Any tuplet/));
await tile(/^Quintuplet/).click();
check("the tiles still do", (await tuplets()) === "5:4 in -");
check("and are pressed instead", (await pressed(/^Quintuplet/)) && (await other.getAttribute("aria-pressed")) === "false");
await other.click();
await poll(() => inside.isEnabled());
await inside.check();
await ratio(3, 2);
await form.getByRole("button", { name: "Set" }).click();
check("one goes inside another", (await tuplets()) === "3:2 in 5:4", await tuplets());
await other.click();
check("the box and its tile show it", (await pressed(/^Any tuplet/)) && (await poll(() => inside.isChecked())));
check("the status bar too", await poll(async () => (await page.locator("body").innerText()).includes("3:2 in 5:4")));
await shot("tuplet");
await form.getByRole("button", { name: "No tuplet" }).click();
check("No tuplet takes both away", (await tuplets()) === "- in -");
await page.keyboard.press("Control+z");
check("and undo gives them back", (await tuplets()) === "3:2 in 5:4");

await browser.close();
const failed = results.filter((ok) => !ok).length;
console.log(`${results.length - failed} of ${results.length} checks passed`);
process.exit(failed ? 1 : 0);
