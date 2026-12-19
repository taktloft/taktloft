// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The groups (issue #338): colours, collapsing by click and keys, the collapsed band's marks,
// moving groups and lanes (lanes only within their group), hiding lanes, and the setup saved in
// the song with undo.
//
//   node scripts/drumgrid-groups.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const {
  page, check, drum, laneNames, standard, scroller, savedLanes, picker2, openPicker, head,
  cellOf, undoInScore, until, box, finish,
} = await startDrumGrid();

// ---- Groups (issue #338, point 4) ----
const groupIds = () => page.locator(".drumgrid-group").evaluateAll((els) => els.map((e) => e.dataset.group));
const toggle = (g) => page.locator(`.drumgrid-group[data-group="${g}"] .drumgrid-group-toggle`);
const expanded = async (g) => (await toggle(g).getAttribute("aria-expanded")) === "true";
const savedSetup = () => page.evaluate(async (t) => {
  const track = (await window.taktloft.editorApi.inspectTrackBar(t, 0)).track;
  const g = await window.taktloft.editorApi.drumGrid({ track: track.id, firstBar: 0, bars: 1, step: [1, 16] });
  return { lanes: g.lanes, collapsed: g.collapsed };
}, drum);
check("the groups stand in the order of a drum set", (await groupIds()).join() === "crash,ride,hiHat,toms,snare,kick", await groupIds());
check("every lane is indented under its group's header", await page.evaluate(() => [...document.querySelectorAll(".drumgrid-head")].every((h) => h.closest(".drumgrid-group"))));
{
  const colours = await page.locator(".drumgrid-group-head").evaluateAll((hs) => hs.map((h) => getComputedStyle(h).backgroundColor));
  check("every group has its own colour", new Set(colours).size === colours.length, colours);
  const hits = await page.evaluate(() =>
    ["hiHat", "kick"].map((g) => {
      const lane = document.querySelector(`.drumgrid-group[data-group="${g}"] .drumgrid-head`).dataset.lane;
      const cell = document.querySelector(`.drumgrid-cell[data-lane="${lane}"][aria-pressed="true"]`);
      return cell ? getComputedStyle(cell, "::before").backgroundColor : null;
    }),
  );
  check("hits take their group's colour", hits[0] && hits[1] && hits[0] !== hits[1], hits);
  const tiles = await page.evaluate(() =>
    ["hiHat", "kick"].map((g) => {
      const lane = document.querySelector(`.drumgrid-group[data-group="${g}"] .drumgrid-head`).dataset.lane;
      return getComputedStyle(document.querySelector(`.drumgrid-cell[data-lane="${lane}"][aria-pressed="false"][data-offbeat="false"]`), "::before").backgroundColor;
    }),
  );
  check("the tiles stay neutral", tiles[0] === tiles[1], tiles);
  const band = await page.locator('.drumgrid-band[data-group="snare"] .drumgrid-band-name').first().textContent();
  check("an expanded group's band carries its name", band === "Snare", band);
}
// Collapse by a click: the lanes go, the band shows a mark at every step with a hit.
const hatLanes = await page.locator('.drumgrid-group[data-group="hiHat"] .drumgrid-head').evaluateAll((hs) => hs.map((h) => h.dataset.lane));
const hatSteps = await page.evaluate((lanes) => [...new Set(lanes.flatMap((l) => [...document.querySelectorAll(`.drumgrid-cell[data-lane="${l}"][data-bar="0"][aria-pressed="true"]`)].map((c) => c.dataset.step)))].sort().join(), hatLanes);
await toggle("hiHat").click();
await page.waitForFunction(() => document.querySelector('.drumgrid-group[data-group="hiHat"] .drumgrid-group-toggle')?.getAttribute("aria-expanded") === "false", null, { timeout: 5000 }).catch(() => {});
check("a click on the header collapses the group", !(await expanded("hiHat")) && (await page.locator('.drumgrid-group[data-group="hiHat"] .drumgrid-head').count()) === 0);
check("a collapsed header shows how many lanes it has", (await page.locator('.drumgrid-group[data-group="hiHat"] .drumgrid-group-count').textContent()) === String(hatLanes.length));
await page.waitForTimeout(300);
const markSteps = await page.locator('.drumgrid-band[data-group="hiHat"] .drumgrid-mark[data-bar="0"]').evaluateAll((ms) => ms.map((m) => m.dataset.step).sort().join());
check("its band marks every step where its sounds have a hit", markSteps !== "" && markSteps === hatSteps, { markSteps, hatSteps });
check("the marks are no tiles: nothing to click", (await page.locator(`.drumgrid-cell[data-lane="${hatLanes[0]}"]`).count()) === 0);
check("the collapsed state is saved in the song", (await savedSetup()).collapsed.join() === "hiHat", await savedSetup());
// The arrows in the grid skip the collapsed group.
{
  const rideLane = await page.locator('.drumgrid-group[data-group="ride"] .drumgrid-head').last().getAttribute("data-lane");
  const tomLane = await page.locator('.drumgrid-group[data-group="toms"] .drumgrid-head').first().getAttribute("data-lane");
  await cellOf(rideLane, 0, 2).focus();
  await page.keyboard.press("ArrowDown");
  const lane = await page.evaluate(() => document.activeElement?.dataset.lane);
  check("Down from the ride goes past the collapsed hi-hat to the toms", lane === tomLane, { lane, tomLane });
  await page.keyboard.press("Escape");
}
await undoInScore();
check("undo expands it again (one step)", await until(async () => (await expanded("hiHat")) && (await savedSetup()).collapsed.length === 0), await savedSetup());
// The keyboard on the focused header: Enter toggles, Left collapses, Right expands. (Space plays
// everywhere, #112.)
await toggle("snare").focus();
await page.keyboard.press("Enter");
await page.waitForFunction(() => document.querySelector('.drumgrid-group[data-group="snare"] .drumgrid-group-toggle')?.getAttribute("aria-expanded") === "false", null, { timeout: 5000 }).catch(() => {});
check("Enter on the focused header collapses it", !(await expanded("snare")));
await toggle("snare").focus();
await page.keyboard.press("Enter");
await page.waitForFunction(() => document.querySelector('.drumgrid-group[data-group="snare"] .drumgrid-group-toggle')?.getAttribute("aria-expanded") === "true", null, { timeout: 5000 }).catch(() => {});
check("Enter again expands it", await expanded("snare"));
await toggle("snare").focus();
await page.keyboard.press("ArrowLeft");
await page.waitForFunction(() => document.querySelector('.drumgrid-group[data-group="snare"] .drumgrid-group-toggle')?.getAttribute("aria-expanded") === "false", null, { timeout: 5000 }).catch(() => {});
check("Left collapses it", !(await expanded("snare")));
await toggle("snare").focus();
await page.keyboard.press("ArrowRight");
await page.waitForFunction(() => document.querySelector('.drumgrid-group[data-group="snare"] .drumgrid-group-toggle')?.getAttribute("aria-expanded") === "true", null, { timeout: 5000 }).catch(() => {});
check("Right expands it", await expanded("snare"));
await toggle("snare").focus();
await page.keyboard.press("ArrowRight");
check("Right on an expanded header goes to its first lane", await page.evaluate(() => document.activeElement?.closest(".drumgrid-head")?.closest(".drumgrid-group")?.dataset.group === "snare"));
// Collapse all and expand all.
await page.locator(".drumgrid-tool").first().click();
// The grid shows it once it has the engine's answer: wait for both, the song and the lanes.
check("Collapse all collapses every group", await until(async () => (await savedSetup()).collapsed.length === 6 && (await page.locator(".drumgrid-head").count()) === 0), { saved: await savedSetup(), lanes: await page.locator(".drumgrid-head").count() });
await page.locator(".drumgrid-tool").nth(1).click();
check("Expand all expands them again", await until(async () => (await page.locator(".drumgrid-head").count()) === standard.length), await page.locator(".drumgrid-head").count());
// "Add lane" into a collapsed group: it shows the group.
await toggle("toms").click();
await page.waitForFunction(() => document.querySelector('.drumgrid-group[data-group="toms"] .drumgrid-group-toggle')?.getAttribute("aria-expanded") === "false", null, { timeout: 5000 }).catch(() => {});
await openPicker("45");
check("Add lane lists its sounds under their groups' names", (await picker2.locator(".drumgrid-picks-title").allTextContents()).includes("Toms"), await picker2.locator(".drumgrid-picks-title").allTextContents());
await page.keyboard.press("Enter");
await page.keyboard.press("Escape");
await page.waitForFunction(() => [...document.querySelectorAll('.drumgrid-group[data-group="toms"] .drumgrid-lane-midi')].some((e) => e.textContent === "45"), null, { timeout: 5000 }).catch(() => {});
{
  const tomNumbers = await page.locator('.drumgrid-group[data-group="toms"] .drumgrid-lane-midi').allTextContents();
  check("a sound added into a collapsed group expands it and stands in it", (await expanded("toms")) && tomNumbers.includes("45"), tomNumbers);
}
await undoInScore();
check("undo takes the lane away and collapses the group again", await until(async () => !(await expanded("toms"))));
await undoInScore();
check("and one more undo expands it", await until(() => expanded("toms")));
// Reordering groups: drag the Kick header above the Snare header; saved in the song (one undo step).
const groupHead = (g) => page.locator(`.drumgrid-group[data-group="${g}"] .drumgrid-group-head`);
{
  await scroller.evaluate((e) => (e.scrollTop = e.scrollHeight));
  await page.waitForTimeout(150);
  const kick = await box(groupHead("kick"));
  const snare = await box(groupHead("snare"));
  await page.mouse.move(kick.x + 40, kick.y + kick.height / 2);
  await page.mouse.down();
  await page.mouse.move(kick.x + 40, snare.y + 4, { steps: 5 });
  check("while dragging a group, a line shows where it goes", (await page.locator(".drumgrid-drop-line").count()) === 1);
  check("and the group fades", (await page.locator(".drumgrid-group-head.dragging").count()) === 1);
  await page.mouse.up();
  await page.waitForFunction(() => [...document.querySelectorAll(".drumgrid-group")].slice(-2).map((e) => e.dataset.group).join() === "kick,snare", null, { timeout: 5000 }).catch(() => {});
  check("dragging Kick above Snare moves the group", (await groupIds()).slice(-2).join() === "kick,snare", await groupIds());
  check("not a click: it stays expanded", await expanded("kick"));
}
const saved = await savedLanes();
check("the order is saved with the track", Array.isArray(saved) && saved.length === 10, saved);
await toggle("kick").focus();
await page.keyboard.press("Alt+ArrowDown");
await page.waitForFunction(() => [...document.querySelectorAll(".drumgrid-group")].slice(-2).map((e) => e.dataset.group).join() === "snare,kick", null, { timeout: 5000 }).catch(() => {});
check("Alt+Down on the focused header moves the group back down", (await groupIds()).slice(-2).join() === "snare,kick", await groupIds());
await undoInScore();
check("undo takes that move back", await until(async () => (await groupIds()).slice(-2).join() === "kick,snare"), await groupIds());
await undoInScore();
check("and one more the drag", await until(async () => (await groupIds()).slice(-2).join() === "snare,kick"), await groupIds());
// Lanes move only within their group.
{
  const crashNames = () => page.locator('.drumgrid-group[data-group="crash"] .drumgrid-lane-name').allTextContents();
  await scroller.evaluate((e) => (e.scrollTop = 0));
  await page.waitForTimeout(150);
  const c1 = await box(head("Crash 1"));
  const ride = await box(head("Ride"));
  await page.mouse.move(c1.x + 40, c1.y + c1.height / 2);
  await page.mouse.down();
  await page.mouse.move(c1.x + 40, ride.y + ride.height / 2, { steps: 6 });
  check("a lane dragged over another group says it can't go there", (await page.locator(".drumgrid-blocked").count()) === 1 && (await page.locator(".drumgrid-drop-line").count()) === 0);
  await page.mouse.up();
  await page.waitForTimeout(400);
  check("and stays in its group", (await crashNames()).join() === "Crash 1,Crash 2", await crashNames());
  const c2 = await box(head("Crash 2"));
  await page.mouse.move(c2.x + 40, c2.y + c2.height / 2);
  await page.mouse.down();
  await page.mouse.move(c2.x + 40, c1.y + 3, { steps: 6 });
  check("within its group a line shows where it goes", (await page.locator(".drumgrid-drop-line").count()) === 1);
  await page.mouse.up();
  await page.waitForFunction(() => [...document.querySelectorAll('.drumgrid-group[data-group="crash"] .drumgrid-lane-name')].map((e) => e.textContent).join() === "Crash 2,Crash 1", null, { timeout: 5000 }).catch(() => {});
  check("a lane moves within its group", (await crashNames()).join() === "Crash 2,Crash 1", await crashNames());
  await head("Crash 2").locator(".drumgrid-lane-name").focus();
  await page.keyboard.press("Alt+ArrowUp");
  await page.waitForTimeout(400);
  check("Alt+Up stops at the group's edge", (await crashNames()).join() === "Crash 2,Crash 1" && (await groupIds())[0] === "crash", await crashNames());
  await head("Crash 1").locator(".drumgrid-lane-name").focus();
  await page.keyboard.press("Alt+ArrowDown");
  await page.waitForTimeout(400);
  check("Alt+Down stops at the group's edge", (await crashNames()).join() === "Crash 2,Crash 1" && (await groupIds())[1] === "ride", await groupIds());
  await page.keyboard.press("Alt+ArrowUp");
  await page.waitForFunction(() => [...document.querySelectorAll('.drumgrid-group[data-group="crash"] .drumgrid-lane-name')].map((e) => e.textContent).join() === "Crash 1,Crash 2", null, { timeout: 5000 }).catch(() => {});
  check("Alt+Up moves a lane up within its group", (await crashNames()).join() === "Crash 1,Crash 2", await crashNames());
  await undoInScore();
  check("one undo step per move", await until(async () => (await crashNames()).join() === "Crash 2,Crash 1"), await crashNames());
}
// Any lane without hits can be hidden now; Undo brings it back.
await head("Ride bell").hover();
await head("Ride bell").locator(".drumgrid-hide").click();
await page.waitForFunction(() => ![...document.querySelectorAll(".drumgrid-lane-name")].some((e) => e.textContent === "Ride bell"), null, { timeout: 5000 });
check("a standard lane without hits can be hidden", true);
check("a lane with hits has no x", (await head("Hi-hat").locator(".drumgrid-hide").count()) === 0);
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForFunction(() => [...document.querySelectorAll(".drumgrid-lane-name")].some((e) => e.textContent === "Ride bell"), null, { timeout: 5000 });
check("undo shows it again", true);
// Standard lanes: back to the default, nothing saved.
await openPicker("standard");
await picker2.locator(".drumgrid-pick", { hasText: "Standard lanes" }).click();
await page.waitForTimeout(400);
check("Standard lanes takes the saved order away", (await savedLanes()) === null && (await laneNames()).join() === standard.join(), await laneNames());

await finish();
