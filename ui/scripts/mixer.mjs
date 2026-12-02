// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer's insert rack (add with +, bypass with the power button, remove, move by
// dragging), the DI/Amp switch in the mixer and the inspector, and the track overview panel
// (where tracks play, a click moves the cursor, mute and volume). Starts its own
// `tools/devserver` with the CLAP test plugin (`tools/testplugin`) in a plugin folder of its
// own. Needs a SoundFont (the player loads plugins only with one).
//
//   cargo build -p testplugin && node scripts/mixer.mjs [PORT]
//
// Environment: DEVSERVER (default ../target/release/devserver), TESTPLUGIN (default
// ../target/debug/libtestplugin.so), TAKTLOFT_SOUNDFONT, CHROMIUM.

import { spawn } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { chromium } from "playwright-core";

const port = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 8438);
const root = resolve(import.meta.dirname, "../..");
const devserver = process.env.DEVSERVER ?? join(root, "target/release/devserver");
const plugin = process.env.TESTPLUGIN ?? join(root, "target/debug/libtestplugin.so");
const work = mkdtempSync(join(tmpdir(), "taktloft-mixer-"));
const clap = join(work, "clap");
mkdirSync(clap);
copyFileSync(plugin, join(clap, "Taktloft Test Gain.clap"));
const url = `http://127.0.0.1:${port}/`;

const server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist")], {
  cwd: root,
  stdio: "ignore",
  env: { ...process.env, CLAP_PATH: clap, TAKTLOFT_PLUGIN_PATH: "" },
});
for (let i = 0; i < 100; i++) {
  try {
    if ((await fetch(`${url}api/song`)).ok) break;
  } catch {
    // not yet
  }
  await new Promise((r) => setTimeout(r, 100));
}

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 1000 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.waitForTimeout(500);
const json = (path) => page.evaluate((p) => fetch(p).then((r) => r.json()), path);

// ---- The insert rack ---------------------------------------------------------------------
const strip = (track) => page.locator(`.channel-strip[data-track="${track}"]`);
const rack = strip(0).locator(".insert-rack");
check("each strip has an insert rack", (await page.locator(".channel-strip .insert-rack").count()) === 5);
await rack.locator(".rack-add").click();
await page.waitForSelector(".insert-popover .picker-search");
await page.waitForFunction(() => document.querySelector(".insert-popover .picker-item") !== null, null, { timeout: 15000 });
check("+ opens the plugin search", await page.locator(".insert-popover .picker-item").first().isVisible());
await page.locator(".insert-popover .picker-search").fill("test gain");
await page.locator(".insert-popover .picker-search").press("Enter");
await page.waitForFunction(() => document.querySelectorAll('.channel-strip[data-track="0"] .rack-slot').length === 1, null, { timeout: 15000 });
check("Enter adds the plugin and the popover closes", (await page.locator(".insert-popover").count()) === 0);
check("the rack shows it", (await rack.locator(".rack-name").first().textContent()) === "Taktloft Test Gain");
let inserts = await json("api/inserts");
check("the player has it on track 1", inserts.tracks[0].length === 1 && inserts.tracks[0][0].name === "Taktloft Test Gain", inserts.tracks[0]);

await rack.locator(".rack-power").first().click();
await page.waitForFunction(() => document.querySelector('.channel-strip[data-track="0"] .rack-slot')?.classList.contains("bypassed"));
inserts = await json("api/inserts");
check("the power button bypasses it", inserts.tracks[0][0].bypass === true);
await rack.locator(".rack-power").first().click();
await page.waitForFunction(() => !document.querySelector('.channel-strip[data-track="0"] .rack-slot')?.classList.contains("bypassed"));

// A second one, then drag the second onto the first.
await rack.locator(".rack-add").click();
await page.waitForFunction(() => document.querySelector(".insert-popover .picker-item") !== null, null, { timeout: 15000 });
await page.locator(".insert-popover .picker-item").first().click();
await page.waitForFunction(() => document.querySelectorAll('.channel-strip[data-track="0"] .rack-slot').length === 2, null, { timeout: 15000 });
const before = (await json("api/inserts")).tracks[0].map((i) => i.id);
await rack.locator(".rack-slot").nth(1).dragTo(rack.locator(".rack-slot").nth(0));
await page.waitForTimeout(500);
const after = (await json("api/inserts")).tracks[0].map((i) => i.id);
check("dragging a row moves the plugin", after.join() === [before[1], before[0]].join(), { before, after });
await rack.locator(".rack-slot").first().hover();
await rack.locator(".rack-remove").first().click();
await page.waitForFunction(() => document.querySelectorAll('.channel-strip[data-track="0"] .rack-slot').length === 1);
check("× removes it", (await json("api/inserts")).tracks[0].length === 1);
// A plugin window closed by its own close button (#318): the player says the window is shut,
// and the button goes dark without a click. The test plugin has no window, so one answer is
// changed to say it opened; the next real answer says it is closed.
await page.route("**/api/inserts/bypass*", async (route) => {
  const response = await route.fetch();
  const state = await response.json();
  for (const insert of state.tracks[0]) insert.editorOpen = true;
  await route.fulfill({ response, json: state });
});
await rack.locator(".rack-power").first().click();
const lit = () => page.evaluate(() => document.querySelector('.channel-strip[data-track="0"] .rack-name')?.getAttribute("aria-pressed"));
await page.waitForFunction(() => document.querySelector('.channel-strip[data-track="0"] .rack-name')?.getAttribute("aria-pressed") === "true", null, { timeout: 5000 }).catch(() => {});
check("a plugin window shown as open lights its button", (await lit()) === "true");
await page.unroute("**/api/inserts/bypass*");
await page.waitForFunction(() => document.querySelector('.channel-strip[data-track="0"] .rack-name')?.getAttribute("aria-pressed") === "false", null, { timeout: 3000 }).catch(() => {});
check("closed by its own close button, the button goes dark without a click", (await lit()) === "false");
await rack.locator(".rack-power").first().click();
await page.waitForFunction(() => !document.querySelector('.channel-strip[data-track="0"] .rack-slot')?.classList.contains("bypassed"));
check("the master has a rack too", (await page.locator(".master-strip .insert-rack .rack-add").count()) === 1);

// ---- DI / Amp ------------------------------------------------------------------------------
const sounds = await json("api/sounds");
const bass = sounds.tracks.findIndex((t, i) => i === 2);
const drums = sounds.tracks.findIndex((t) => t.options.includes("kit") || !t.options.includes("guitar"));
check("guitar and bass strips have the switch", (await strip(0).locator(".amp-switch").count()) === 1 && (await strip(bass).locator(".amp-switch").count()) === 1);
check("the drum strip has none", (await strip(drums).locator(".amp-switch").count()) === 0);
check("the bass plays the simulated bass with its amp", sounds.tracks[bass].plays === "guitar" && sounds.tracks[bass].amp === "bass", sounds.tracks[bass]);
check("Amp is lit", (await strip(bass).locator(".amp-switch-amp").getAttribute("aria-pressed")) === "true");
await strip(bass).locator(".amp-switch-di").click();
await page.waitForFunction((t) => document.querySelector(`.channel-strip[data-track="${t}"] .amp-switch-di`)?.getAttribute("aria-pressed") === "true", bass);
let state = await json("api/sounds");
check("DI makes the track play its clean DI", state.tracks[bass].plays === "guitar-clean" && state.tracks[bass].choice === "guitar-clean", state.tracks[bass]);
await page.evaluate((t) => window.taktloft.app.actions.selectTrack(t), bass);
await page.waitForSelector("fieldset.sound .amp-switch");
check("the inspector shows the same switch", (await page.locator("fieldset.sound .amp-switch-di").getAttribute("aria-pressed")) === "true");
check("and says how to use an amp plugin", (await page.locator("fieldset.sound").innerText()).includes("Neural Amp Modeler"));
await page.locator("fieldset.sound .amp-switch-amp").click();
await page.waitForFunction((t) => document.querySelector(`.channel-strip[data-track="${t}"] .amp-switch-amp`)?.getAttribute("aria-pressed") === "true", bass);
state = await json("api/sounds");
check("Amp from the inspector, and the mixer follows", state.tracks[bass].plays === "guitar");
check("the song now has unsaved changes", (await json("api/song")).dirty === true);

// ---- The track overview ----------------------------------------------------------------------
await page.locator(".dv-tab", { hasText: "Track overview" }).click();
await page.waitForSelector(".overview .ov-track");
const rows = await page.locator(".overview .ov-track").count();
check("the overview has a row per track", rows === 4, rows);
const overview = await json("api/overview");
const filled = await page.evaluate(() => [...document.querySelectorAll(".ov-track")].map((r) => r.querySelectorAll(".ov-cell.filled").length));
check(
  "filled bars match the song",
  filled.join() === overview.tracks.map((t) => [...t.filled].filter((c) => c === "1").length).join(),
  { filled, overview: overview.tracks.map((t) => t.filled) },
);
check("the sections are named", (await page.locator(".ov-section").count()) === 4 && (await page.locator(".ov-section").nth(1).innerText()).includes("Verse"));
// The tenth bar's tile, wherever the overview's width puts it.
await page.locator('.ov-track[data-track="3"] .ov-cell').nth(9).click();
await page.waitForTimeout(300);
const at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("a click puts the cursor on that track and bar", at?.track === 3 && at?.bar === 9, at);
check("the cursor's bar is outlined", (await page.locator(".ov-cursor").count()) === 1);
await page.locator('.ov-track[data-track="1"] .mix-toggle.mute').click();
await page.waitForTimeout(300);
let mixer = await json("api/mixer");
check("M mutes the track", mixer.tracks[1].mute === true);
check("a click on a drum bar leaves the overview in front", await page.locator(".overview .ov-track").first().isVisible());
await page.locator(".dv-tab", { hasText: "Mixer" }).click();
check("the mixer's M follows", (await strip(1).locator(".mix-toggle.mute").getAttribute("aria-pressed")) === "true");
await page.locator(".dv-tab", { hasText: "Track overview" }).click();
await page.waitForSelector(".overview .ov-track");
await page.locator('.ov-track[data-track="1"] .ov-volume').fill("-12");
await page.waitForTimeout(300);
mixer = await json("api/mixer");
check("the slider sets the volume", Math.abs(mixer.tracks[1].volume + 12) < 0.01, mixer.tracks[1]);
check("no page errors", errors.length === 0, errors);

await browser.close();
server.kill();
const failed = results.filter((r) => !r.ok);
console.log(`${results.length - failed.length} of ${results.length} passed`);
process.exit(failed.length === 0 ? 0 : 1);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
