// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The inspector's Sound section in a real browser (M2, ADR 0006): a drum track offers the
// kit, the General MIDI sound and instrument plugins; choices are taken, kept across a reload
// and undone; an instrument plugin can be searched, chosen and its window toggled (only when
// the devserver found an instrument: start it with TAKTLOFT_PLUGIN_PATH pointing at one). Needs
// `tools/devserver` with the demo song and `--kit`. With `--shots DIR` it also takes pictures
// of the inspector in both themes.
//
//   node scripts/sound.mjs [URL] [--shots DIR]

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

async function open(theme = "light") {
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, colorScheme: theme });
  const page = await context.newPage();
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(demoUrl(url));
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
  await page.waitForTimeout(300);
  return page;
}
const errors = [];
const api = async (page, path, method = "GET") =>
  page.evaluate(
    async ([path, method]) => {
      const r = await fetch(path, { method });
      return r.json();
    },
    [path, method],
  );

let page = await open();
// The demo song's drums.
const sounds = await api(page, "api/sounds");
const drums = sounds.tracks.findIndex((t) => t.options.includes("kit") || t.coverage !== null);
check(drums >= 0, "the demo song has a drum track the kit knows");
await page.evaluate((track) => window.taktloft.app.actions.selectTrack(track), drums);
await page.waitForSelector("fieldset.sound");
const section = page.locator("fieldset.sound");
const radio = (kind) => section.locator(`input[value="${kind}"]`);

check((await section.locator("legend").innerText()).length > 0, "the section names the track");
check(await radio("auto").isChecked(), "a track starts on Automatic");
check((await section.innerText()).includes("Taktloft Rock Kit"), "Automatic says the drums play the kit");
check((await section.innerText()).includes("DrumGizmo.org"), "the kit's credit is shown");
check((await radio("kit").count()) === 1 && (await radio("soundfont").count()) === 1, "the kit and General MIDI are offered");
check((await radio("guitar").count()) === 0, "the guitar sounds are not offered on drums");

// General MIDI: chosen, taken by the player, kept across a reload.
await radio("soundfont").check();
await page.waitForFunction((t) => fetch("api/sounds").then((r) => r.json()).then((s) => s.tracks[t].choice === "soundfont"), drums);
check(true, "the General MIDI sound is taken by the player");
check(!(await section.innerText()).includes("DrumGizmo.org"), "the credit is gone with the kit");
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await page.evaluate((track) => window.taktloft.app.actions.selectTrack(track), drums);
await page.waitForSelector("fieldset.sound");
check(await radio("soundfont").isChecked(), "the choice is still there after a reload");
await radio("kit").check();
await page.waitForFunction((t) => fetch("api/sounds").then((r) => r.json()).then((s) => s.tracks[t].choice === "kit"), drums);
check(true, "the kit can be chosen by hand");
await radio("auto").check();
await page.waitForFunction((t) => fetch("api/sounds").then((r) => r.json()).then((s) => s.tracks[t].choice === "auto"), drums);
check(true, "and Automatic comes back");

// An impossible choice is refused by the server and reported.
const refused = await page.evaluate(async (t) => (await fetch(`api/sounds/set?track=${t}&kind=guitar`, { method: "POST" })).status, drums);
check(refused === 400, "the guitar sound on drums is refused");

// An instrument plugin, if the server found one.
const state = await api(page, "api/sounds");
if (state.instruments.length > 0 && !state.scanning) {
  const first = state.instruments[0];
  const keys = state.tracks.findIndex((t, i) => i !== drums && t.options.includes("plugin"));
  // A clean start: the plugin radio only opens the picker when it isn't checked yet.
  await api(page, `api/sounds/set?track=${keys}&kind=auto`, "POST");
  await page.evaluate((track) => window.taktloft.app.actions.selectTrack(track), keys);
  await page.waitForSelector("fieldset.sound");
  await radio("plugin").check();
  await page.waitForSelector(".sound-picker .picker-search");
  await page.keyboard.type(first.name.slice(0, 4));
  await page.keyboard.press("Enter");
  await page.waitForFunction((t) => fetch("api/sounds").then((r) => r.json()).then((s) => s.tracks[t].plugin !== null), keys, { timeout: 60000 });
  await section.locator(".sound-plugin-name").waitFor({ timeout: 60000 });
  check((await section.innerText()).includes(first.name), `${first.name} is chosen as the sound`);
  check(await radio("plugin").isChecked(), "the plugin option is checked");
  await page.reload();
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await page.evaluate((track) => window.taktloft.app.actions.selectTrack(track), keys);
  await page.waitForSelector("fieldset.sound");
  await section.locator(".sound-plugin-name").waitFor();
  check((await section.innerText()).includes(first.name), "the plugin is still the sound after a reload");
  await radio("soundfont").check();
  await page.waitForFunction((t) => fetch("api/sounds").then((r) => r.json()).then((s) => s.tracks[t].plugin === null), keys);
  check(true, "going back to General MIDI unloads the plugin");
} else {
  console.log("skip no instrument plugin found (set TAKTLOFT_PLUGIN_PATH)");
}

if (shots) {
  await page.close();
  for (const theme of ["light", "dark"]) {
    const p = await open(theme);
    await p.evaluate((track) => window.taktloft.app.actions.selectTrack(track), drums);
    await p.waitForSelector("fieldset.sound");
    await p.locator("fieldset.sound").scrollIntoViewIfNeeded();
    await p.waitForTimeout(300);
    const box = await p.locator('.tl-panel[data-panel="inspector"]').first().boundingBox();
    await p.screenshot({ path: `${shots}/sound-${theme}.png`, clip: box ?? undefined });
    await p.close();
  }
}

check(errors.length === 0, `no page errors ${errors.join("; ")}`);
await browser.close();
process.exit(failed ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
