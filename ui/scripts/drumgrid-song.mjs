// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The whole song, the lanes and the cursor (issue #311): the standard kit's lanes, the cursor
// shared with the score both ways, clicks on tiles (the first focuses, the next sets the hit, a
// quick double-click sets it once), and the grid with a guitar under the cursor. With SHOT=<file>
// it saves a screenshot of the panel.
//
//   node scripts/drumgrid-song.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";
import { poll } from "./browser.mjs";

const {
  page, check, settle, goTo, picker, drums, drum, laneNames, standard, scroller, kitSize, finish,
} = await startDrumGrid();

const cursorTrack = () => page.evaluate(() => window.taktloft.editorApi.cursorAt()?.track);
check("the demo song has exactly one drum track", drums.length === 1, drums);
// The cursor on a guitar: the grid still shows the drums, there is no drop-down.
check("with one drum track the grid shows it though the cursor is on a guitar", (await cursorTrack()) === 0);
check("no drop-down with one drum track", (await picker.count()) === 0);
check("its name is shown", (await page.locator(".drumgrid-track-name").count()) === 1);
// ---- The whole song, the lanes, the cursor (issue #311) ----
const bars = await page.evaluate(() => window.taktloft.view.system.masterBars.length);
const names = await laneNames();
check("the standard kit's lanes come first, top to bottom as on a drum set", standard.every((n, k) => names[k] === n), names);
check("no other lanes without hits", names.length === standard.length, names);
// The demo's kicks are in voice 2 (#312): the Kick lane shows them.
{
  const kickLane = await page.locator(".drumgrid-head", { has: page.locator(".drumgrid-lane-name", { hasText: /^Kick$/ }) }).getAttribute("data-lane");
  const kicks = await page.locator(`.drumgrid-cell[data-lane="${kickLane}"][data-bar="0"][aria-pressed="true"]`).count();
  check("the Kick lane shows the demo's kicks from voice 2", kicks > 0, { kickLane, kicks });
  // Its General MIDI number follows its name, in a lighter font (#338, point 6).
  const midi = page.locator(`.drumgrid-head[data-lane="${kickLane}"] .drumgrid-lane-midi`);
  check("the Kick lane shows its General MIDI number", (await midi.textContent()) === "35", await midi.textContent());
  const lighter = await midi.evaluate((e) => getComputedStyle(e).color !== getComputedStyle(e.previousElementSibling).color);
  check("in a lighter colour than the name", lighter);
}
const barNumbers = () => page.locator(".drumgrid-bar-number").allTextContents();
await scroller.evaluate((e) => (e.scrollLeft = e.scrollWidth));
// The bars scrolled in are drawn on the next frames: on a slow machine that takes longer.
const last = (await poll(async () => {
  const shown = await barNumbers();
  return shown.includes(String(bars)) ? shown : null;
}, { timeout: 3000 })) ?? (await barNumbers());
check("scrolled to the end, the grid shows the song's last bar", last.includes(String(bars)), { bars, last });
check("only the bars near the view are made", last.length < bars || bars < 12, last.length);
// The score's cursor moves: the grid's cursor line follows and comes into view.
await goTo(drum, bars - 1);
await goTo(drum, 1);
await page.waitForTimeout(300);
const inView = () =>
  page.evaluate(() => {
    const line = document.querySelector(".drumgrid-cursor")?.getBoundingClientRect();
    const box = document.querySelector(".drumgrid-scroll").getBoundingClientRect();
    return line ? line.left >= box.left && line.right <= box.right : false;
  });
check("the grid's cursor follows the score's to bar 2 and is in view", await inView());
const cursorLeft = () => page.evaluate(() => document.querySelector(".drumgrid-cursor").getBoundingClientRect().left);
const barLeft = (n) =>
  page.evaluate((n) => {
    const number = [...document.querySelectorAll(".drumgrid-bar-number")].find((e) => e.textContent === String(n));
    return number?.closest(".drumgrid-bar").getBoundingClientRect().left;
  }, n);
check("it stands at the start of bar 2", Math.abs((await cursorLeft()) - (await barLeft(2))) < 2);
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("ArrowRight");
await page.waitForTimeout(200);
check("an arrow in the score moves it along the bar", (await cursorLeft()) > (await barLeft(2)) + 4);
// A click in the ruler puts the score's cursor there.
await page.locator(".drumgrid-bar", { has: page.locator(".drumgrid-bar-number", { hasText: /^3$/ }) }).locator(".drumgrid-ruler").click({ position: { x: 3, y: 20 } });
await page.waitForTimeout(200);
let at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("a click in the ruler of bar 3 puts the score's cursor on the drums in bar 3", at.track === drum && at.bar === 2, at);
// The first click focuses a tile and moves the score's cursor; a click on the focused tile sets
// the hit. On a sound the demo's small kit lacks, the sound joins the kit.
const before = await kitSize();
const midTom = page.locator('.drumgrid-cell[data-lane="m47"][data-bar="2"][data-step="4"]');
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await midTom.click();
await page.waitForTimeout(300);
check("the first click focuses the tile and sets no hit", (await midTom.evaluate((e) => e === document.activeElement)) && (await midTom.getAttribute("aria-pressed")) === "false" && (await kitSize()) === before);
at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("it puts the score's cursor on the drums there", at.track === drum && at.bar === 2, at);
check("the focused tile has a ring", (await midTom.evaluate((e) => getComputedStyle(e, "::before").boxShadow)) !== "none");
await midTom.click();
await settle();
await page.waitForFunction(() => document.querySelector('.drumgrid-cell[aria-pressed="true"][data-bar="2"][data-step="4"]') !== null, null, { timeout: 5000 });
const after = await kitSize();
check("a hit on the mid tom adds it to the kit", after === before + 1, { before, after });
await page.waitForFunction(() => [...document.querySelectorAll(".drumgrid-head")][6]?.dataset.lane.startsWith("p"), null, { timeout: 5000 }).catch(() => {});
const midLane = await page.evaluate(() => [...document.querySelectorAll(".drumgrid-head")][6].querySelector(".drumgrid-lane-name").textContent.trim());
check("the mid tom keeps its lane", midLane === "Mid tom", midLane);
at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("the score's cursor goes to the hit's bar", at.track === drum && at.bar === 2, at);
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await settle();
await page.waitForTimeout(400);
check("undo takes the hit and the new sound back", (await kitSize()) === before);
// A quick double-click on a tile that hasn't the focus sets its hit, once (#338, point 5).
{
  const tile = page.locator('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]');
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  check("the tile has no hit and no focus", (await tile.getAttribute("aria-pressed")) === "false" && !(await tile.evaluate((e) => e === document.activeElement)));
  await tile.dblclick();
  await settle();
  await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]')?.getAttribute("aria-pressed") === "true", null, { timeout: 5000 }).catch(() => {});
  check("a double-click sets the hit", (await tile.getAttribute("aria-pressed")) === "true");
  // Now focused: a double-click clears it, once (not cleared and set again).
  await tile.dblclick();
  await settle();
  await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]')?.getAttribute("aria-pressed") === "false", null, { timeout: 5000 }).catch(() => {});
  check("a double-click on the focused tile clears it", (await tile.getAttribute("aria-pressed")) === "false");
  await page.evaluate(() => window.taktloft.view.canvas.focus());
  await page.keyboard.press("Control+z");
  await settle();
  await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]')?.getAttribute("aria-pressed") === "true", null, { timeout: 5000 }).catch(() => {});
  check("one undo brings the hit back: the double-click was one change", (await tile.getAttribute("aria-pressed")) === "true");
  await page.keyboard.press("Control+z");
  await settle();
  await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]')?.getAttribute("aria-pressed") === "false", null, { timeout: 5000 }).catch(() => {});
  check("a second undo takes it away", (await tile.getAttribute("aria-pressed")) === "false");
}
if (process.env.SHOT) {
  await goTo(drums[0], 1);
  await page.waitForTimeout(500);
  await page.locator('.tl-panel[data-panel="drumgrid"]').screenshot({ path: process.env.SHOT });
}

await finish();
