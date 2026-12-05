// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// "Add lane" (issue #311, #338): the search, adding a sound's lane, the lane keeping its place
// when it has no hits, and hiding it again.
//
//   node scripts/drumgrid-addlane.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const {
  page, check, settle, laneNames, savedLanes, picker2, openPicker, finish,
} = await startDrumGrid();

check("no lanes saved with the demo's drums", (await savedLanes()) === null);
// Add lane: a sound of the General MIDI kit; it can be hidden again while it has no hits.
/** The sounds offered, without their General MIDI numbers. */
const picks = () => picker2.locator(".drumgrid-pick-name").allTextContents();
// Search: "tom" lists only toms; Enter adds the first and the list stays open for more.
await openPicker("tom");
const toms = await picks();
check("searching tom lists only toms", toms.length > 0 && toms.every((t) => /tom/i.test(t)), toms);
const lanesBefore = (await laneNames()).length;
await page.keyboard.press("ArrowDown");
await page.keyboard.press("Enter");
await page.waitForFunction((n) => document.querySelectorAll(".drumgrid-lane-name").length === n + 1, lanesBefore, { timeout: 5000 }).catch(() => {});
check("Enter adds the chosen tom's lane", (await laneNames()).length === lanesBefore + 1, await laneNames());
check("the picker stays open, without that tom", (await picker2.isVisible()) && (await picks()).length === toms.length - 1, await picks());
await openPicker("zzz");
check("no match says so", (await picker2.locator(".drumgrid-picks-none").count()) === 1);
await page.keyboard.press("Escape");
check("Escape closes it", !(await picker2.isVisible()));
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForFunction((n) => document.querySelectorAll(".drumgrid-lane-name").length === n, lanesBefore, { timeout: 5000 }).catch(() => {});
check("undo takes the added lane away", (await laneNames()).length === lanesBefore);
await openPicker("cowbell low");
check("Add lane shows the sound's General MIDI number", (await picker2.locator(".drumgrid-pick .drumgrid-lane-midi").first().textContent()) === "56");
await openPicker("56");
check("Add lane finds a sound by its number", (await picks()).includes("Cowbell low"), await picks());
await picker2.locator(".drumgrid-pick", { hasText: /^Cowbell low\d*$/ }).click();
await page.waitForTimeout(200);
check("Add lane shows the cowbell, without \"(hit)\"", (await laneNames()).includes("Cowbell low"), await laneNames());
check("the picker no longer offers it", !(await picks()).includes("Cowbell low"), await picks());
await page.keyboard.press("Escape");
await page.locator(".drumgrid-head", { hasText: "Cowbell low" }).hover();
await page.locator(".drumgrid-head", { hasText: "Cowbell low" }).locator(".drumgrid-hide").click();
await page.waitForFunction(() => ![...document.querySelectorAll(".drumgrid-lane-name")].some((e) => e.textContent === "Cowbell low"), null, { timeout: 5000 }).catch(() => {});
check("its x hides it again", !(await laneNames()).includes("Cowbell low"));
// The grid shows the saved lanes once the song answers: wait until it has settled.
await settle();
await page.waitForTimeout(300);

await finish();
