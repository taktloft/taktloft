// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The score never goes empty while notes are typed (#502). The horizontal view's offsets are
// estimates for columns the engine hasn't laid out yet and change when they arrive (a bar
// added at the end of the song: its end went from 560 to 300 staff spaces); the camera that
// had been placed by the first answer was left past the end of the song, where nothing is
// drawn, until the next key or scroll. Needs `tools/devserver`.
//
//   node scripts/blankscore.mjs [URL]
//
// Two checks in a new song: (1) the column batches are answered late, which widens the
// window deterministically, and the cursor walks past the end of the song several times;
// (2) a seeded random walk of keys in bursts. After each step the queued edits have run and
// the engine's answers for the columns in view are here; the camera must be inside the song,
// the columns in view must be on the GPU and the cursor must be in view.

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await (await browser.newContext({ viewport: { width: 1400, height: 900 } })).newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));

let failed = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
}

await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
if (await page.evaluate(() => document.getElementById("landing")?.hidden === false)) {
  await page.evaluate(() => document.getElementById("landing-new").click());
} else {
  await page.keyboard.press("Control+n");
}
await page.waitForFunction(() => window.taktloft.view.system !== null && window.taktloft.view.allColumnsAt > 0, null, { timeout: 30000 });

/** Waits for the queued edits, for the columns that came into view to be asked for (the next
 * frame) and to arrive, and for the frames that draw them. */
async function settle() {
  const frames = () => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  await page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
  await frames();
  await poll(() => page.evaluate(() => window.taktloft.view.pending.size === 0), { timeout: 5000, every: 20 });
  await frames();
}

/** What is wrong with the view now, or null. */
const problem = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const end = v.offsets[v.offsets.length - 1];
    const [first, last] = v.visibleColumns();
    const missing = [];
    for (let i = first; i <= last; i++) if (!v.renderer.hasColumn(i)) missing.push(i);
    const c = v.cursor;
    const from = c && v.offsets[c.column];
    const to = c && v.offsets[c.column + 1];
    const info = { x: v.x, end, first, last, missing, cursorColumn: c?.column, columnFrom: from, columnTo: to, bars: v.system.masterBars.length };
    if (v.x > end - v.widthInStaffSpaces / 2 + 0.01 && end > v.widthInStaffSpaces) return { why: "the camera is past the end of the song", ...info };
    if (missing.length > 0) return { why: "columns in view are not on the GPU", ...info };
    if (c && (to <= v.x || from >= v.x + v.widthInStaffSpaces)) return { why: "the cursor's bar is out of view", ...info };
    return null;
  });

/** The problem that is still there after the view had up to 3 s to catch up (columns are
 * fetched in turns, so it may take a moment), or null. The bug is a score that stays empty
 * until the next key, not one that is empty for a moment while columns arrive. */
async function stays() {
  let wrong = await problem();
  for (let waited = 0; wrong && waited < 3000; waited += 100) {
    await page.waitForTimeout(100);
    wrong = await problem();
  }
  return wrong;
}

// ---- (1) the column batches come late, the cursor walks past the end --------------------------

await page.evaluate(() => {
  const transport = window.taktloft.view.transport;
  const columns = transport.columns.bind(transport);
  transport.columns = async (...args) => {
    await new Promise((done) => setTimeout(done, 120));
    return await columns(...args);
  };
});
let wrong = null;
let steps = 0;
// Fill the first bars with notes, then walk right through the 16 bars and on past the end,
// which appends bars.
for (let i = 0; i < 80 && !wrong; i++) {
  await page.keyboard.press(String(1 + (i % 7)));
  // The cursor moves on from the beat the digit made, so the edit has to be applied first.
  await page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
  await page.keyboard.press("ArrowRight");
  steps++;
  if (i % 4 === 3) {
    await settle();
    wrong = await stays();
  }
}
check(`the view stays right while notes are typed past the end of the song (${steps} notes)`, wrong === null, wrong);
check("the song grew while doing it", (await page.evaluate(() => window.taktloft.view.system.masterBars.length)) > 16);

// ---- (2) a seeded random walk in bursts --------------------------------------------------------

await page.evaluate(() => {
  // Back to the engine's own pace for the random walk.
  const transport = window.taktloft.view.transport;
  delete transport.columns;
});
let seed = 22;
const random = () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296);
wrong = null;
let walked = 0;
for (let i = 0; i < 100 && !wrong; i++) {
  const r = random();
  const key = r < 0.35 ? String(Math.floor(random() * 10)) : r < 0.5 ? "ArrowUp" : r < 0.6 ? "ArrowDown" : r < 0.93 ? "ArrowRight" : "Enter";
  await page.keyboard.press(key);
  for (let extra = Math.floor(random() * 5); extra > 0; extra--) {
    await page.waitForTimeout(Math.floor(random() * 40));
    await page.keyboard.press(random() < 0.7 ? "ArrowRight" : String(Math.floor(random() * 10)));
  }
  walked++;
  await settle();
  wrong = await stays();
}
check(`the view stays right in a seeded random walk of keys (${walked} steps)`, wrong === null, wrong);
check("no uncaught errors", errors.length === 0, errors);

await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
