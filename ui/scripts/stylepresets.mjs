// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The presets of Page and style (#787) in a real browser, against `tools/devserver --demo`:
// saved under a name, replaced only after a question, chosen in one undo step, deleted and
// brought back, named on the button, by mouse and by keyboard, and still there after a reload.
//
//   node scripts/stylepresets.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8328/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));

let failed = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
}
const until = async (test, ms = 6000) => {
  const end = Date.now() + ms;
  for (;;) {
    const got = await test();
    if (got || Date.now() > end) return got;
    await page.waitForTimeout(40);
  }
};

const withDemo = new URL(url);
withDemo.searchParams.set("demo", "");
const open = async (address) => {
  await page.goto(address);
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await page.evaluate(() => {
    window.taktloft.editorApi.goTo(0, 0);
    window.taktloft.dock.show("pagestyle", true);
  });
  await page.locator(".page-style .style-row").first().waitFor({ timeout: 10000 });
};
await open(withDemo.href);

const panel = page.locator(".page-style");
const button = panel.locator("#style-default");
const menu = page.locator("#style-default-menu");
const item = (id) => menu.locator(`[data-item="${id}"]`);
const style = () => page.evaluate(() => window.taktloft.editorApi.inspect().then((d) => d.stylesheet));
const set = (stylesheet) => page.evaluate((s) => window.taktloft.editorApi.set({ stylesheet: s }), stylesheet);
const paperIs = (paper) => until(async () => (await style()).paper === paper);
const title = (want) => until(async () => (await button.innerText()).trim() === want);
const shown = async () => (await button.innerText()).trim();
const list = async () => {
  await button.click();
  const names = await menu.locator(".menu-row .menu-label").allInnerTexts();
  await page.keyboard.press("Escape");
  return names;
};
const choose = async (id) => {
  await button.click();
  await item(id).click();
};
const paper = (value) => panel.locator('[data-setting="paper"] select').selectOption(value);
const nameField = panel.locator("#style-preset-name");

// ---- The button's name --------------------------------------------------------------------------

check("a new installation has Taktloft's defaults in use", await title("Taktloft's defaults"), await shown());
await paper("letter");
check("a change shows on the button", await title("Taktloft's defaults (changed)"), await shown());

// ---- Saving -------------------------------------------------------------------------------------

await choose("save-preset");
check("Save preset asks for a name, with the focus in it", await until(() => nameField.evaluate((e) => e === document.activeElement)));
check("without a name it can't be saved", await panel.locator("#style-preset-save").isDisabled());
await page.keyboard.type("Letter copy");
await page.keyboard.press("Enter");
check("the button names the new preset", await title("Letter copy"), await shown());
check("the row is gone and the focus is back on the button", (await nameField.count()) === 0 && (await button.evaluate((e) => e === document.activeElement)));

await paper("a5");
check("changed since", await title("Letter copy (changed)"), await shown());
await choose("save-preset");
check("the name of the preset in use is suggested", (await nameField.inputValue()) === "Letter copy", await nameField.inputValue());
await nameField.fill("Handout");
await panel.locator("#style-preset-save").click();
await title("Handout");
check("both are listed by name", (await list()).join() === "Handout,Letter copy", await list());

// ---- Choosing -----------------------------------------------------------------------------------

await set({ staffSize: 5, landscape: true });
await until(async () => (await style()).landscape);
await choose("preset:Letter copy");
check("a preset sets everything back to what it was saved with", (await paperIs("letter")) && (await style()).staffSize === 7 && !(await style()).landscape, await style());
check("and is named on the button", await title("Letter copy"), await shown());
await button.click();
check("the menu marks it", (await item("preset:Letter copy").getAttribute("aria-checked")) === "true" && (await menu.locator('[aria-checked="true"]').count()) === 1);
await page.keyboard.press("Escape");
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Control+z");
check("one undo takes it back", (await paperIs("a5")) && (await style()).staffSize === 5 && (await style()).landscape, await style());

// What the song has can change while the menu is open: its entries are drawn again, and the keys
// still work.
await button.click();
await item("save-preset").focus();
await set({ marginTop: 33 });
await until(async () => (await shown()).includes("changed"));
check("the focus stays on the entry when the menu is drawn again", await until(() => item("save-preset").evaluate((e) => e === document.activeElement)));
await page.keyboard.press("Escape");
check("and Esc closes the menu", await until(async () => (await menu.count()) === 0));
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Control+z");
await until(async () => (await style()).marginTop === 15);

// ---- Replacing ----------------------------------------------------------------------------------

await choose("save-preset");
await nameField.fill("  HANDOUT ");
await page.keyboard.press("Enter");
const stored = () => page.evaluate(() => JSON.parse(localStorage.getItem("stylesheetPresets")));
check("a name that exists is asked about", (await panel.locator(".style-name [role=status]").innerText()).includes("exists") && (await stored()).find((p) => p.name === "Handout")?.style.landscape === false, await stored());
await page.keyboard.press("Escape");
check("Esc leaves it as it was", (await nameField.count()) === 0 && (await stored()).length === 2);
await choose("save-preset");
await nameField.fill("Handout");
await page.keyboard.press("Enter");
await panel.locator("#style-preset-save").click();
await title("Handout");
check("Replace saves over it", (await stored()).length === 2 && (await stored()).find((p) => p.name === "Handout").style.landscape === true, await stored());

// ---- Deleting -----------------------------------------------------------------------------------

await button.click();
await menu.locator(".menu-row", { hasText: "Handout" }).locator(".menu-remove").click();
check("✕ deletes a preset; the song stays as it is", (await list()).join() === "Letter copy" && (await style()).paper === "a5" && (await title("Own style")), [await list(), await shown()]);
await page.getByRole("button", { name: "Undo", exact: true }).last().click();
check("Undo in the message brings it back", (await until(async () => (await stored()).length === 2)) && (await title("Handout")), [await stored(), await shown()]);

await button.click();
await page.keyboard.press("Home");
await page.keyboard.press("ArrowDown");
await page.keyboard.press("ArrowRight");
check("the right arrow goes to the ✕", await menu.locator(".menu-row", { hasText: "Letter copy" }).locator(".menu-remove").evaluate((e) => e === document.activeElement));
await page.keyboard.press("ArrowUp");
check("up and down stay with the names", await item("preset:Handout").evaluate((e) => e === document.activeElement));
await page.keyboard.press("ArrowDown");
await page.keyboard.press("Delete");
check("Delete deletes the preset with the focus", (await list()).join() === "Handout", await list());

// ---- The default, and what stays ------------------------------------------------------------------

await choose("save-default");
await choose("factory");
check("Taktloft's defaults are named", await title("Taktloft's defaults"), await shown());
await choose("use-default");
check("the same settings under two names: the one that was chosen", await title("My default"), await shown());
await choose("preset:Handout");
check("and the other one", await title("Handout"), await shown());

await page.evaluate(() => localStorage.setItem("keep", "1"));
await open(withDemo.href);
check("the presets are still there after a reload", (await list()).join() === "Handout", await list());

// Another song has its own: the button follows the song in front.
await page.evaluate(() => localStorage.removeItem("stylesheetDefault"));
await choose("preset:Handout");
await title("Handout");
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Control+n");
await page.waitForFunction(() => window.taktloft.app.state.song.tracks.length === 1, null, { timeout: 10000 });
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
check("a new song has its own page and style", await until(async () => !(await shown()).includes("Handout")), await shown());

check("no errors on the page", errors.length === 0, errors);
await browser.close();
process.exit(failed ? 1 : 0);
