// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Slash notation (#176) and the guitar techniques of #185 in the edit panel's Note and Track tabs.
// Needs `tools/devserver --demo`.
//
//   node scripts/guitarmarks.mjs [URL] [--shots DIR]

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
const tab = (name) => page.click(`.edit-tabs [data-tab="${name}"]`);
const undo = async (times = 1) => {
  await page.locator("#score").focus();
  for (let k = 0; k < times; k++) await page.keyboard.press("Control+z");
  await settled();
};

// ---- The Note tab's tiles --------------------------------------------------------------------
await goTo(1);
await page.locator("#score").focus();
await tab("note");
const tile = (name) => page.getByRole("button", { name, exact: true });
const pressed = (name, on = true) => poll(async () => (await tile(name).getAttribute("aria-pressed")) === String(on));
const box = page.locator(".edit-popover");
/** The ▾ of a group, and a sign in its box by its name. */
const openAll = (group) => page.locator(`.palette-group[data-group="${group}"] .palette-button[aria-haspopup]`).last().click();
const named = (name) => box.getByRole("button", { name, exact: true });
for (const [name, tiles, group, key, value, none] of [
  ["Wide vibrato", "effects", "notes", "vibrato", "wide", null],
  ["Whammy vibrato", "effects", "beats", "barVibrato", "slight", null],
  ["Wide whammy vibrato", "effects", "beats", "barVibrato", "wide", null],
  ["Legato slur", "effects", "beats", "legato", true, false],
  ["Rasgueado", "strum", "beats", "rasgueado", "ami_1", null],
  ["Golpe, finger", "effects", "beats", "golpe", "finger", null],
  ["Golpe, thumb", "effects", "beats", "golpe", "thumb", null],
  ["Pick scrape down", "effects", "notes", "pickScrape", "down", null],
  ["Pick scrape up", "effects", "notes", "pickScrape", "up", null],
]) {
  const read = async () => (await inspect())[group][key];
  await openAll(tiles);
  await named(name).click();
  check(`${name}: set`, (await read()) === value, await read());
  await openAll(tiles);
  check(`${name}: pressed`, await poll(async () => (await named(name).getAttribute("aria-pressed")) === "true"));
  await named(name).click();
  check(`${name}: a second click takes it away`, (await read()) === none, await read());
}
// Up and down are the pitch's (#841).
await openAll("effects");
for (const [name, says] of [["Pick scrape down", "down, towards the neck"], ["Pick scrape up", "up, towards the bridge"]]) {
  const title = await named(name).getAttribute("title");
  check(`${name}: its tip says where it goes`, title?.includes(says), title);
}
await shot("scrapes");
await page.keyboard.press("Escape");
const slash = "Slash: show the rhythm without the notes";
await tile(slash).click();
check("the slash has a tile", (await inspect()).beats.slashed === true && (await pressed(slash)));
await tile(slash).click();
await pressed(slash, false);
await openAll("effects");
await named("Whammy, quarter tone").click();
const whammy = (await inspect()).beats.whammy;
check("a dip of a quarter tone", whammy?.kind === "dip" && whammy.amount === 25, whammy);

await openAll("strum");
await named("Rasgueado").click();
const fingers = page.getByLabel(/^Rasgueado fingers/);
await page.locator('[data-section="note.strum"] > summary').click();
await fingers.waitFor();
await fingers.selectOption({ label: "mii, short short long" });
check("the fingers are chosen in the Strum group", (await inspect()).beats.rasgueado === "mii_2", (await inspect()).beats.rasgueado);
await shot("tiles");
await undo(3);

// ---- A staff of slashes ----------------------------------------------------------------------
await tab("track");
const check1 = (name) => page.getByLabel(name, { exact: true });
const kinds = () => page.evaluate(() => window.taktloft.view.system.staves.filter((s) => s.model === 0).map((s) => s.kind).join());
check("the guitar has notes and tab", (await kinds()) === "0,1", await kinds());
await check1("Slashes (the rhythm)").click();
check("slashes stand above them", await poll(async () => (await kinds()) === "3,0,1"), await kinds());
await settled();
await shot("staff");
await check1("Standard notation").click();
await poll(async () => (await kinds()) === "3,1");
await check1("Tab").click();
check("or alone", await poll(async () => (await kinds()) === "3"), await kinds());
check("the last one can't be cleared", await poll(async () => check1("Slashes (the rhythm)").isDisabled()));
await settled();
await shot("alone");

// A click finds the beat, a double-click in an empty bar adds no note nobody chose.
const place = (bar, beat) =>
  page.evaluate(
    async ([bar, beat]) => {
      const { view } = window.taktloft;
      await view.ensureColumn(bar);
      const column = view.columns.get(bar);
      const at = column.beats.filter((b) => b.staff === 0)[beat];
      const box = document.querySelector("#score").getBoundingClientRect();
      const staff = view.system.staves[0];
      const x = view.offsets[bar] + (at ? at.x : 4);
      return [box.left + (x - view.x) * view.scale, box.top + (staff.top + 2 - view.y) * view.scale];
    },
    [bar, beat],
  );
await goTo(0);
await page.mouse.click(...(await place(0, 1)));
const beat = await page.evaluate(() => window.taktloft.view.columns.get(0).beats.filter((b) => b.staff === 0)[1].id.join());
const at = () => page.evaluate(() => window.taktloft.view.cursor.beat?.join());
check("a click on a slash puts the cursor on its beat", await poll(async () => (await at()) === beat), await at());
const count = async () => (await inspect()).notes?.count ?? 0;
const before = await count();
await page.mouse.move(...(await place(0, 1)));
await page.mouse.down();
const [x, y] = await place(0, 1);
await page.mouse.move(x, y + 40, { steps: 5 });
await page.mouse.up();
await goTo(0);
check("a slash can't be dragged to other notes", (await count()) === before, await count());
// Drums can show slashes too.
await page.evaluate(() => window.taktloft.editorApi.goTo(3, 0));
await settled();
await tab("track");
check("drums have slashes but no tab to choose", await poll(async () => (await check1("Tab").count()) === 0 && (await check1("Slashes (the rhythm)").count()) === 1));
await check1("Slashes (the rhythm)").click();
const drums = () => page.evaluate(() => window.taktloft.view.system.staves.filter((s) => s.model === 3).map((s) => s.kind).join());
check("the drums show them above their notes", await poll(async () => (await drums()) === "3,2"), await drums());
await shot("drums");
await undo(4);
check("undo brings the notes back", (await kinds()) === "0,1", await kinds());

await browser.close();
const failed = results.filter((ok) => !ok).length;
console.log(`${results.length - failed} of ${results.length} checks passed`);
process.exit(failed ? 1 : 0);
