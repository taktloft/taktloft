// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The bar of the drum grid's selection: levels, fill, shapes and repeat (#888).
//   node scripts/drumgrid-shapes.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const { page, check, drum, head, cellOf, undoInScore, until, scrollTo, box, scroller, finish } = await startDrumGrid();
const height = (px) => page.evaluate((h) => window.taktloft.dock.api.getPanel("drumgrid").group.api.setSize({ height: h }), px);
await height(560);
await page.locator(".drumgrid-field select").selectOption("16");
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
await page.waitForTimeout(300);

/** The hits of a sound in the first bar as the engine has them: "step level". */
const hitsOf = (midi) => page.evaluate(async ([t, midi]) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  const grid = await api.drumGrid({ track: track.id, firstBar: 0, bars: 1, step: [1, 16] });
  return grid.hits.filter((h) => grid.pieces[h.piece].midi === midi).sort((a, b) => a.at[0] / a.at[1] - b.at[0] / b.at[1])
    .map((h) => `${(h.at[0] / h.at[1]) * 16} ${h.dynamic}${h.accent ? ">" : ""}`).join(", ");
}, [drum, midi]);
const RIDE = 51;
const is = async (name, want, midi = RIDE) => check(name, await until(async () => (await hitsOf(midi)) === want), { want, is: await hitsOf(midi) });
const steps = (n, every = 1, level = "mf") => Array.from({ length: Math.ceil(n / every) }, (_, k) => `${k * every} ${level}`).join(", ");
/** A tile of the ride: its lane gets another key with the first hit. */
const tile = async (step) => cellOf(await head("Ride").getAttribute("data-lane"), 0, step);
const bar = page.locator(".drumgrid-selection-bar");
const place = () => bar.getAttribute("data-place");
/** Selects the ride's first `n` tiles. */
async function select(n) {
  const [a, b] = [await box(await tile(0)), await box(await tile(n - 1))];
  await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 5 });
  check("no bar over the grid during the drag", !(await bar.isVisible()));
  await page.mouse.up();
  await bar.waitFor({ state: "visible", timeout: 3000 });
}

await is("no ride in the first bar", "");
check("no bar without a selection", (await bar.count()) === 0);
await select(8);
const [selection, over] = [await box(page.locator(".drumgrid-selection")), await box(bar.locator(".drumgrid-selection-tools"))];
check("the bar is below the selection and doesn't cover it", (await place()) === "float" && over.y >= selection.y + selection.height && over.y < selection.y + selection.height + 20, { selection, over });
check("shapes and repeat wait for a hit", (await bar.locator("[data-shape]:disabled").count()) === 4 && (await bar.locator("[data-repeat]").isDisabled()));

// ---- Fill ----
await bar.locator('[data-fill="4"]').click();
await is("fill every 4th", steps(8, 4));
await bar.locator('[data-level="p"]').click();
await is("a level for all selected hits", steps(8, 4, "p"));
check("the bar shows their level", await until(async () => (await bar.locator('[data-level="p"]').getAttribute("aria-pressed")) === "true"));
await page.keyboard.press("5");
await is("the keys go on working: the focus is on the tile", steps(8, 4));
await page.keyboard.press("PageDown");
await is("softer", steps(8, 4, "mp"));
await bar.locator('[data-fill="3"]').click();
await is("a fill keeps the hits there", "0 mp, 3 mf, 4 mp, 6 mf");
await undoInScore();
await is("one undo takes the fill back", steps(8, 4, "mp"));
// Right after an undo the grid still shows the hits that are gone (#897).
await bar.locator('[data-fill="1"]').click();
await is("a fill of every tile", "0 mp, 1 mf, 2 mf, 3 mf, 4 mp, 5 mf, 6 mf, 7 mf");
await undoInScore();
await bar.locator('[data-fill="2"]').click();
await is("a fill right after an undo fills every tile it should", "0 mp, 2 mf, 4 mp, 6 mf");
await undoInScore();
await is("and is one undo", steps(8, 4, "mp"));
// Nor does a change of the hits bring those back that an undo has just taken out (#900).
const still = "0 mp, 4 mp";
for (const [key, want] of [["Shift+Enter", "0 f>, 4 f>"], ["Alt+Enter", "0 p, 4 p"], ["PageUp", "0 mf, 4 mf"], ["7", "0 ff, 4 ff"], ["Alt+ArrowRight", "1 mp, 5 mp"]]) {
  await bar.locator('[data-fill="1"]').click();
  await is(`filled before ${key}`, "0 mp, 1 mf, 2 mf, 3 mf, 4 mp, 5 mf, 6 mf, 7 mf");
  await undoInScore();
  await (await tile(0)).evaluate((e) => e.focus({ preventScroll: true }));
  await page.keyboard.press(key);
  await is(`${key} right after an undo changes only the hits there are`, want);
  await undoInScore();
  await is(`${key}: one undo`, still);
  if (key === "7" || key === "Alt+ArrowRight") {
    // The key set the level of new hits, the move the selection: both as before, on an empty tile
    // without a selection, and by keys (the grid may still be scrolling to the cursor).
    await (await tile(1)).focus();
    await page.keyboard.press("Escape");
    await page.keyboard.press("5");
    await (await tile(0)).focus();
    for (let k = 0; k < 7; k++) await page.keyboard.press("Shift+ArrowRight");
  }
}
/** Fills the selection and takes it back; the tile has the focus then, and the grid is behind. */
async function fillAndUndo() {
  await bar.locator('[data-fill="1"]').click();
  await is("filled again", "0 mp, 1 mf, 2 mf, 3 mf, 4 mp, 5 mf, 6 mf, 7 mf");
  await undoInScore();
  await (await tile(0)).evaluate((e) => e.focus({ preventScroll: true }));
}
await fillAndUndo();
await bar.locator('[data-shape="beats"]').click();
await is("a shape right after an undo changes only the hits there are", "0 f>, 4 f>");
await undoInScore();
await is("shape: one undo", still);
await fillAndUndo();
await page.keyboard.press("Control+x");
await page.keyboard.press("Control+v");
await is("cut and paste right after an undo have only the hits there are", still);
await undoInScore();
await is("the paste is one undo", "");
await undoInScore();
await is("and the cut", still);
await fillAndUndo();
await page.keyboard.press("p");
{
  const [a, b] = await page.evaluate(() => {
    const lane = [...document.querySelectorAll(".drumgrid-head")].find((h) => h.querySelector(".drumgrid-lane-name").textContent === "Ride").dataset.lane;
    return [8, 0].map((step) => {
      const r = document.querySelector(`.drumgrid-cell[data-lane="${lane}"][data-bar="0"][data-step="${step}"]`).getBoundingClientRect();
      return [r.x + r.width / 2, r.y + r.height / 2];
    });
  });
  await page.mouse.move(...a);
  await page.mouse.down();
  await page.mouse.move(...b);
  await page.mouse.up();
}
await is("a painted stroke right after an undo misses no tile", "0 mp, 1 mf, 2 mf, 3 mf, 4 mp, 5 mf, 6 mf, 7 mf, 8 mf");
await undoInScore();
await is("stroke: one undo", still);
// The grid has caught up: the click on this tile below is on an empty one.
await until(async () => (await (await tile(5)).getAttribute("aria-pressed")) === "false");
await (await tile(0)).focus();
await page.keyboard.press("n");
for (let k = 0; k < 4; k++) await undoInScore();
await is("all undone", "");
// The sound left the kit with its first hit, which the grid shows once edits pause: a hit entered
// on its lane before that still goes to the sound (#890).
// Where the tile is, read at once: the lane gets its other key at any moment, in the same place.
const spot = await page.evaluate(() => {
  const own = [...document.querySelectorAll(".drumgrid-head")].find((h) => h.querySelector(".drumgrid-lane-name").textContent === "Ride");
  const r = document.querySelector(`.drumgrid-cell[data-lane="${own.dataset.lane}"][data-bar="0"][data-step="5"]`).getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
});
await page.mouse.click(...spot);
await is("a hit right after the undo goes to its sound", "5 mf");
await undoInScore();
await is("and is undone", "");
await until(async () => (await head("Ride").getAttribute("data-lane")).startsWith("m"));
await (await tile(0)).focus();
for (let k = 0; k < 7; k++) await page.keyboard.press("Shift+ArrowRight");
await (await tile(7)).focus();
await page.keyboard.press("f");
await page.locator(".drumgrid-menu").waitFor({ state: "visible" });
await page.keyboard.press("2");
await is("F, 2 fills every 2nd", steps(8, 2));
await page.keyboard.press("f");
await page.keyboard.press("1");
await is("F, 1 fills the rest", steps(8));

// ---- Shapes ----
await bar.locator('[data-shape="up"]').click();
await is("ramp up", "0 p, 1 mp, 2 mp, 3 mf, 4 mf, 5 f, 6 f, 7 ff");
await page.keyboard.press("d");
await page.keyboard.press("2");
await is("D, 2: ramp down", "0 ff, 1 f, 2 f, 3 mf, 4 mf, 5 mp, 6 mp, 7 p");
await bar.locator('[data-shape="beats"]').click();
await is("accents on the beats", "0 ff>, 1 f, 2 f, 3 mf, 4 f>, 5 mp, 6 mp, 7 p");
await undoInScore();
const before = await hitsOf(RIDE);
await bar.locator('[data-shape="vary"]').click();
check("variation changes some hits, adds none", await until(async () => (await hitsOf(RIDE)) !== before) && (await hitsOf(RIDE)).split(", ").length === 8, await hitsOf(RIDE));
await undoInScore();
await is("one undo takes it back", before);

// ---- Repeat, and Esc ----
await bar.locator("[data-repeat]").click();
check("repeat", await until(async () => (await hitsOf(RIDE)).split(", ").length === 16), await hitsOf(RIDE));
await undoInScore();
await is("one undo", before);
await (await tile(0)).focus();
await page.keyboard.press("Tab");
check("Tab goes from the tile into the bar", await bar.evaluate((e) => e.contains(document.activeElement)));
await page.keyboard.press("Escape");
check("Esc there ends the selection and goes back to the tile", (await bar.count()) === 0 && (await page.evaluate(() => document.activeElement.matches(".drumgrid-cell"))));
await page.keyboard.press("f");
check("F without a selection opens nothing", (await page.locator(".drumgrid-menu").count()) === 0);

// ---- The menus of F and D ----
const menu = page.locator(".drumgrid-menu");
const inGrid = () => page.evaluate(() => document.querySelector(".drumgrid").contains(document.activeElement));
await (await tile(0)).focus();
for (let k = 0; k < 3; k++) await page.keyboard.press("Shift+ArrowRight");
await page.keyboard.press("f");
await bar.locator('[data-fill="2"]').click();
check("a click in the bar closes the menu, the keys stay in the grid", (await menu.count()) === 0 && (await inGrid()));
await undoInScore();
await (await tile(0)).focus();
await page.keyboard.press("Shift+ArrowRight");
await page.keyboard.press("f");
await page.keyboard.press("Tab");
check("so does Tab", (await menu.count()) === 0 && (await inGrid()));
await page.keyboard.press("f");
const away = await scrollTo(1500);
await page.keyboard.press("Escape");
await page.waitForTimeout(200);
const after = { away, at: await scroller.evaluate((e) => e.scrollLeft), focus: await page.evaluate(() => document.activeElement?.className) };
check("closing a menu doesn't scroll the grid", away === 1500 && after.at === 1500 && (await inGrid()), after);
await scroller.evaluate((e) => { e.scrollLeft = 0; });
await page.keyboard.press("f");
await page.locator(".drumgrid-field select").evaluate((e) => { e.value = "8"; e.dispatchEvent(new Event("change", { bubbles: true })); });
check("a selection that goes takes its menu along", await until(async () => (await menu.count()) === 0 && (await bar.count()) === 0));
await page.locator(".drumgrid-field select").selectOption("16");
await page.waitForTimeout(300);
await (await tile(0)).focus();
await page.keyboard.press("Shift+ArrowRight");
check("the next selection has no menu open", (await bar.isVisible()) && (await menu.count()) === 0);
await page.keyboard.press("Escape");

// ---- The selection stays on its lanes ----
const covered = async () => {
  const s = await box(page.locator(".drumgrid-selection"));
  const heads = await page.locator(".drumgrid-head").evaluateAll((hs) => hs.map((h) => [h.querySelector(".drumgrid-lane-name").textContent, h.getBoundingClientRect().top + h.offsetHeight / 2]));
  return heads.filter(([, y]) => y > s.y && y < s.y + s.height).map(([name]) => name).join();
};
await cellOf(await head("Snare").getAttribute("data-lane"), 0, 4).focus();
await page.keyboard.press("Shift+ArrowRight");
check("the snare is selected", (await covered()) === "Snare", await covered());
const snareTop = (await box(head("Snare"))).y;
await page.locator(".drumgrid-group-toggle", { hasText: "Snare" }).focus();
await page.keyboard.press("Alt+ArrowUp");
check("its group moves", await until(async () => (await box(head("Snare"))).y < snareTop - 20));
check("the selection goes along", await until(async () => (await covered()) === "Snare"), await covered());
await undoInScore();
await until(async () => (await box(head("Snare"))).y === snareTop);
check("and back with undo", await until(async () => (await covered()) === "Snare"), await covered());
await page.locator(".drumgrid-cell").first().focus();
await page.keyboard.press("Escape");

// ---- Where the bar stands ----
await height(330);
await page.keyboard.press("Control+a");
await bar.waitFor({ state: "visible" });
check("no room beside the selection: a row under the grid", (await until(async () => (await place()) === "row")) && (await box(bar)).y >= (await box(scroller)).y + (await box(scroller)).height - 1);
await height(200);
check("a low panel: in place of the toolbar", (await until(async () => (await place()) === "top")) && !(await page.locator(".drumgrid-toolbar").isVisible()), await place());
check("compact: the level of mixed hits", (await bar.locator(".drumgrid-louder span").textContent()) === "mixed");
await bar.locator('button[data-menu="shape"]').click();
await page.locator('.drumgrid-menu [data-id="up"]').waitFor({ state: "visible" });
await bar.locator('button[data-menu="shape"]').click();
check("its button closes the menu again", (await page.locator(".drumgrid-menu").count()) === 0);
await bar.locator(".drumgrid-tool").click();
check("the x ends the selection, the toolbar is back", (await bar.count()) === 0 && (await page.locator(".drumgrid-toolbar").isVisible()));

// ---- A selection right after an edit stays when the song's update arrives ----
await (await tile(0)).focus();
for (const key of ["Enter", "Shift+ArrowRight", "Shift+ArrowRight"]) await page.keyboard.press(key);
await page.waitForTimeout(800);
check("a selection right after an edit stays", await bar.isVisible());
await page.keyboard.press("Escape");

// A narrow panel: the row under the grid doesn't hide what was just selected.
await page.setViewportSize({ width: 760, height: 600 });
await page.evaluate(() => window.taktloft.dock.show("drumgrid", true));
await page.waitForTimeout(700);
{
  await height(300);
  await page.waitForTimeout(300);
  await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
  const view = await box(scroller);
  const names = await page.locator(".drumgrid-head").evaluateAll((hs, bottom) => hs.filter((h) => h.getBoundingClientRect().bottom <= bottom).map((h) => h.dataset.lane), view.y + view.height - 12);
  const [a, b] = [await box(cellOf(names.at(-1), 0, 1)), await box(cellOf(names.at(-1), 0, 4))];
  await page.mouse.move(a.x + 8, a.y + 8);
  await page.mouse.down();
  await page.mouse.move(b.x + 8, b.y + 8, { steps: 4 });
  await page.mouse.up();
  const inView = async () => {
    const [s, v] = [await box(page.locator(".drumgrid-selection")), await box(scroller)];
    return (await place()) === "row" && s.y + s.height <= v.y + v.height + 1;
  };
  check("a row leaves the selection in view", await until(inView), { place: await place(), selection: await box(page.locator(".drumgrid-selection")), view: await box(scroller) });
  await page.keyboard.press("Escape");
}

for (let k = 0; k < 20 && (await hitsOf(RIDE)) !== ""; k++) await undoInScore();
await is("undo brings the song back", "");
await finish();
