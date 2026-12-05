// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track choice and the kit (issues #311, #338): with a second drum track there is a
// drop-down that follows the cursor and moves the cursor when used (the script adds the track
// through the inspector API and undoes it again), a full kit's two kicks, and kits with duplicate
// pieces.
//
//   node scripts/drumgrid-tracks.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const {
  page, check, settle, drumTracks, goTo, picker, scroller, laneLabels, laneRules, finish,
} = await startDrumGrid();

// A second drum track.
await page.evaluate(() => window.taktloft.editorApi.set({ addTrack: { preset: "drums", name: "Percussion" } }));
await settle();
const both = await drumTracks();
check("a second drum track exists", both.length === 2, both);
await picker.waitFor({ timeout: 5000 });
const options = await picker.locator("option").allTextContents();
check("the drop-down lists both by name", options.length === 2 && options[1] === "Percussion", options);
check("with the cursor on a guitar it shows the first drum track", (await picker.inputValue()) === String(both[0]));
// Choosing the second moves the cursor there, in the same bar.
await goTo(0, 2);
await picker.selectOption(String(both[1]));
await page.waitForFunction((t) => window.taktloft.editorApi.cursorAt()?.track === t, both[1], { timeout: 5000 });
const at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("choosing a track moves the cursor to it in the current bar", at.track === both[1] && at.bar === 2, at);
await page.waitForFunction(() => document.querySelectorAll(".drumgrid-cell").length > 0);
check("the grid shows it", (await picker.inputValue()) === String(both[1]) && (await page.locator(".drumgrid-cell").count()) > 0);
// A full kit has two kick pieces (notes 35 and 36): the Kick lane takes the one with hits.
await page.evaluate(async (t) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  const kick35 = track.drumPieces.findIndex((p) => p.midi === 35);
  const g = await api.drumGrid({ track: track.id, firstBar: 0, bars: 1, step: [1, 16] });
  await api.setDrumHit({ track: track.id, bar: g.bars[0].id, step: [1, 16], index: 0, piece: kick35, hit: { dynamic: "mf", accent: false } });
}, both[1]);
await settle();
await scroller.evaluate((e) => (e.scrollLeft = 0));
await page.waitForFunction(() => document.querySelector('.drumgrid-cell[aria-pressed="true"]') !== null, null, { timeout: 5000 });
const kickLanes = await page.locator(".drumgrid-head").evaluateAll((hs) => hs.filter((h) => /kick/i.test(h.textContent)).map((h) => [h.textContent, h.dataset.lane]));
const kick35 = await page.evaluate(async (t) => (await window.taktloft.editorApi.inspectTrackBar(t, 0)).track.drumPieces.findIndex((p) => p.midi === 35), both[1]);
check("the Kick lane is the kick piece with hits, no second kick lane", kickLanes.length === 1 && kickLanes[0][1] === `p${kick35}`, kickLanes);
check("the Kick lane shows its note, 35", kickLanes[0]?.[0].includes("35"), kickLanes);
await laneRules("a full kit");
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await settle();
// The drop-down follows the cursor.
await goTo(both[0], 1);
await page.waitForFunction((v) => document.querySelector(".drumgrid select.drumgrid-track")?.value === v, String(both[0]), { timeout: 5000 });
check("moving the cursor to another drum track changes the drop-down", true);
await goTo(0, 1);
await page.waitForTimeout(300);
check("a guitar track leaves the choice as it was", (await picker.inputValue()) === String(both[0]));
// Back to one.
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await settle();
await page.waitForFunction(() => window.taktloft.app.state.song.tracks.filter((t) => t.instrument === 1).length === 1, null, { timeout: 5000 }).catch(() => {});
const left = await drumTracks();
check("undo removes the extra track and the drop-down goes", left.length === 1 && (await picker.count()) === 0, left);
// A kit with duplicate pieces (#338, point 2): Guitar Pro kits can have two pieces with one note
// and different names (a crash's hit and its choke, say), and two kicks (35 and 36). The grid's
// answer is changed to such a kit. Each piece with hits keeps its own lane; no two lanes show the
// same name and number, and "Add lane" offers no note that has a lane.
{
  await page.route("**/api/drums", async (route) => {
    const response = await route.fetch();
    const g = await response.json();
    const add = (piece, changes, step) => {
      const index = g.pieces.length;
      g.pieces.push({ ...piece, index, ...changes });
      if (step !== undefined) g.hits.push({ bar: 0, at: [step, 16], step, piece: index, voice: 0, dynamic: "mf", accent: false, note: "0:0" });
    };
    const crash = g.pieces.find((p) => p.midi === 49);
    const snare = g.pieces.find((p) => p.midi === 38);
    const kick = g.pieces.find((p) => p.midi === 35 || p.midi === 36);
    // The same note, another name, with a hit: a lane of its own.
    if (crash) add(crash, { name: "Crash medium (choke)" }, 6);
    // Twice the same note and the same name, with hits: the names would be the same.
    if (crash) add(crash, {}, 10);
    if (crash) add(crash, {}, 12);
    // The same note as the Snare lane, without hits: not offered.
    if (snare) add(snare, { name: "Snare (rim)" });
    // The other kick, with a hit, under the same name.
    if (kick) add(kick, { midi: kick.midi === 35 ? 36 : 35 }, 2);
    await route.fulfill({ response, json: g });
  });
  const steps = page.locator(".drumgrid-toolbar select:not(.drumgrid-track), .drumgrid select:not(.drumgrid-track)").first();
  await steps.selectOption("8");
  await steps.selectOption("16");
  await scroller.evaluate((e) => (e.scrollLeft = 0));
  await page.waitForTimeout(500);
  const labels = await laneLabels();
  const crashes = labels.filter((l) => l.endsWith("|49"));
  check("each crash piece with hits has a lane, under its own name", crashes.length === 4 && new Set(crashes).size === 4, crashes);
  const kicks = labels.filter((l) => /\|3[56]$/.test(l)).map((l) => l.split("|")[1]).sort();
  check("the two kicks have a lane each, told apart by their numbers", kicks.join() === "35,36", labels);
  await laneRules("a kit with duplicate pieces");
  await page.unroute("**/api/drums");
}

await finish();
