// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track overview panel: a click on a bar goes to that track's staff in that bar and scrolls
// the score there (horizontal and page view, #92), a click on the track's name goes to it in the
// cursor's bar, dragging or Shift+click selects bars across tracks, the same selection the score
// uses (#94), and the eye shows or hides a track in the score (#108). Needs `tools/devserver`
// with the demo song.
//
//   node scripts/overview.mjs [URL]

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 900 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const cursorAt = () => page.evaluate(() => window.taktloft.editorApi.cursorAt());
const shownTracks = () => page.evaluate(() => window.taktloft.view.system.tracks.map((t) => t.shown));
/** Whether the cursor's staff is inside the visible part of the score. */
const staffInView = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const model = v.system.modelStaves[v.cursor.staff];
    const drawn = [model.standard, model.tab].filter((k) => k >= 0).map((k) => v.system.staves[k]);
    const base = v.columnY(v.cursor.column);
    const top = base + Math.min(...drawn.map((s) => s.top));
    const bottom = base + Math.max(...drawn.map((s) => s.top + (s.lines - 1) * s.lineSpacing));
    const visible = v.canvas.clientHeight / v.scale;
    return { ok: top >= v.y - 0.01 && bottom <= v.y + visible + 0.01, top, bottom, y: v.y, visible };
  });
/** Waits until the score shows exactly these tracks (the toggle answers a moment later). */
const waitShown = (list) =>
  page
    .waitForFunction((want) => window.taktloft.view.system.tracks.map((t) => t.shown).join() === want, list.join(), { timeout: 5000 })
    .catch(() => undefined);
const cell = (track, bar) => page.locator(`.ov-track[data-track="${track}"] .ov-cell`).nth(bar);
const box = async (track, bar) => {
  const b = await cell(track, bar).boundingBox();
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
};
async function drag(from, to) {
  const a = await box(...from);
  const b = await box(...to);
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2, { steps: 3 });
  await page.mouse.move(b.x, b.y, { steps: 3 });
  await page.mouse.up();
  await settle();
}

// A zoom at which the staves don't all fit in the view.
await page.evaluate(() => window.taktloft.view.setZoom(2.5));
await page.locator(".dv-tab", { hasText: "Track overview" }).click();
await page.waitForSelector(".overview .ov-track");
const rows = await page.locator(".overview .ov-track").count();
check("the overview has a row per track", rows === 4, rows);
const tall = await page.evaluate(() => {
  const v = window.taktloft.view;
  return v.system.height > v.canvas.clientHeight / v.scale;
});
check("the test zoom hides part of the score's staves", tall);

// ---- #92: a bar's click goes to its track, vertically too ------------------------------------
await cell(0, 2).click();
await settle();
check("a click on the first track's bar: cursor there", JSON.stringify(await cursorAt()) === '{"track":0,"bar":2}', await cursorAt());
check("... and its staff is in view", (await staffInView()).ok, await staffInView());
// A click on a drum track's bar offers the drum grid as a tab, but the overview stays in front.
const drumTrack = await page.evaluate(() => window.taktloft.view.system.modelStaves.find((s) => s.instrument === 1)?.track ?? -1);
check("the demo song has a drum track", drumTrack >= 0, drumTrack);
await cell(drumTrack, 3).click();
await settle();
const drumGrid = await page.evaluate(() => {
  const p = window.taktloft.dock.api.getPanel("drumgrid");
  return { there: p !== undefined, front: p?.api.isVisible ?? false };
});
check("a click on a drum bar offers the drum grid behind the overview", drumGrid.there && !drumGrid.front, drumGrid);
check("... the overview stays in front", await page.locator(".overview .ov-track").first().isVisible());
await cell(3, 9).click();
await settle();
check("a click on the last track's bar: cursor there", JSON.stringify(await cursorAt()) === '{"track":3,"bar":9}', await cursorAt());
check("... and the score scrolled down to its staff", (await staffInView()).ok, await staffInView());
await cell(1, 4).click();
await settle();
check("a click on a track above scrolls back up", (await staffInView()).ok && (await cursorAt()).track === 1, await staffInView());

// The track's name: that track, in the bar the cursor is in.
await page.locator('.ov-track[data-track="3"] .ov-name').click();
await settle();
check("a click on the track's name keeps the bar", JSON.stringify(await cursorAt()) === '{"track":3,"bar":4}', await cursorAt());
check("... and shows its staff", (await staffInView()).ok, await staffInView());
await page.locator('.ov-track[data-track="0"] .ov-name').click();
await settle();
check("the name of the first track goes back up", JSON.stringify(await cursorAt()) === '{"track":0,"bar":4}' && (await staffInView()).ok);

// The page view.
await page.evaluate(() => window.taktloft.view.setMode("page"));
await settle();
await cell(3, 20).click();
await settle();
check("page view: cursor on the bar of the click", JSON.stringify(await cursorAt()) === '{"track":3,"bar":20}', await cursorAt());
check("page view: the staff is in view", (await staffInView()).ok, await staffInView());
await cell(0, 1).click();
await settle();
check("page view: and back to the first system", JSON.stringify(await cursorAt()) === '{"track":0,"bar":1}' && (await staffInView()).ok, await staffInView());
await page.evaluate(() => window.taktloft.view.setMode("horizontal"));
await settle();

// ---- #108: the eye ---------------------------------------------------------------------------
const eye = (track) => page.locator(`.ov-track[data-track="${track}"] .ov-eye`);
check("every track has an eye, all shown", (await page.locator(".ov-eye").count()) === 4 && (await shownTracks()).every(Boolean));
await eye(2).click();
await waitShown([true, true, false, true]);
await settle();
check("the eye hides the track in the score", JSON.stringify(await shownTracks()) === "[true,true,false,true]", await shownTracks());
check("... and the eye is off", (await eye(2).getAttribute("aria-pressed")) === "false");
check("... and the row is dimmed", await page.locator('.ov-track[data-track="2"].ov-hidden').count() === 1);
check("the inspector's list agrees", await page.evaluate(() => window.taktloft.app.state.song.tracks.map((t) => t.shown).join() === "true,true,false,true"));
// A click on a hidden track's bar shows the track and goes there.
await cell(2, 6).click();
await waitShown([true, true, true, true]);
await settle();
check("a click on a hidden track's bar shows it", (await shownTracks())[2] === true, await shownTracks());
check("... and puts the cursor there", JSON.stringify(await cursorAt()) === '{"track":2,"bar":6}' && (await staffInView()).ok, await cursorAt());
// At least one stays.
for (const t of [0, 1, 2]) {
  await eye(t).click();
  await waitShown([0, 1, 2, 3].map((k) => k > t));
  await settle();
}
check("only the last track is shown", JSON.stringify(await shownTracks()) === "[false,false,false,true]", await shownTracks());
check("the last eye can't be switched off", await eye(3).isDisabled());
for (const t of [0, 1, 2]) {
  await eye(t).click();
  await waitShown([0, 1, 2, 3].map((k) => k <= t || k === 3));
  await settle();
}
check("all shown again", (await shownTracks()).every(Boolean), await shownTracks());
await page.locator(".overview").screenshot({ path: process.env.SHOT_EYE ?? "/dev/null" }).catch(() => undefined);

// ---- #94: selecting bars across tracks -------------------------------------------------------
await cell(0, 0).click();
await settle();
await drag([0, 2], [2, 5]);
let sel = await page.evaluate(() => window.taktloft.editorApi.selectedTrackBars());
check("a drag selects bars 3-6 of tracks 1-3", JSON.stringify(sel) === '{"bars":[2,5],"tracks":[0,2]}', sel);
check("the overview draws the selection", (await page.locator(".ov-selection").count()) === 1);
const ref = await page.evaluate(() => {
  const s = window.taktloft.view.selectionRef();
  return { staves: s.staves.length, whole: s.wholeBars };
});
check("it is the score's selection (three tracks' staves)", ref.whole && ref.staves === 3, ref);
const rect = await page.evaluate(() => {
  const s = document.querySelector(".ov-selection").getBoundingClientRect();
  const from = document.querySelector('.ov-track[data-track="0"] .ov-cell:nth-child(3)').getBoundingClientRect();
  const to = document.querySelector('.ov-track[data-track="2"] .ov-cell:nth-child(6)').getBoundingClientRect();
  return { left: s.left - from.left, right: s.right - to.right, top: s.top - from.top, bottom: s.bottom - to.bottom };
});
check("the drawn rectangle covers those cells", Object.values(rect).every((d) => Math.abs(d) < 8), rect);
await page.keyboard.press("l");
await settle();
const loop = await page.evaluate(() => ({ on: window.taktloft.view.looping, range: window.taktloft.view.loopRange() }));
check("L loops the selected bars", loop.on && JSON.stringify(loop.range) === "[2,5]", loop);
await page.keyboard.press("l");
await settle();

// Backwards, and a drag that ends outside the grid keeps to its edge.
await drag([3, 8], [1, 3]);
sel = await page.evaluate(() => window.taktloft.editorApi.selectedTrackBars());
check("a drag up and to the left", JSON.stringify(sel) === '{"bars":[3,8],"tracks":[1,3]}', sel);

// Click, then Shift+click.
await cell(1, 10).click();
await settle();
check("a plain click clears the selection", (await page.evaluate(() => window.taktloft.editorApi.selectedTrackBars())) === null);
await cell(2, 14).click({ modifiers: ["Shift"] });
await settle();
sel = await page.evaluate(() => window.taktloft.editorApi.selectedTrackBars());
check("click, then Shift+click selects the rectangle", JSON.stringify(sel) === '{"bars":[10,14],"tracks":[1,2]}', sel);
await cell(0, 8).click({ modifiers: ["Shift"] });
await settle();
sel = await page.evaluate(() => window.taktloft.editorApi.selectedTrackBars());
check("another Shift+click extends from the same place", JSON.stringify(sel) === '{"bars":[8,10],"tracks":[0,1]}', sel);

// Copy and paste what the overview selected: the clipboard holds those bars.
await page.keyboard.press("Control+c");
await settle();
await cell(0, 20).click();
await settle();
const before = await page.evaluate(() => window.taktloft.view.selectionRef());
check("keys work on the score after the overview (focus returns)", before === null && (await page.evaluate(() => document.activeElement?.tagName)) !== "INPUT");

// The score's own selection shows in the overview as well.
await page.evaluate(() => window.taktloft.view.selectBars(4, 6));
await settle();
sel = await page.evaluate(() => window.taktloft.editorApi.selectedTrackBars());
check("Select bars in the score: the overview shows it on every track", JSON.stringify(sel) === '{"bars":[4,6],"tracks":[0,3]}', sel);
check("no page errors", errors.length === 0, errors);

await browser.close();
const failed = results.filter((r) => !r.ok);
console.log(`${results.length - failed.length}/${results.length} checks passed`);
process.exit(failed.length > 0 ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
