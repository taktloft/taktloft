// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The insert rack opens the chain actions with ⋯ and adds
// plugins through the search, bypasses, moves and removes them with the mouse and the
// keyboard, and checks the engine's list after each step. Needs `tools/devserver` with
// the effect plugins "Dragonfly Room Reverb" and "Airwindows Consolidated" installed (CLAP or
// VST3, in the standard folders or in a folder named by TAKTLOFT_PLUGIN_PATH); without them
// it says so and skips.
//
//   node scripts/inserts.mjs [URL] [SCREENSHOT_DIR]
//
// With a directory, it also saves screenshots of the open list in both themes (use them only
// with the demo song or a test fixture, never with a private corpus song).

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shots = process.argv.slice(2).find((a) => !a.startsWith("http"));
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failures = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures++;
}

const page = await browser.newPage({ viewport: { width: 1280, height: 1000 }, colorScheme: "light" });
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });

const api = async (path) => (await (await page.request.get(new URL(path, url).href)).json());
// The steps add two real plugins by name; without them there is nothing to try.
const wanted = ["Dragonfly Room Reverb", "Airwindows Consolidated"];
const scanned = await poll(async () => ((await api("api/plugins")).scanning ? null : await api("api/plugins")), { timeout: 120000, every: 500 });
const missing = wanted.filter((name) => !scanned?.plugins.some((plugin) => plugin.name === name));
if (missing.length > 0) {
  console.log(`skip inserts.mjs: needs the plugins ${missing.join(" and ")} (installed in the standard plugin folders, or in TAKTLOFT_PLUGIN_PATH)`);
  await browser.close();
  process.exit(0);
}

const engineIds = async () => (await api("api/inserts")).tracks[0].map((i) => i.id);
const engineNames = async () => (await api("api/inserts")).tracks[0].map((i) => i.name);
const popover = page.locator(".insert-popover");
const slots = page.locator('.channel-strip[data-track="0"] .rack-slot');

// Start clean (the server may have inserts from an earlier run).
for (const id of await engineIds()) await page.request.post(new URL(`api/inserts/remove?id=${id}`, url).href);
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
// The mixer is the second tab under the track overview: bring it to the front.
await page.evaluate(() => window.taktloft.dock.show("mixer"));
await page.waitForTimeout(400);
// Tall enough for full strips.
await page.evaluate(() => window.taktloft.dock.api.getPanel("mixer").group.api.setSize({ height: 600 }));
await page.locator('.console.mixer[data-view="full"]').waitFor();

const fx = page.locator('.channel-strip[data-track="0"] .rack-more');
check((await popover.count()) === 0, "the inserts popover starts closed");
await fx.click();
check((await popover.count()) === 1, "the rack's ⋯ opens the popover");
check(await popover.locator(".chain-load").isEnabled(), "an empty channel can load a chain");
check(await popover.locator(".chain-save").isDisabled(), "an empty channel cannot save a chain");
check((await popover.locator("button").count()) === 2, "only chain actions are shown");
await page.keyboard.press("Escape");
const add = page.locator('.channel-strip[data-track="0"] .rack-add');
await add.click();
const search = popover.getByRole("searchbox");
check(await search.evaluate((el) => el === document.activeElement), "the search box has the focus");
await page.waitForFunction(() => document.querySelectorAll(".picker-item").length > 0, null, { timeout: 60000 });
const available = await page.locator(".picker-item").count();
check(available > 0, `the scan found plugins (${available} entries)`);
await search.fill("dragonfly room");
const matching = await page.locator(".picker-item").count();
check(matching >= 1 && matching <= 2, `the search narrows the list to the Room reverb (${matching})`);
await search.press("Enter");
await slots.first().waitFor();
check((await engineNames()).join() === "Dragonfly Room Reverb", "Enter added the first match; the engine has it");
await popover.waitFor({state:"detached"});
check(await add.evaluate((el) => el === document.activeElement), "focus is back on the + button");
check((await slots.count()) === 1, "the rack shows a row for the insert");

await add.click();
await popover.getByRole("searchbox").fill("airwindows");
await page.locator(".picker-item").first().click();
await slots.nth(1).waitFor();
check((await engineNames()).join() === "Dragonfly Room Reverb,Airwindows Consolidated", "a second plugin follows the first");

await slots.first().locator(".rack-power").click();
await slots.first().locator('.rack-power[aria-pressed="false"]').waitFor();
check((await api("api/inserts")).tracks[0][0].bypass === true, "bypass reaches the engine");
await fx.click();
check(await popover.locator(".chain-save").isEnabled(), "a populated rack can save its chain");
if (shots) await page.screenshot({ path: `${shots}/inserts-light.png`, clip: { x: 0, y: 0, width: 1280, height: 800 } });
await page.keyboard.press("Escape");
await slots.first().locator(".rack-name").press("Alt+ArrowDown");
await slots.first().locator(".rack-name").filter({hasText:"Airwindows"}).waitFor();
check((await engineNames()).join() === "Airwindows Consolidated,Dragonfly Room Reverb", "moving down reorders the chain");
check((await api("api/inserts")).tracks[0][1].bypass === true, "the bypass stays with its plugin");
await slots.first().hover();
await slots.first().locator(".rack-remove").click();
await slots.nth(1).waitFor({state:"detached"});
check((await engineNames()).join() === "Dragonfly Room Reverb", "remove takes the plugin out of the engine");

await add.click();
await popover.locator(".picker-search").waitFor();
await page.keyboard.press("Escape");
check((await popover.count()) === 0, "Escape closes the search");
check(await page.evaluate(() => document.activeElement?.closest(".insert-rack") !== null), "the focus goes back to the insert rack");

if (shots) {
  await page.emulateMedia({ colorScheme: "dark" });
  await fx.click();
  await page.screenshot({ path: `${shots}/inserts-dark.png`, clip: { x: 0, y: 0, width: 1280, height: 800 } });
}

// Clean up for the next run.
for (const id of await engineIds()) await page.request.post(new URL(`api/inserts/remove?id=${id}`, url).href);
await browser.close();
console.log(failures === 0 ? "all checks passed" : `${failures} checks failed`);
process.exit(failures === 0 ? 0 : 1);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
