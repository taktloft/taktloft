// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Adrian mode (#713): a triple-click on the Humanize label lets one track go up to 300 %,
// another takes it back to 100 %, each with a popup that stays inside small windows. Needs
// `tools/devserver` with the demo song.
//
//   node scripts/adrian.mjs [URL]

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const errors = [];
const address = new URL(url);
address.searchParams.set("demo", "");
let page;
let number;
let slider;
let label;
let popup;

/** A fresh page at an interface size (%), with the Track tab open on the first track. */
async function open(size) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  await context.addInitScript((s) => localStorage.setItem("uiSize", String(s)), size);
  page = await context.newPage();
  page.on("pageerror", (e) => errors.push(e.message));
  number = page.locator('input[data-field="humanize"]');
  slider = page.locator('input[data-field="humanize-slider"]');
  label = page.locator('.edit-row:has(input[data-field="humanize"]) > span').first();
  popup = page.locator(".message-stack .msg-text");
  await page.goto(address.href);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  // In a window too small for the interface size, the panels open from the rail (#647).
  if (await page.evaluate(() => document.body.dataset.compact === "true")) await page.click('#rail button[data-panel="inspector"]');
  await page.click('.edit-tabs [data-tab="track"]');
  // In a strip too short for it the Track section is one line that opens its controls (#726).
  await page.waitForSelector('.inspector [data-section="track.info"]');
  const line = page.locator('.edit-line[data-section="track.info"] > button');
  if (await line.count()) await line.click();
}
await open(100);

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

const range = async () => [await slider.getAttribute("max"), await number.inputValue(), await slider.inputValue()];
const shows = (max, value) => poll(async () => JSON.stringify(await range()) === JSON.stringify([max, value, value]), { timeout: 5000 });
const says = (text) => poll(async () => (await popup.count()) >= 1 && (await popup.first().textContent()) === text, { timeout: 5000 });

check(await shows("100", "50"), "the slider goes to 100", await range());
await label.click({ clickCount: 2 });
check((await popup.count()) === 0 && (await slider.getAttribute("max")) === "100", "a double-click does nothing");
// Past the double-click time, so the next clicks count from one.
await page.waitForTimeout(700);

await label.click({ clickCount: 3 });
check(await says("Adrian mode activated"), "a triple-click switches the mode on, with a popup");
check(await shows("300", "50"), "the slider goes to 300", await range());
check((await page.evaluate(() => String(window.getSelection()))) === "", "without selecting the label's text");
await number.fill("300");
await number.press("Enter");
check(await shows("300", "300"), "300 is taken", await range());

// The mode belongs to the track.
await page.evaluate(() => window.taktloft.editorApi.goTo(1, 0));
check(await shows("100", "50"), "another track still goes to 100", await range());
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
check(await shows("300", "300"), "the first one keeps its mode and amount", await range());

await page.waitForTimeout(700);
await label.click({ clickCount: 3 });
check(await says("Adrian mode deactivated"), "another triple-click switches it off, with a popup on top");
check(await shows("100", "100"), "and takes the amount back to 100", await range());

check(await poll(async () => (await popup.count()) === 0, { timeout: 8000 }), "the popup goes away by itself");

// The popup in the smallest window and at the largest interface size.
for (const [width, height, size] of [[320, 256, 100], [1440, 900, 200], [320, 256, 200]]) {
  await page.context().close();
  await open(size);
  await label.click({ clickCount: 3 });
  await page.setViewportSize({ width, height });
  await popup.waitFor({ timeout: 5000 });
  // The window is resized under the popup: it follows within a moment.
  let box = null;
  const fits = async () => {
    box = await page.locator(".message-stack .msg").boundingBox();
    return !!box && box.x >= 0 && box.y >= 0 && box.x + box.width <= width && box.y + box.height <= height;
  };
  check(await poll(fits, { timeout: 3000 }), `the popup fits ${width}×${height} at ${size} %`, box);
}

check(errors.length === 0, `no errors on the page${errors.length ? `: ${errors.join("; ")}` : ""}`);
await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
