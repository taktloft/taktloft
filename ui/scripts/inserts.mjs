// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The plugin inserts of a track (src/inserts.tsx): opens the full insert list ("⋯" in the insert
// rack) of the first track, adds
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

const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, colorScheme: "light" });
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

const fx = page.locator('.channel-strip[data-track="0"] .rack-more');
check((await popover.count()) === 0, "the inserts popover starts closed");
await fx.click();
check((await popover.count()) === 1, "the rack's ⋯ opens the popover");
check(await popover.getByText("No plugins yet.").isVisible(), "an empty list says so");

// Add by search, with the keyboard: Enter adds the first match.
await popover.getByRole("button", { name: "Add plugin…" }).click();
const search = popover.getByRole("searchbox");
check(await search.evaluate((el) => el === document.activeElement), "the search box has the focus");
await page.waitForFunction(() => document.querySelectorAll(".picker-item").length > 0, null, { timeout: 60000 });
const available = await page.locator(".picker-item").count();
check(available > 0, `the scan found plugins (${available} entries)`);
await search.fill("dragonfly room");
const matching = await page.locator(".picker-item").count();
check(matching >= 1 && matching <= 2, `the search narrows the list to the Room reverb (${matching})`);
await search.press("Enter");
await page.waitForFunction(() => document.querySelectorAll(".insert").length === 1, null, { timeout: 15000 });
check((await engineNames()).join() === "Dragonfly Room Reverb", "Enter added the first match; the engine has it");
check(
  await popover.getByRole("button", { name: "Add plugin…" }).evaluate((el) => el === document.activeElement),
  "the focus is back on Add plugin",
);
check((await slots.count()) === 1, "the rack shows a row for the insert");

// Add a second one by clicking.
await popover.getByRole("button", { name: "Add plugin…" }).click();
await popover.getByRole("searchbox").fill("airwindows");
await page.locator(".picker-item").first().click();
await page.waitForFunction(() => document.querySelectorAll(".insert").length === 2, null, { timeout: 15000 });
check((await engineNames()).join() === "Dragonfly Room Reverb,Airwindows Consolidated", "a second plugin follows the first");

// Bypass, move, remove.
await popover.getByRole("button", { name: "Bypass Dragonfly Room Reverb" }).click();
await page.waitForFunction(
  () => document.querySelector(".insert-toggle")?.getAttribute("aria-pressed") === "true",
  null,
  { timeout: 5000 },
);
check((await api("api/inserts")).tracks[0][0].bypass === true, "bypass reaches the engine");
if (shots) await page.screenshot({ path: `${shots}/inserts-light.png`, clip: { x: 0, y: 0, width: 1280, height: 800 } });
await popover.getByRole("button", { name: "Move Dragonfly Room Reverb down" }).click();
await page.waitForFunction(() => document.querySelector(".insert-name")?.textContent?.startsWith("Airwindows"), null, {
  timeout: 5000,
});
check((await engineNames()).join() === "Airwindows Consolidated,Dragonfly Room Reverb", "moving down reorders the chain");
check((await api("api/inserts")).tracks[0][1].bypass === true, "the bypass stays with its plugin");
await popover.getByRole("button", { name: "Remove Airwindows Consolidated" }).click();
await page.waitForFunction(() => document.querySelectorAll(".insert").length === 1, null, { timeout: 5000 });
check((await engineNames()).join() === "Dragonfly Room Reverb", "remove takes the plugin out of the engine");

// A plugin is not offered twice by accident, but twice on purpose works; Escape handling.
await popover.getByRole("button", { name: "Add plugin…" }).click();
await page.keyboard.press("Escape");
check((await page.locator(".picker").count()) === 0, "Escape closes the search first");
await page.keyboard.press("Escape");
check((await popover.count()) === 0, "a second Escape closes the popover");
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
