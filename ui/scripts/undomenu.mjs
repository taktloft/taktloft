// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The menus of the undo and redo buttons (#865): holding a button, a right-click or the down
// arrow lists the last changes; any one can be taken back and made again, with those that build
// on it, which the menu says before. Needs `tools/devserver` with the demo song.
//
//   node scripts/undomenu.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = new URL(process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/");
url.searchParams.set("demo", "");
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1500, height: 950 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(url.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.evaluate(() => window.taktloft.settings.setSetting("undoMessage", true));

let failed = 0;
function check(name, ok, detail) {
  if (!ok) failed++;
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const press = async (key) => {
  await page.keyboard.press(key);
  await settle();
};
/** The first note of a bar of the first track: the cursor goes there. */
const toNote = (bar) =>
  page.evaluate((b) => {
    const { view } = window.taktloft;
    const column = view.columns.get(b);
    const beat = column.beats.find((x) => x.staff === 0 && x.noteCount > 0);
    view.setCursor(view.cursorOn(column, beat, column.notes[beat.firstNote].string));
    view.canvas.focus();
  }, bar);
const fret = (bar) =>
  page.evaluate((b) => {
    const column = window.taktloft.view.columns.get(b);
    const beat = column.beats.find((x) => x.staff === 0 && x.noteCount > 0);
    return column.notes[beat.firstNote].fret;
  }, bar);
const frets = async () => [await fret(1), await fret(2)];
const menu = (id) => page.locator(`#${id}-menu`);
const rows = (id) => menu(id).locator('[role="menuitem"]').allInnerTexts();
/** Holds a button until its menu is there. */
async function hold(id) {
  const box = await page.locator(`#${id}`).boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await menu(id).waitFor({ timeout: 5000 });
  await page.mouse.up();
}
async function choose(id, row) {
  await menu(id).locator('[role="menuitem"]').nth(row).click();
  await settle();
}

// ---- Three changes: bar 2, bar 3, and the first one's note again ------------------------------
const before = await frets();
const typed = before.map((f) => (f === 7 ? 8 : 7));
await toNote(1);
await press(String(typed[0]));
await toNote(2);
await press(String(typed[1]));
await toNote(1);
await press("Shift+ArrowUp");
await toNote(1);
await press(before[0] === 5 ? "4" : "5");
const last = await frets();
check("the frets are typed", last[1] === typed[1] && last[0] !== typed[0], [before, typed, last]);

await hold("undo");
let list = await rows("undo");
check("holding the undo button lists the changes, the last first", list.length >= 3 && /bar 2/.test(list[0]) && list.some((t) => /bar 3/.test(t)), list);
check("letting go undoes nothing", JSON.stringify(await frets()) === JSON.stringify(last));
const oldest = list.length - 1;
check("a change that later ones build on says so", /Also undoes \d+ later change/.test(list[oldest]), list);
const middle = list.findIndex((t) => /bar 3/.test(t));
check("... one that stands alone doesn't", !/Also/.test(list[middle]), list);
await page.keyboard.press("Escape");
check("Esc closes the menu and gives the focus back", (await menu("undo").count()) === 0 && (await page.evaluate(() => document.activeElement?.id)) === "undo");

// ---- An older one alone -----------------------------------------------------------------------
await page.locator("#undo").click({ button: "right" });
await menu("undo").waitFor();
await choose("undo", middle);
check("a right-click opens it too; the older change goes, the later ones stay", JSON.stringify(await frets()) === JSON.stringify([last[0], before[1]]), await frets());
await page.waitForFunction(() => document.querySelector(".replay-tag") !== null, null, { timeout: 5000 });
const at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("... and the score goes there", at?.bar === 2 && at.track === 0, at);

// ---- With what builds on it --------------------------------------------------------------------
await page.locator("#undo").focus();
await page.keyboard.press("ArrowDown");
await menu("undo").waitFor();
await page.keyboard.press("End");
await page.keyboard.press("Enter");
await settle();
check("the down arrow opens it; the oldest takes those along that build on it", JSON.stringify(await frets()) === JSON.stringify(before), await frets());
const tag = await page.waitForFunction(() => /and \d+ more change/.test(document.querySelector(".replay-tag")?.textContent ?? "") && document.querySelector(".replay-tag").textContent, null, { timeout: 5000 }).then((t) => t.jsonValue(), () => null);
check("... and the message says how many", tag !== null, tag);
await press("Control+y");
check("one Ctrl+Y makes them all again", JSON.stringify(await frets()) === JSON.stringify([last[0], before[1]]), await frets());

await hold("redo");
list = await rows("redo");
check("the redo button lists what was undone", list.length === 1 && /bar 3/.test(list[0]), list);
await choose("redo", 0);
check("... and makes it again", JSON.stringify(await frets()) === JSON.stringify(last), await frets());
check("there is nothing left to redo", await page.locator("#redo").isDisabled());

// ---- A click is still one step -----------------------------------------------------------------
await page.locator("#undo").click();
await settle();
check("a click takes back the latest change only", (await frets())[1] === before[1] && (await menu("undo").count()) === 0, await frets());
await page.locator("#redo").click();
await settle();
check("... and a click on redo makes it again", JSON.stringify(await frets()) === JSON.stringify(last), await frets());

// Held, then let go beside the button: the next key press on it counts.
{
  const box = await page.locator("#undo").boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await menu("undo").waitFor();
  await page.mouse.move(box.x + box.width / 2, box.y + 400);
  await page.mouse.up();
  await page.keyboard.press("Escape");
  await page.locator("#undo").focus();
  await page.keyboard.press("Enter");
  await settle();
  check("Enter on the button undoes, after a hold let go elsewhere", (await frets())[1] === before[1], await frets());
}

check("no page errors", errors.length === 0, errors);
await browser.close();
if (failed > 0) {
  console.error(`${failed} failed`);
  process.exit(1);
}
