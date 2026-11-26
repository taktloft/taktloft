// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid's track choice: the only drum track is picked by itself, with several there is
// a drop-down that follows the cursor and moves the cursor when used. Needs `tools/devserver`
// with the demo song. The script adds a second drum track through the inspector API (and undoes
// it again). With SHOT=<file> it saves a screenshot of the panel with the drop-down.
//
//   node scripts/drumgrid.mjs [URL]

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 950 }, deviceScaleFactor: process.env.SHOT ? 2 : 1 });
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
const drumTracks = () => page.evaluate(() => window.taktloft.app.state.song.tracks.flatMap((t, i) => (t.instrument === 1 ? [i] : [])));
const goTo = (track, bar = 0) => page.evaluate(([t, b]) => window.taktloft.editorApi.goTo(t, b), [track, bar]);
const cursorTrack = () => page.evaluate(() => window.taktloft.editorApi.cursorAt()?.track);
const picker = page.locator(".drumgrid select.drumgrid-track");

const drums = await drumTracks();
check("the demo song has exactly one drum track", drums.length === 1, drums);

// The cursor on a guitar: the grid still shows the drums, there is no drop-down.
await goTo(0);
await page.keyboard.press("Control+Shift+D");
await page.waitForSelector(".drumgrid-cell", { timeout: 10000 });
check("with one drum track the grid shows it though the cursor is on a guitar", (await cursorTrack()) === 0);
check("no drop-down with one drum track", (await picker.count()) === 0);
check("its name is shown", (await page.locator(".drumgrid-track-name").count()) === 1);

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
if (process.env.SHOT) {
  await page.waitForTimeout(500);
  await page.locator('.tl-panel[data-panel="drumgrid"]').screenshot({ path: process.env.SHOT });
}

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

check("no page errors", errors.length === 0, errors);
await browser.close();
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed}/${results.length} passed`);
process.exit(failed ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
