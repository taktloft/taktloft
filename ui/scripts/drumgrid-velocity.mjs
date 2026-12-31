// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid's velocity lane: shown by the toolbar, drawn in (#889).
//   node scripts/drumgrid-velocity.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const { page, check, drum, head, cellOf, undoInScore, until, box, scroller, finish } = await startDrumGrid();
await page.locator(".drumgrid-field select").selectOption("16");
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
await page.waitForTimeout(300);

/** The ride's hits in the first bar as the engine has them: "step level". */
const RIDE = 51;
const hits = () => page.evaluate(async ([t, midi]) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  const grid = await api.drumGrid({ track: track.id, firstBar: 0, bars: 1, step: [1, 16] });
  return grid.hits.filter((h) => grid.pieces[h.piece]?.midi === midi).sort((a, b) => a.at[0] / a.at[1] - b.at[0] / b.at[1])
    .map((h) => `${Math.round((h.at[0] / h.at[1]) * 480) / 30} ${h.dynamic}`).join(", ");
}, [drum, RIDE]);
const is = async (name, want) => check(name, await until(async () => (await hits()) === want), { want, is: await hits() });
const tile = async (step) => cellOf(await head("Ride").getAttribute("data-lane"), 0, step);
const lane = page.locator(".drumgrid-velocity");
const area = page.locator(".drumgrid-velocity-area");
const bars = page.locator('.drumgrid-velocity-bar[data-bar="0"]');
const toggle = page.locator("[data-velocity-lane]");
/** The point of the lane at a tile's start, in the middle of a level (0 ppp to 7 fff). */
async function at(step, level) {
  const [t, a] = [await box(await tile(step)), await box(area)];
  return [t.x, a.y + a.height * (1 - (level + 0.5) / 8)];
}
async function drag(from, to, end = () => page.mouse.up()) {
  await page.mouse.move(...(await at(...from)));
  await page.mouse.down();
  await page.mouse.move(...(await at(...to)), { steps: 3 });
  await end();
}

check("no velocity lane at first", (await lane.count()) === 0 && (await toggle.getAttribute("aria-pressed")) === "false");
await (await tile(0)).focus();
for (let k = 0; k < 7; k++) await page.keyboard.press("Shift+ArrowRight");
await page.keyboard.press("Enter");
await is("eight hits", "0 mf, 1 mf, 2 mf, 3 mf, 4 mf, 5 mf, 6 mf, 7 mf");
await toggle.click();
await lane.waitFor({ state: "visible" });
check("a bar for each hit of the lane", await until(async () => (await bars.count()) === 8), await bars.count());
await page.locator(".drumgrid-cell").first().focus();
await page.keyboard.press("Escape");
await page.locator(".drumgrid-cell").first().focus();
check("the focused lane is shown", await until(async () => (await lane.locator(".drumgrid-velocity-head span").textContent()) === "Crash 1"));
await (await tile(0)).focus();
check("its name too", await until(async () => (await lane.locator(".drumgrid-velocity-head span").textContent()) === "Ride" && (await bars.count()) === 8));

const shows = (name) => until(async () => (await lane.locator(".drumgrid-velocity-head span").textContent()) === name);
await head("Snare").locator(".drumgrid-lane-name").focus();
check("a lane's name with the focus shows that lane", await shows("Snare"));
await (await tile(0)).focus();
check("a tile shows its own again", await shows("Ride"));

// ---- Drawing ----
await drag([0, 0], [7, 7]);
await is("a drag draws a ramp", "0 ppp, 1 pp, 2 p, 3 mp, 4 mf, 5 f, 6 ff, 7 fff");
const heights = await bars.evaluateAll((list) => list.map((b) => b.getBoundingClientRect().height));
check("louder bars are higher", heights.every((h, k) => k === 0 || h > heights[k - 1]), heights);
await undoInScore();
await is("one undo takes it back", "0 mf, 1 mf, 2 mf, 3 mf, 4 mf, 5 mf, 6 mf, 7 mf");
await (await tile(0)).focus();
await drag([2, 6], [2, 6]);
await is("a click sets one hit", "0 mf, 1 mf, 2 ff, 3 mf, 4 mf, 5 mf, 6 mf, 7 mf");
await drag([3, 0], [6, 0], async () => {
  check("the drag shows as it goes", await until(async () => (await page.locator('.drumgrid-velocity-bar[data-bar="0"][data-dynamic="ppp"]').count()) >= 3));
  await page.keyboard.press("Escape");
  await page.mouse.up();
});
await page.waitForTimeout(400);
await is("Esc takes a drag back", "0 mf, 1 mf, 2 ff, 3 mf, 4 mf, 5 mf, 6 mf, 7 mf");

// ---- Only what is seen changes ----
const SNARE = 38;
const level = () => page.evaluate(async ([t, midi]) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  const grid = await api.drumGrid({ track: track.id, firstBar: 0, bars: 1, step: [1, 16] });
  return grid.hits.filter((h) => grid.pieces[h.piece]?.midi === midi).map((h) => h.dynamic).join();
}, [drum, SNARE]);
const snare = await level();
await head("Snare").locator(".drumgrid-lane-name").focus();
await shows("Snare");
await page.evaluate(() => window.taktloft.view.canvas.focus());
await drag([4, 7], [4, 7]);
check("a press from elsewhere changes the lane that is shown", (await until(async () => (await level()) === snare.replace(/^\w+/, "fff"))) && (await shows("Snare")), await level());
await page.keyboard.press("PageDown");
await page.waitForTimeout(500);
await undoInScore();
for (let k = 0; k < 3 && (await level()) !== snare; k++) await undoInScore();
await is("the ride is as it was", "0 mf, 1 mf, 2 ff, 3 mf, 4 mf, 5 mf, 6 mf, 7 mf");
await head("Snare").locator(".drumgrid-lane-name").focus();
await page.locator(".drumgrid-group-toggle", { hasText: "Snare" }).click();
check("a folded lane gives way to the focused tile's", await until(async () => !["", "Snare"].includes(await lane.locator(".drumgrid-velocity-head span").textContent())));
await page.locator(".drumgrid-group-toggle", { hasText: "Snare" }).click();
await (await tile(0)).focus();
await shows("Ride");
// The hi-hat has hits all along: from the third bar, a drag goes past the left edge. The grid scrolls
// along for as long as the pointer is there, so how far it gets depends on the machine.
const hat = await head("Hi-hat").getAttribute("data-lane");
await cellOf(hat, 0, 0).focus();
await shows("Hi-hat");
const right = await cellOf(hat, 2, 0).evaluate((e) => e.closest(".drumgrid-bar").offsetLeft);
// The focused tile's cursor comes into view once the engine has answered, on a slow machine after
// this scroll: so again until it holds.
let from = 0;
await until(async () => {
  await scroller.evaluate((e, x) => { e.scrollLeft = x; }, right);
  await page.waitForTimeout(500);
  from = await scroller.evaluate((e) => e.scrollLeft);
  return Math.abs(from - right) < 1;
});
check("the grid stands at the third bar", Math.abs(from - right) < 1, { from, right });
{
  const a = await box(area);
  await page.mouse.move(a.x + 200, a.y + 3);
  await page.mouse.down();
  await page.mouse.move(a.x - 150, a.y + 3);
  await page.mouse.up();
}
const loud = () => page.locator(".drumgrid-velocity-bar").evaluateAll((list) => list.map((b) => [Number.parseFloat(b.style.left), b.dataset.dynamic === "fff"]));
await until(async () => (await loud()).some(([, l]) => l));
await page.waitForTimeout(300);
const to = await scroller.evaluate((e) => e.scrollLeft);
const drawn = await loud();
const hidden = drawn.filter(([x]) => x < to - 3);
check("a drag past the edge changes hits in view", drawn.some(([x, l]) => l && x < from + 100), { from, to, drawn });
check("and leaves those out of view alone", hidden.length > 0 && hidden.every(([, l]) => !l), { from, to, drawn });
check("no level is shown once the pointer is elsewhere", (await lane.locator(".drumgrid-velocity-head b").textContent()) === "");
await undoInScore();
await scroller.evaluate((e) => { e.scrollLeft = 0; });
await page.waitForTimeout(300);

// ---- With a selection ----
await (await tile(4)).focus();
await page.keyboard.press("Shift+ArrowRight");
check("the other hits are dimmed", await until(async () => (await page.locator('.drumgrid-velocity-bar[data-bar="0"][data-dim="false"]').count()) === 2 && (await bars.count()) === 8));
await drag([0, 1], [7, 1]);
await is("only the selected hits change", "0 mf, 1 mf, 2 ff, 3 mf, 4 pp, 5 pp, 6 mf, 7 mf");
check("the selection stays", (await page.locator(".drumgrid-selection").count()) === 1);
await page.keyboard.press("Shift+ArrowDown");
check("several lanes", await until(async () => (await lane.locator(".drumgrid-velocity-head span").textContent()) === "2 lanes"));
await page.keyboard.press("Escape");

// ---- It goes along with the grid ----
const together = async (step) => {
  const [t, b] = [await box(await tile(step)), await box(page.locator(`.drumgrid-velocity-bar[data-bar="0"][data-tile="${step}"]`))];
  return Math.abs(b.x + b.width / 2 - t.x) < 2;
};
await (await tile(6)).focus();
check("bars stand under their hits", await until(() => together(6)));
await scroller.evaluate((e) => { e.scrollLeft = 60; });
check("also scrolled", await until(() => together(6)));
const middle = await box(area);
await page.mouse.move(middle.x + 200, middle.y + 10);
await page.keyboard.down("Control");
await page.mouse.wheel(0, -200);
await page.keyboard.up("Control");
check("Ctrl+wheel over the lane zooms both", (await until(() => together(6))) && (await page.locator(".grid-zoom").textContent()) !== "100%", await page.locator(".grid-zoom").textContent());
await page.locator(".grid-zoom").click();
await scroller.evaluate((e) => { e.scrollLeft = 0; });
await until(() => together(6));

// ---- Triplet beats ----
await (await tile(8)).focus();
await page.keyboard.press("t");
await page.locator('.drumgrid-tri-bracket[data-beat="2"]').first().waitFor({ state: "visible" });
for (let k = 0; k < 2; k++) await page.keyboard.press("Shift+ArrowRight");
await page.keyboard.press("Enter");
const straight = "0 mf, 1 mf, 2 ff, 3 mf, 4 pp, 5 pp, 6 mf, 7 mf";
await is("a triplet", `${straight}, 8 mf, 9.33 mf, 10.67 mf`.replace("9.33", String(Math.round((7 / 12) * 480) / 30)).replace("10.67", String(Math.round((8 / 12) * 480) / 30)));
await drag([8, 7], [10, 7]);
await until(async () => (await hits()).split("fff").length === 4);
check("a drag passes triplet hits", (await hits()).split("fff").length === 4 && (await hits()).startsWith(straight), await hits());
await page.keyboard.press("Escape");

// ---- The lowest panel ----
await page.evaluate(() => window.taktloft.dock.api.getPanel("drumgrid").group.api.setSize({ height: 160 }));
await page.waitForTimeout(400);
const inside = async () => {
  const [a, p] = [await box(area), await box(page.locator(".drumgrid"))];
  return a.y + a.height <= p.y + p.height + 1;
};
check("the lowest panel has the whole lane", await inside(), { area: await box(area), panel: await box(page.locator(".drumgrid")) });

// ---- The choice is kept ----
check("the choice is kept", (await page.evaluate(() => localStorage.getItem("drumGridVelocityLane"))) === "true");
await toggle.click();
check("the toolbar's button hides it again", (await lane.count()) === 0 && (await page.evaluate(() => localStorage.getItem("drumGridVelocityLane"))) === "false");

for (let k = 0; k < 20 && (await hits()) !== ""; k++) await undoInScore();
await is("undo brings the song back", "");
await finish();
