// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Without WebGL2 the app still starts (#423): a browser with WebGL switched off gets the start
// page, opens a new song, and the score area says why it stays empty. Before, the renderer
// threw while the page loaded and nothing worked.
//
//   node scripts/nowebgl.mjs [URL]

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8329/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--disable-webgl", "--disable-3d-apis"],
});

let failed = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
}

const errors = [];
const page = await (await browser.newContext({ viewport: { width: 1280, height: 900 } })).newPage();
page.on("pageerror", (e) => errors.push(e.message));

await page.goto(url);
check("the browser really has no WebGL2", await page.evaluate(() => document.createElement("canvas").getContext("webgl2") === null));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
await page.waitForFunction(() => document.getElementById("landing")?.hidden === false, null, { timeout: 10000 });
check("the start page is shown", true);

// Clicked from the page: the first-start download question may lie over the button.
await page.evaluate(() => document.getElementById("landing-new").click());
const opened = await page
  .waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 1 && window.taktloft.view.system !== null, null, { timeout: 10000 })
  .then(() => true)
  .catch(() => false);
check("New song opens a song", opened);
const notice = await page.evaluate(() => {
  const n = document.getElementById("no-webgl");
  return { shown: !!n && !n.hidden && n.getBoundingClientRect().height > 0, text: n?.textContent ?? "" };
});
check("the score area says why it is empty", notice.shown && notice.text.includes("WebGL2"), notice);
const mixer = await page
  .waitForFunction(() => window.taktloft.app.state.mixer.tracks.length === 1, null, { timeout: 5000 })
  .then(() => true)
  .catch(() => false);
check("the mixer has the song's track", mixer);
check("no uncaught errors", errors.length === 0, errors);

await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
