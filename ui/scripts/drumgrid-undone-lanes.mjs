// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Every edit of the drum grid's lanes goes by the lanes the song has, not by those shown (#904).
// After an undo the grid shows the old lanes for a moment: each edit is made in that moment and
// once more when the grid has caught up, and both must give the same lanes, as one undo step.
//   node scripts/drumgrid-undone-lanes.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const { page, check, drum, head, undoInScore, until, box, settle, picker2, openPicker, finish } = await startDrumGrid();
await page.evaluate(() => window.taktloft.dock.api.getPanel("drumgrid").group.api.setSize({ height: 700 }));

let late = 0;
await page.route((u) => u.pathname.endsWith("/api/drums"), async (route) => {
  if (late > 0) await new Promise((done) => setTimeout(done, late));
  await route.continue().catch(() => {});
});
/** The lanes as the song has them, by their MIDI numbers, and the groups collapsed. */
const song = async () => {
  await settle();
  return page.evaluate(async (t) => {
    const api = window.taktloft.editorApi;
    const g = await api.drumGrid({ track: (await api.inspectTrackBar(t, 0)).track.id, firstBar: 0, bars: 1, step: [1, 16] });
    const midi = (l) => ("piece" in l ? g.pieces[l.piece]?.midi : l.midi);
    return `${g.lanes?.map(midi).join(" ") ?? "standard"} | ${[...g.collapsed].sort().join(" ")} | ${g.pieces.length} pieces`;
  }, drum);
};
/** The lanes and groups shown. */
const shown = () => page.evaluate(() => [...document.querySelectorAll(".drumgrid-group")].map((g) =>
  `${g.dataset.group}: ${[...g.querySelectorAll(".drumgrid-lane-midi")].map((e) => e.textContent).join(" ")}`).join(", "));
const setLanes = (midis, collapsed) => page.evaluate(async ([t, list, folded]) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track.id;
  const g = await api.drumGrid({ track, firstBar: 0, bars: 1, step: [1, 16] });
  const lane = (midi) => { const p = g.pieces.find((x) => x.midi === midi); return p ? { piece: p.index } : { midi }; };
  await api.set({ track: { track, drumLanes: list.map(lane), drumCollapsed: folded } });
}, [drum, midis, collapsed]);
const group = (id) => page.locator(`.drumgrid-group[data-group="${id}"]`);
const toggle = (id) => group(id).locator(".drumgrid-group-toggle");
const key = (locator, ...keys) => async () => {
  await locator.focus();
  for (const k of keys) await page.keyboard.press(k);
};
async function dragTo(from, to, below) {
  const [a, b] = [await box(from), await box(to)];
  await page.mouse.move(a.x + 40, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(a.x + 40, a.y + a.height / 2 + 8);
  await page.mouse.move(a.x + 40, b.y + (below ? b.height - 2 : 2));
  await page.mouse.up();
}

// The lanes all this starts from: saved ones, with the snare's group collapsed.
await setLanes([49, 57, 51, 53, 42, 48, 47, 41, 38, 36], ["snare"]);
const base = await song();
await until(async () => (await group("snare").locator(".drumgrid-head").count()) === 0);
const baseShown = await shown();

const EDITS = {
  "folding a group": () => toggle("hiHat").click(),
  "Enter on a group": key(toggle("snare"), "Enter"),
  "folding two groups": [async () => { await toggle("crash").click(); await toggle("ride").click(); }, 2],
  "collapsing all": () => page.locator(".drumgrid-tool").first().click(),
  "expanding all": () => page.locator(".drumgrid-tool").nth(1).click(),
  "a lane down by a key": key(head("High tom").locator(".drumgrid-lane-name"), "Alt+ArrowDown"),
  "a group up by a key": key(toggle("ride"), "Alt+ArrowUp"),
  "dragging a lane": () => dragTo(head("Floor tom").locator(".drumgrid-lane-name"), head("High tom"), false),
  "dragging a group": () => dragTo(group("ride").locator(".drumgrid-group-head"), group("crash").locator(".drumgrid-group-head"), false),
  "hiding a lane": async () => { await head("Crash 2").hover(); await head("Crash 2").getByRole("button", { name: /remove|hide/i }).click(); },
  "adding a lane": async () => { await openPicker("54"); await page.keyboard.press("Enter"); await page.keyboard.press("Escape"); },
};
/** What is done and undone before: other lanes in another order, other groups collapsed; and a hit
 * on a sound the kit lacks, which adds a piece to it. */
const BEFORE = {
  "other lanes": () => setLanes([57, 49, 53, 51, 47, 48, 41, 42, 38, 36, 56], ["kick"]),
  "a new piece": () => page.evaluate(async (t) => {
    const api = window.taktloft.editorApi;
    const track = (await api.inspectTrackBar(t, 0)).track.id;
    const g = await api.drumGrid({ track, firstBar: 0, bars: 1, step: [1, 16] });
    await api.editSong(async (write) => {
      await write({ track, revision: g.revision, bar: g.bars[0].id, step: [1, 16], index: 1, piece: 0, midi: null, addPiece: 55, hit: { dynamic: "f" } });
    });
  }, drum),
};
async function run([edit, undos], before, atOnce) {
  await BEFORE[before]();
  await settle();
  await until(async () => (await shown()) !== baseShown);
  await page.waitForTimeout(200);
  const old = await shown();
  late = atOnce ? 300 : 0;
  await undoInScore();
  if (!atOnce) await until(async () => (await shown()) === baseShown);
  else if ((await shown()) !== old) check("the grid is behind", false);
  await edit();
  const after = await song();
  late = 0;
  let back = after;
  for (let k = 0; k < undos && back !== base; k++) {
    await undoInScore();
    back = await song();
  }
  check("one undo takes it back", back === base, back);
  await until(async () => (await shown()) === baseShown);
  await page.waitForTimeout(250);
  return after;
}
const only = process.argv.find((a) => a.startsWith("--only="))?.slice(7);
for (const [name, what] of Object.entries(EDITS)) {
  if (only && !name.includes(only)) continue;
  const edit = Array.isArray(what) ? what : [what, 1];
  const want = await run(edit, "other lanes", false);
  check(`${name} changes something`, want !== base);
  for (const before of Object.keys(BEFORE)) {
    const is = await run(edit, before, true);
    check(`${name} right after undoing ${before}`, is === want, { want, is });
  }
  if (process.env.SHOW) console.log("     ", want);
}
if (await picker2.isVisible()) await page.keyboard.press("Escape");
await undoInScore();
await finish();
