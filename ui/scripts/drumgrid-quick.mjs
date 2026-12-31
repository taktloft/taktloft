// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Drum grid edits that follow each other faster than the engine answers, and an edit right after an
// undo that brings a bar back (#901).
//   node scripts/drumgrid-quick.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const { page, check, drum, goTo, head, cellOf, undoInScore, until, scroller, settle, finish } = await startDrumGrid();
await page.evaluate(() => window.taktloft.dock.api.getPanel("drumgrid").group.api.setSize({ height: 560 }));
await page.locator(".drumgrid-field select").selectOption("16");
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
await page.waitForTimeout(300);

/** How long the engine's answers take: to a write, and to a reading of the grid. */
const late = { write: 0, read: 0 };
await page.route((u) => u.pathname.includes("/api/drums"), async (route) => {
  const ms = new URL(route.request().url()).pathname.endsWith("/api/drums") ? late.read : late.write;
  if (ms > 0) await new Promise((done) => setTimeout(done, ms));
  await route.continue().catch(() => {});
});
/** The ride's hits in the first bar, and each of the first bars' ID and beats, as the engine has them. */
const song = () => page.evaluate(async (t) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  const grid = await api.drumGrid({ track: track.id, firstBar: 0, bars: 3, step: [1, 16] });
  const ride = grid.hits.filter((h) => h.bar === 0 && grid.pieces[h.piece].midi === 51).map((h) => (h.at[0] / h.at[1]) * 16);
  return { ride: ride.sort((a, b) => a - b).join(" "), bars: grid.bars.map((b) => b.id), beats: grid.bars.map((b) => String(b.division)),
    hits: grid.bars.map((_, k) => grid.hits.filter((h) => h.bar === k).length) };
}, drum);
const tile = async (step) => cellOf(await head("Ride").getAttribute("data-lane"), 0, step);
const shown = async () => page.evaluate((lane) => [...document.querySelectorAll(`.drumgrid-cell[data-lane="${lane}"][data-bar="0"]`)]
  .flatMap((c) => (c.getAttribute("aria-pressed") === "true" ? [c.dataset.step] : [])).join(" "), await head("Ride").getAttribute("data-lane"));
const ride = async (name, want) => {
  await settle();
  const is = (await song()).ride;
  check(name, is === want, { want, is });
};

// ---- A second edit while the first is on its way ----
late.write = 800;
await (await tile(2)).click();
await (await tile(4)).click();
check("a second hit shows at once while the first is written", (await shown()) === "2 4", await shown());
await ride("both are in the song", "2 4");
check("the grid shows them", await until(async () => (await shown()) === "2 4"), await shown());

// ---- A paste takes what was copied when it was asked for ----
await (await tile(2)).focus();
await page.keyboard.press("Control+c");
await settle();
await (await tile(6)).click();
await (await tile(8)).focus();
await page.keyboard.press("Control+v");
await (await tile(1)).focus();
await page.keyboard.press("Control+c");
await ride("a copy after the paste doesn't change it", "2 4 6 8");
late.write = 0;
await until(async () => (await shown()) === "2 4 6 8");
for (const want of ["2 4 6", "2 4", "2", ""]) {
  await undoInScore();
  await ride(`one undo each: ${want || "none"}`, want);
}
await until(async () => (await shown()) === "");

// ---- After an undo that brings a bar back ----
const before = await song();
for (const [name, run] of [
  ["T", () => page.keyboard.press("t")],
  ["a click", async () => (await tile(1)).click()],
]) {
  await goTo(drum, 0);
  await page.evaluate(() => window.taktloft.view.canvas.focus());
  await page.keyboard.press("Control+Delete");
  await settle();
  check(`${name}: the first bar is deleted`, (await song()).bars[0] === before.bars[1]);
  await page.waitForTimeout(600);
  await (await tile(2)).evaluate((e) => e.focus({ preventScroll: true }));
  late.read = 500;
  await page.evaluate(() => window.taktloft.view.canvas.focus());
  await page.keyboard.press("Control+z");
  await (await tile(2)).evaluate((e) => e.focus({ preventScroll: true }));
  await run();
  await settle();
  const now = await song();
  late.read = 0;
  check(`${name}: the bar is back as it was`, now.bars[0] === before.bars[0] && now.beats[0] === before.beats[0] && now.ride === before.ride, now);
  check(`${name}: the bar it was made in has it`, now.beats[1] !== before.beats[1] || now.hits[1] === before.hits[1] + 1, now);
  await page.waitForTimeout(700);
  await undoInScore();
  check(`${name}: one undo`, JSON.stringify(await song()) === JSON.stringify(before));
}
await finish();
