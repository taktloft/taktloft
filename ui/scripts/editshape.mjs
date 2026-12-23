// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel follows its size (#726): one column at the side, columns when there is room,
// a strip at the top or bottom (tabs on a rail, tall sections as one line that opens in
// place), also after a resize in its own window. Needs `tools/devserver` with the demo song.
//
//   node scripts/editshape.mjs [URL] [--shots DIR]

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: shots ? 1.5 : 1 });
await context.addInitScript(() => {
  if (!sessionStorage.getItem("editshape-test")) {
    localStorage.clear();
    sessionStorage.setItem("editshape-test", "1");
  }
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}
const shot = async (name, on = page) => {
  if (shots) await on.screenshot({ path: `${shots}/${name}.png` });
};
const shapeIs = async (shape, on = page) =>
  poll(() => on.evaluate((s) => document.querySelector(".inspector")?.dataset.shape === s, shape), 5000);
const showTab = async (id, on = page) => {
  await on.locator(`.edit-tabs [data-tab="${id}"]`).click();
  await on.waitForTimeout(500);
};
/** Where the shown items of the panel start, left to right: one entry per column. */
const columns = (on = page) =>
  on.evaluate(() => {
    const left = [...document.querySelectorAll(".inspector-group :is(.palette-group:not(.edit-details), .inspector-section, .edit-fold, .edit-line, .edit-row)")]
      .filter((e) => e.getClientRects().length > 0)
      .map((e) => Math.round(e.getBoundingClientRect().left / 100));
    return new Set(left).size;
  });
/** Items of the strip that reach below the panel. */
const tooTall = () =>
  page.evaluate(() => {
    const floor = document.querySelector(".inspector-group").getBoundingClientRect().bottom + 1;
    return [...document.querySelectorAll(".inspector-group :is(.palette-group:not(.edit-details), .palette-pair, .inspector-section, .edit-line, .edit-row)")]
      .filter((e) => e.getClientRects().length > 0 && e.getBoundingClientRect().bottom > floor)
      .map((e) => e.dataset.section ?? e.dataset.group ?? e.textContent.slice(0, 30));
  });
const line = (id) => page.locator(`.edit-line[data-section="${id}"] > button`);
const popover = page.locator(".edit-popover");
/** Whether the open box is what a click at its middle and near its corners would hit. */
const onTop = (on = page) =>
  on.evaluate(() => {
    const box = document.querySelector(".edit-popover");
    if (!box) return false;
    const r = box.getBoundingClientRect();
    return [[0.5, 0.5], [0.1, 0.1], [0.9, 0.9]].every(([x, y]) => box.contains(document.elementFromPoint(r.left + r.width * x, r.top + r.height * y)));
  });

// ---- The side column: as it was ---------------------------------------------------------------

check(await shapeIs("column"), "at the side the panel is one column");
check((await page.locator('.edit-tabs[aria-orientation="horizontal"]').count()) === 1, "with its tabs on top");
check((await page.locator(".edit-line").count()) === 0, "and no one-line sections");
await shot("side");

// ---- A strip at the top --------------------------------------------------------------------

await page.evaluate(() => window.taktloft.dock.moveTo("inspector", "top"));
check(await shapeIs("strip"), "at the top the panel is a strip");
await page.waitForTimeout(600);
check((await page.locator('.edit-tabs[aria-orientation="vertical"]').count()) === 1, "with its tabs on a rail");
check((await columns()) >= 4, "and its groups side by side", await columns());
check((await tooTall()).length === 0, "none of them cut at the bottom", await tooTall());
await shot("top");

check(await poll(async () => (await line("note.chord").textContent())?.includes("E5"), 5000), "the chord is one line with its value");
await line("note.chord").click();
check(await popover.isVisible(), "a click opens its controls");
check((await popover.locator("input").count()) > 0, "with the chord's fields");
const box = await popover.boundingBox();
check(box.x >= 0 && box.y >= 0 && box.x + box.width <= 1441 && box.y + box.height <= 901, "inside the window", box);
await shot("top-chord");
await page.keyboard.press("Escape");
check((await popover.count()) === 0, "Escape closes it");
check(await line("note.chord").evaluate((b) => b === document.activeElement), "and the focus goes back to the line");
await line("note.chord").click();
await page.mouse.click(700, 600);
check((await popover.count()) === 0, "a press elsewhere closes it");

// The tiles work as before.
const half = page.locator('.note-tab .palette-group[data-group="voice"] .palette-button').nth(1);
await half.click();
check(await poll(async () => (await half.getAttribute("aria-pressed")) === "true", 5000), "a tile in the strip acts");
await page.locator('.note-tab .palette-group[data-group="voice"] .palette-button').first().click();

await page.locator('.edit-tabs [data-tab="note"]').focus();
await page.keyboard.press("ArrowDown");
check((await page.locator('.edit-tabs [data-tab="bar"]').getAttribute("aria-selected")) === "true", "Arrow down on the rail goes to the next tab");
await page.waitForTimeout(500);
check((await columns()) >= 3, "the bar's fields flow into columns", await columns());
check((await tooTall()).length === 0, "none cut at the bottom", await tooTall());
await shot("top-bar");

await showTab("track");
check(await poll(async () => (await line("track.tuning").textContent().catch(() => ""))?.includes("E A D G B E"), 5000), "tuning is one line with its strings");
check((await tooTall()).length === 0, "the Track tab fits the strip", await tooTall());
await shot("top-track");
await line("track.tuning").click();
check(await poll(() => popover.locator("select").first().isVisible(), 5000), "its box has the tuning's controls");
await shot("top-tuning");
await page.keyboard.press("Escape");

await showTab("song");
check(await poll(async () => (await line("song.stylesheet").textContent())?.includes("A4"), 5000), "the stylesheet is one line with the paper");
check((await tooTall()).length === 0, "the Song tab fits the strip", await tooTall());
await shot("top-song");

// An editor opened from a box lies over it.
/** Whether a click at `selector`'s middle and corners would hit it. */
const reachable = (selector, on = page) =>
  on.evaluate((s) => {
    const box = document.querySelector(s);
    if (!box) return false;
    const r = box.getBoundingClientRect();
    return [[0.5, 0.5], [0.05, 0.05], [0.95, 0.05], [0.95, 0.95]].every(([x, y]) =>
      box.contains(document.elementFromPoint(r.left + r.width * x, r.top + r.height * y)),
    );
  }, selector);
await showTab("note");
await line("note.whammy").click();
await popover.getByRole("button", { name: /whammy/i }).click();
check(await poll(() => reachable(".curve-editor"), 5000), "the whammy editor opened from a box lies over it");
await page.keyboard.press("Escape");
check((await page.locator(".curve-editor").count()) === 0 && (await popover.count()) === 1, "Escape closes the editor, not the box");
await popover.press("Escape");

// The search takes the box away.
await line("note.chord").click();
await page.keyboard.press("Control+k");
check(await poll(async () => (await popover.count()) === 0, 3000), "opening the search closes the box");
await page.keyboard.press("Escape");

// The wheel moves a strip that is wider than the panel.
await page.setViewportSize({ width: 800, height: 900 });
await showTab("note");
check(await shapeIs("strip"), "a narrower window keeps the strip");
await page.waitForTimeout(400);
const scroll = () => page.evaluate(() => document.querySelector(".inspector-group").scrollLeft);
await page.locator('.note-tab .palette-group[data-group="actions"]').hover();
await page.mouse.wheel(0, 300);
check(await poll(async () => (await scroll()) > 0, 3000), "the mouse wheel scrolls it sideways", await scroll());
for (const group of ["dynamics", "strum"]) {
  await page.evaluate(() => (document.querySelector(".inspector-group").scrollLeft = 0));
  await page.locator(`.note-tab .palette-group[data-group="${group}"] .palette-glyph`).first().hover();
  await page.mouse.wheel(0, 300);
  check(await poll(async () => (await scroll()) > 0, 3000), `also over the ${group} tiles`, await scroll());
}
await page.setViewportSize({ width: 1440, height: 900 });

// ---- At the bottom, and floating large -------------------------------------------------------

await page.evaluate(() => window.taktloft.dock.moveTo("inspector", "bottom"));
await page.evaluate(() => window.taktloft.dock.show("inspector"));
check(await shapeIs("strip"), "at the bottom too it is a strip");
await page.waitForTimeout(500);
await shot("bottom");

await page.evaluate(() => {
  window.taktloft.dock.moveTo("inspector", "float");
  window.taktloft.dock.api.getPanel("inspector").group.api.setSize({ width: 900, height: 640 });
});
check(await shapeIs("columns"), "floating large it opens into columns");
await page.waitForTimeout(500);
check((await columns()) >= 3, "at least three of them", await columns());
check((await page.locator(".edit-line").count()) === 0, "with every section shown");
await shot("float");

// A floating panel made low: its box lies over it, not under.
await page.evaluate(() => window.taktloft.dock.api.getPanel("inspector").group.api.setSize({ width: 900, height: 260 }));
check(await shapeIs("strip"), "made low, the floating panel is a strip");
await showTab("track");
await line("track.tuning").click();
check(await poll(() => onTop(), 3000), "a line's box lies over the floating panel");
await page.keyboard.press("Escape");

// A section the user folded is a line in a strip too.
await page.locator('.inspector-section[data-section="track.notation"] > summary').click();
check(await poll(async () => (await line("track.notation").count()) === 1, 3000), "a section folded by the user is a line");
await line("track.notation").click();
check((await popover.locator('input[type="checkbox"]').count()) === 2, "with its controls in the box");
await page.keyboard.press("Escape");
// A value editor opened from a box, in a strip too low for Level and pan.
await page.evaluate(() => window.taktloft.dock.api.getPanel("inspector").group.api.setSize({ width: 900, height: 150 }));
await showTab("note");
await showTab("track");
await line("track.mix").click();
await popover.locator('[role="slider"]').first().click({ button: "right" });
check(await poll(() => reachable(".value-editor"), 5000), "the value editor opened from a box lies over it");
await page.keyboard.press("Escape");
check((await page.locator(".value-editor").count()) === 0 && (await popover.count()) === 1, "Escape closes the value editor, not the box");
await popover.press("Escape");
await showTab("note");

// ---- In its own window, resized --------------------------------------------------------------

const opened = context.waitForEvent("page");
await page.evaluate(() => window.taktloft.dock.popout("inspector"));
const own = await opened;
own.on("pageerror", (e) => errors.push(e.message));
await own.setViewportSize({ width: 1200, height: 800 });
check(await shapeIs("columns", own), "in its own window it opens into columns");
await own.waitForTimeout(500);
await shot("window", own);
await own.setViewportSize({ width: 1200, height: 260 });
check(await shapeIs("strip", own), "made low, that window shows the strip");
await own.waitForTimeout(500);
await shot("window-strip", own);
await own.locator('.edit-line[data-section="note.chord"] > button').click();
check(await own.locator(".edit-popover").isVisible(), "and a line opens its box in that window");
await own.keyboard.press("Escape");
await own.setViewportSize({ width: 320, height: 700 });
check(await shapeIs("column", own), "made narrow, it is one column again");

// ---- The compact layout's sheet --------------------------------------------------------------

const small = await browser.newContext({ viewport: { width: 1440, height: 900 } });
await small.addInitScript(() => {
  localStorage.clear();
  localStorage.setItem("uiSize", "200");
});
const sheet = await small.newPage();
sheet.on("pageerror", (e) => errors.push(e.message));
await sheet.goto(address.href);
await sheet.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await sheet.click('#rail button[data-panel="inspector"]');
check(await shapeIs("strip", sheet), "the compact layout's sheet shows the strip");
await sheet.click('.edit-tabs [data-tab="track"]');
await sheet.click('.edit-line[data-section="track.info"] > button');
check(await poll(() => onTop(sheet), 3000), "a line's box lies over the sheet");

check(errors.length === 0, "no errors on the page", errors);
await browser.close();
console.log(failed === 0 ? "all checks passed" : `${failed} checks failed`);
process.exit(failed === 0 ? 0 : 1);
