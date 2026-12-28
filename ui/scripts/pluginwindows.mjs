// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A plugin window closed by its own close button (issue #318): the player closes the editor,
// and the mixer's insert button must go dark without a click. The player's answers about the
// inserts are replaced here (no plugin with a window is needed): first a plugin whose window
// is open, then the same plugin with its window closed. Needs `tools/devserver` with the demo
// song.
//
//   node scripts/pluginwindows.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

// The player's list of inserts: one plugin with a window on the first track.
let windowOpen = true;
let asked = 0;
await page.route("**/api/inserts", (route) => {
  asked++;
  const insert = { id: 1, name: "Test Amp", format: "CLAP", bypass: false, latency: 0, editor: true, editorOpen: windowOpen };
  route.fulfill({ json: { max: 8, routing: "", buses: [], missing: [], master: [], tracks: [[insert]] } });
});

const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
// The mixer is the second tab under the track overview: bring it to the front.
await page.evaluate(() => window.taktloft.dock.show("mixer"));
await page.evaluate(() => window.taktloft.app.inserts.refresh());

const button = '.console [data-rack="0"] .rack-name';
const pressed = (state) =>
  page
    .waitForFunction(([s, v]) => document.querySelector(s)?.getAttribute("aria-pressed") === v, [button, state], { timeout: 4000 })
    .then(() => true, () => false);

check(await pressed("true"), "a plugin whose window is open lights its button in the mixer");
// The window is closed by its own close button: only the player knows.
const before = asked;
windowOpen = false;
check(await pressed("false"), "closed by its own close button, the button goes dark without a click");
check(asked > before, "the mixer asked the player again by itself", { before, asked });
// With every window closed, it only looks now and then whether a plugin has crashed.
await page.waitForTimeout(800);
const settled = asked;
await page.waitForTimeout(3500);
check(asked - settled <= 3, "with no window open it asks far less often", { settled, asked });
// The app's window getting the focus back asks at once while a window is open.
windowOpen = true;
await page.evaluate(() => window.taktloft.app.inserts.refresh());
check(await pressed("true"), "opened again, it is lit");
windowOpen = false;
await page.evaluate(() => window.dispatchEvent(new Event("focus")));
check(await pressed("false"), "the app's window getting the focus back asks at once");

check(errors.length === 0, "no page errors", errors);
await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
