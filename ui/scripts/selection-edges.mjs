// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Selecting with the mouse like Guitar Pro (issue #196): the handles at the start and end of a
// selection can be dragged (of whole bars and of beats), a triple-click selects the whole track.
// Needs `tools/devserver` with the demo song.
//
//   node scripts/selection-edges.mjs [URL]
//
// Real mouse drags and clicks go through Chromium (Playwright).

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const context = await browser.newContext({ viewport: { width: 1500, height: 950 } });
const page = await context.newPage();
page.on("console", (msg) => msg.type() === "error" && console.log("console error:", msg.text()));
page.on("pageerror", (e) => console.log("page error:", e.message));
const withDemo = new URL(url);
withDemo.searchParams.set("demo", "");
await page.goto(withDemo.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

const settle = () => page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
const at = async (x, y) => {
  const box = await page.locator("#score").boundingBox();
  return [box.x + x, box.y + y];
};
const selected = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const s = v.selection;
    return s && { bars: v.selectedBars(), tracks: v.selectedTrackBars()?.tracks, wholeBars: s.wholeBars, notes: s.notes, staves: s.staves };
  });

/** The canvas place (CSS pixels) of a column's `local` x on the middle of a model staff's notation staff. */
const place = (column, local, staff = 0) =>
  page.evaluate(
    ([column, local, staff]) => {
      const v = window.taktloft.view;
      const model = v.system.modelStaves[staff];
      const drawn = v.columnStaves(column)[model.standard >= 0 ? model.standard : model.tab];
      return { x: (v.columnX(column) + local - v.x) * v.scale, y: (v.columnY(column) + drawn.top + ((drawn.lines - 1) / 2) * drawn.lineSpacing - v.y) * v.scale };
    },
    [column, local, staff],
  );
/** The x (canvas CSS pixels) of an edge of the selection, and the y of the middle of its staves. */
const edgeSpot = (edge) =>
  page.evaluate((edge) => {
    const v = window.taktloft.view;
    const s = v.selection;
    const [a, b] = [s.anchor, s.focus];
    const first = a.column <= b.column ? a : b;
    const last = a.column <= b.column ? b : a;
    const model = v.system.modelStaves[s.staves[0]];
    const drawn = v.system.staves[model.standard >= 0 ? model.standard : model.tab];
    const y = (drawn.top + ((drawn.lines - 1) / 2) * drawn.lineSpacing - v.y) * v.scale;
    return { column: edge === "start" ? first.column : last.column, y };
  }, edge);
const barEdge = (column, end) =>
  page.evaluate(([column, end]) => {
    const v = window.taktloft.view;
    const x = end ? v.offsets[column + 1] : v.offsets[column];
    return (x - v.x) * v.scale;
  }, [column, end]);

await page.evaluate(() => window.taktloft.view.scrollTo(-2, 0));
await settle();
const [firstVisible, lastVisible] = await page.evaluate(() => window.taktloft.view.visibleColumns());
const from = firstVisible + 1;
check("six bars are in view", lastVisible - firstVisible >= 5, { firstVisible, lastVisible });

// ---- Whole bars: drag the end edge, then the start edge --------------------------------------------
await page.evaluate(([a, b]) => window.taktloft.view.selectTrackBars(a, b, 1, 1), [from, from]);
await settle();
let spot = await edgeSpot("end");
let x = await barEdge(from, true);
await page.mouse.move(...(await at(x - 2, spot.y)));
check("the pointer over the end edge of the selection is a resize pointer", (await page.locator("#score").evaluate((c) => c.style.cursor)) === "ew-resize");
await page.mouse.down();
const target = await place(from + 2, 6, 1);
await page.mouse.move(...(await at(target.x, spot.y)), { steps: 8 });
await page.mouse.up();
await settle();
let now = await selected();
check("dragging the end edge extends the selection to the bar under the pointer, on the same track", now?.bars?.[0] === from && now.bars[1] === from + 2 && now.tracks?.join() === "1,1" && now.wholeBars, now);

await page.mouse.move(...(await at(1400, 5)));
spot = await edgeSpot("start");
x = await barEdge(from, false);
await page.mouse.move(...(await at(x + 2, spot.y)));
check("the pointer over the start edge is a resize pointer", (await page.locator("#score").evaluate((c) => c.style.cursor)) === "ew-resize");
await page.mouse.down();
const back = await place(from - 1, 6, 1);
await page.mouse.move(...(await at(back.x, spot.y)), { steps: 8 });
await page.mouse.up();
await settle();
now = await selected();
check("dragging the start edge to the left extends the selection to the bar before", now?.bars?.[0] === from - 1 && now.bars[1] === from + 2, now);

// Past the other edge: the two swap.
spot = await edgeSpot("start");
x = await barEdge(from - 1, false);
await page.mouse.move(...(await at(x + 2, spot.y)));
await page.mouse.down();
const beyond = await place(from + 4, 6, 1);
await page.mouse.move(...(await at(beyond.x, spot.y)), { steps: 10 });
await page.mouse.up();
await settle();
now = await selected();
check("dragging the start edge past the end gives a selection from the old end to the pointer", now?.bars?.[0] === from + 2 && now.bars[1] === from + 4, now);

// A click away from the edges still clears the selection and moves the cursor.
const away = await place(from, 6, 1);
await page.mouse.click(...(await at(away.x, away.y)));
await settle();
check("a plain click away from the edges clears the selection", (await selected()) === null);

// ---- Beats: drag the end edge of a rubber-band selection ----------------------------------------------
const beats = await page.evaluate((column) => {
  const v = window.taktloft.view;
  return v.columns.get(column).beats.filter((b) => b.staff === 0 && b.voice === 0).sort((a, b) => a.x - b.x).map((b) => b.x);
}, from);
check("the test bar has at least three beats on the first staff", beats.length >= 3, beats);
await page.evaluate(([column]) => {
  const v = window.taktloft.view;
  const c = v.columns.get(column);
  const list = c.beats.filter((b) => b.staff === 0 && b.voice === 0).sort((a, b) => a.x - b.x);
  const pos = (b) => ({ column, bar: c.bars[b.bar].id, beat: b.id });
  v.selectRange(pos(list[0]), pos(list[1]), [0, 0]);
}, [from]);
await settle();
const beatEnd = await page.evaluate((column) => {
  const v = window.taktloft.view;
  const list = v.columns.get(column).beats.filter((b) => b.staff === 0 && b.voice === 0).sort((a, b) => a.x - b.x);
  return { x: (v.columnX(column) + list[1].x1 - v.x) * v.scale, count: list.length };
}, from);
spot = await edgeSpot("end");
await page.mouse.move(...(await at(beatEnd.x - 1, spot.y)));
await page.mouse.down();
const third = await place(from, beats[2], 0);
await page.mouse.move(...(await at(third.x, spot.y)), { steps: 6 });
await page.mouse.up();
await settle();
const reach = await page.evaluate(() => {
  const s = window.taktloft.view.selection;
  const c = window.taktloft.view.columns.get(s.focus.column);
  const beat = c.beats.find((b) => b.staff === 0 && JSON.stringify(b.id) === JSON.stringify(s.focus.beat));
  return { wholeBars: s.wholeBars, x: beat?.x };
});
check("dragging the end edge of a beat selection extends it to the beat under the pointer", !reach.wholeBars && Math.abs(reach.x - beats[2]) < 0.01, { reach, beats });
await page.keyboard.press("Escape");

// ---- Triple-click selects the whole track -----------------------------------------------------------
const spotBeat = await place(from + 1, beats[1], 2);
await page.mouse.click(...(await at(spotBeat.x, spotBeat.y)), { clickCount: 1 });
await page.mouse.click(...(await at(spotBeat.x, spotBeat.y)), { clickCount: 2 });
now = await selected();
check("the double-click selects the bar on the third track", now?.bars?.[0] === from + 1 && now.bars[1] === from + 1 && now.tracks?.join() === "2,2", now);
await page.mouse.click(...(await at(spotBeat.x, spotBeat.y)), { clickCount: 3 });
await settle();
const bars = await page.evaluate(() => window.taktloft.view.system.masterBars.length);
now = await selected();
check("the triple-click selects every bar of that track", now?.bars?.[0] === 0 && now.bars[1] === bars - 1 && now.tracks?.join() === "2,2" && now.wholeBars, { now, bars });
await page.keyboard.press("Escape");
check("Escape clears it", (await selected()) === null);

const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed}/${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);
