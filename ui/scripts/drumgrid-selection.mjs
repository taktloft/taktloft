// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The wheel as in the score, and the selection of tiles: Shift+click and dragging select, copy,
// clear and paste (onto other lanes too), and Shift+Enter for an accented hit.
//
//   node scripts/drumgrid-selection.mjs [URL]

import { wheelMoves } from "./browser.mjs";
import { startDrumGrid } from "./drumgrid-common.mjs";

const { page, check, drum, scroller, kitSize, finish } = await startDrumGrid();

// The wheel as in the score: sideways; with Shift up and down.
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
const middle = await scroller.boundingBox();
await page.mouse.move(middle.x + middle.width / 2, middle.y + middle.height / 2);
await page.mouse.wheel(0, 300);
await page.waitForTimeout(150);
const sideways = await scroller.evaluate((e) => [e.scrollLeft, e.scrollTop]);
check("the wheel scrolls through the song", sideways[0] > 100 && sideways[1] === 0, sideways);
await page.evaluate(() => {
  const e = document.querySelector(".drumgrid-scroll");
  e.dispatchEvent(new WheelEvent("wheel", { deltaY: 300, shiftKey: true, bubbles: true, cancelable: true }));
});
await page.waitForTimeout(150);
const down = await scroller.evaluate((e) => [e.scrollLeft, e.scrollTop, e.scrollHeight - e.clientHeight]);
check("Shift+wheel scrolls up and down", down[0] === sideways[0] && (down[1] > 0 || down[2] <= 0), down);
// The same rule as in the score and the other panels (#604): over the lane names up and down,
// over the bars sideways, and Shift inverts it.
const wheelGrid = async (selector, shiftKey, init = { deltaY: 60 }) => {
  await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
  return wheelMoves(page, selector, ".drumgrid-scroll", { ...init, shiftKey });
};
let moved = await wheelGrid(".drumgrid-cell", false);
check("the wheel over the bars scrolls sideways", moved[0] > 0 && moved[1] === 0, moved);
moved = await wheelGrid(".drumgrid-lane-name", false);
check("the wheel over the lane names scrolls up and down (when there is room)", moved[0] === 0 && (moved[1] > 0 || down[2] <= 0), moved);
moved = await wheelGrid(".drumgrid-cell", true);
check("Shift+wheel over the bars scrolls up and down (when there is room)", moved[0] === 0 && (moved[1] > 0 || down[2] <= 0), moved);
moved = await wheelGrid(".drumgrid-lane-name", true);
check("Shift+wheel over the lane names scrolls sideways", moved[0] > 0 && moved[1] === 0, moved);
// A touchpad follows the fingers (#623): sideways is sideways, up and down is up and down.
for (const selector of [".drumgrid-cell", ".drumgrid-lane-name"]) {
  moved = await wheelGrid(selector, false, { deltaX: 12 });
  check(`touchpad: fingers sideways over ${selector} scroll sideways`, moved[0] > 0 && moved[1] === 0, moved);
  moved = await wheelGrid(selector, false, { deltaY: 12 });
  check(`touchpad: fingers down over ${selector} scroll down (when there is room)`, moved[0] === 0 && (moved[1] > 0 || down[2] <= 0), moved);
}
await page.waitForTimeout(300); // the touchpad gesture is over
// ---- Selection, copy and paste ----
const hitsOf = () => page.evaluate(async (t) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  return (await api.drumGrid({ track: track.id, firstBar: 0, bars: 1e6, step: [1, 16] })).hits.map((h) => `${h.bar}:${h.step}:${h.piece}`);
}, drum);
const inBar = (hits, bar, pieces) => hits.filter((h) => h.startsWith(`${bar}:`) && pieces.includes(Number(h.split(":")[2]))).map((h) => h.slice(h.indexOf(":") + 1)).sort().join();
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
await page.waitForTimeout(150);
const cellLoc = (lane, bar, stepIndex) => page.locator(`.drumgrid-cell[data-lane="${lane}"][data-bar="${bar}"][data-step="${stepIndex}"]`);
async function dragCells(from, to) {
  const a = await from.boundingBox();
  const b = await to.boundingBox();
  await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(100);
}
// Click, then Shift+click: everything between is selected; no hit changes.
const beforeShift = await hitsOf();
await cellLoc("p2", 0, 2).click();
await cellLoc("p1", 0, 9).click({ modifiers: ["Shift"] });
await page.waitForTimeout(150);
const selBox = await page.locator(".drumgrid-selection").boundingBox();
const c1 = await cellLoc("p2", 0, 2).boundingBox();
const c2 = await cellLoc("p1", 0, 9).boundingBox();
check("Shift+click selects from the focused tile to the clicked one", selBox && Math.abs(selBox.x - c1.x) < 4 && Math.abs(selBox.x + selBox.width - (c2.x + c2.width)) < 4 && Math.abs(selBox.y + selBox.height - (c2.y + c2.height)) < 4, { selBox, c1, c2 });
check("and sets no hit", (await hitsOf()).join() === beforeShift.join());
await page.keyboard.press("Escape");
// Hi-hat (p2) and snare (p1) of bar 1 into bar 2 (both in view).
const start = await hitsOf();
await dragCells(cellLoc("p2", 0, 0), cellLoc("p1", 0, 15));
check("dragging across cells shows a selection", (await page.locator(".drumgrid-selection").count()) === 1);
check("a drag sets no hit", (await hitsOf()).join() === start.join());
await page.keyboard.press("Control+c");
// The "copied" message can move the panel a little: wait until it is shown.
await page.waitForTimeout(400);
// Clear bar 2 the same way, then paste there.
await dragCells(cellLoc("p2", 1, 0), cellLoc("p1", 1, 15));
await page.keyboard.press("Delete");
await page.waitForTimeout(400);
check("Delete clears the selected hits", inBar(await hitsOf(), 1, [1, 2]) === "", inBar(await hitsOf(), 1, [1, 2]));
await page.keyboard.press("Control+v");
await page.waitForTimeout(500);
const pasted = await hitsOf();
check("Ctrl+V pastes bar 1's hi-hat and snare into bar 2", inBar(pasted, 1, [1, 2]) === inBar(pasted, 0, [1, 2]) && inBar(pasted, 0, [1, 2]) !== "", [inBar(pasted, 0, [1, 2]), inBar(pasted, 1, [1, 2])]);
check("the pasted area is selected", (await page.locator(".drumgrid-selection").count()) === 1);
check("the other lanes stay as they were", inBar(pasted, 1, [0, 3]) === inBar(start, 1, [0, 3]));
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForTimeout(400);
check("one undo takes the whole paste back", inBar(await hitsOf(), 1, [1, 2]) === "");
await page.keyboard.press("Control+z");
await page.waitForTimeout(400);
check("and one more the Delete", inBar(await hitsOf(), 1, [1, 2]) === inBar(start, 1, [1, 2]));
// One lane copied goes onto the lane pasted on: bar 1's hi-hat onto the ride (a new sound).
await cellLoc("p2", 0, 0).focus();
for (let k = 0; k < 15; k++) await page.keyboard.press("Shift+ArrowRight");
await page.keyboard.press("Control+c");
const kitBefore = await kitSize();
await page.keyboard.press("Escape");
check("Escape drops the selection first", (await page.locator(".drumgrid-selection").count()) === 0);
check("and the grid keeps the focus", await page.evaluate(() => document.activeElement?.classList.contains("drumgrid-cell")));
await cellLoc("m51", 1, 0).focus();
await page.keyboard.press("Control+v");
await page.waitForTimeout(500);
const rideHits = (await hitsOf()).filter((h) => h.startsWith("1:") && h.endsWith(`:${kitBefore}`)).length;
const hatHits = (await hitsOf()).filter((h) => h.startsWith("0:") && h.endsWith(":2")).length;
check("one lane pastes onto the lane pasted on, adding the ride to the kit", (await kitSize()) === kitBefore + 1 && rideHits === hatHits && hatHits > 0, { rideHits, hatHits });
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForTimeout(400);
check("undo takes the ride back", (await kitSize()) === kitBefore);
// Shift+Enter on the focused tile: an accented hit (then undone).
await cellLoc("p2", 0, 1).focus();
await page.keyboard.press("Shift+Enter");
await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p2"][data-bar="0"][data-step="1"]')?.dataset.accent === "true", null, { timeout: 5000 }).catch(() => {});
check("Shift+Enter sets an accented hit", (await cellLoc("p2", 0, 1).getAttribute("data-accent")) === "true");
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForTimeout(300);

await finish();
