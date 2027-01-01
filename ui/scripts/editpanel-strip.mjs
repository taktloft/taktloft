// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Four wishes from the band (2026-12-18):
//  1. "Level and pan" in the Edit panel's Track tab is the mixer's channel column of the track:
//     input trim and phase, inserts, sends, the output, pan, mute and solo, the fader with its
//     scale, the level meters, the level, the name and the colour; a change there is the
//     mixer's change.
//  2. The explanations of Humanize and of Taktloft Guitar show next to the mouse pointer while it
//     is over the control, not as a paragraph in the panel.
//  3. A click in the tempo lane puts the point exactly under the pointer, at every interface
//     size (the panel is zoomed with it).
//  4. The speed changed while the song plays goes on where the music is, at the new speed.
// Needs `tools/devserver` with the demo song and, for 4, an audio device (a null sink is fine).
//
//   node scripts/editpanel-strip.mjs [URL]

import { launchBrowser, needPlayer, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
let failures = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failures++;
}
const api = async (page, path) => await (await page.request.get(new URL(path, url).href)).json();

async function open(uiSize = null) {
  const context = await browser.newContext({ viewport: { width: 1500, height: 1000 } });
  if (uiSize) await context.addInitScript((size) => localStorage.setItem("uiSize", size), uiSize);
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(demoUrl(url));
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  return { context, page, errors };
}

// ---- 1. Level and pan is the channel strip ---------------------------------------------------

{
  const { context, page, errors } = await open();
  await page.click('.edit-tabs [data-tab="track"]');
  await page.waitForSelector(".inspector-strip .channel-column");
  const strip = (selector) => page.locator(`.inspector-strip ${selector}`).count();
  const parts = {
    trim: await strip(".input-stage"),
    inserts: await strip(".insert-rack"),
    sends: await strip(".send-rack"),
    output: await strip(".route-output"),
    pan: await strip(".pan-row .knob"),
    mute: await strip(".mute"),
    solo: await strip(".solo"),
    fader: await strip(".fader-row .fader-input"),
    meter: await strip(".fader-row .meter, .fader-row canvas"),
    name: await strip(".channel-column > header b"),
    colour: await strip(".strip-color"),
  };
  check(Object.values(parts).every((n) => n >= 1), "Level and pan has every part of the mixer's column", parts);
  check((await page.locator(".inspector-strip .channel-column").count()) === 1, "one column: the track's");

  const mute = page.locator(".inspector-strip .mute").first();
  await mute.click();
  let mix = await poll(async () => ((await api(page, "api/mixer")).tracks[0].mute ? true : null));
  check(mix === true, "its mute mutes the track in the engine");
  await page.evaluate(() => window.taktloft.dock.show("mixer", false));
  await page.waitForSelector(".console:not(.inspector-strip) .channel-strip[data-track='0']");
  check(
    (await page.locator(".console:not(.inspector-strip) .channel-strip[data-track='0'] .mute").getAttribute("aria-pressed")) === "true",
    "and the mixer's strip shows it",
  );
  await mute.click();
  mix = await poll(async () => ((await api(page, "api/mixer")).tracks[0].mute ? null : true));
  check(mix === true, "a second click unmutes it");

  // The kit's drum strips fold from here too (going to the drums shows the drum grid, so the
  // mixer comes back to the front first).
  await page.evaluate(() => window.taktloft.editorApi.goTo(3, 0));
  const fold = page.locator(".inspector-strip .channel-column > header .strip-fold");
  await fold.waitFor();
  await page.waitForTimeout(500);
  await page.evaluate(() => window.taktloft.dock.show("mixer", false));
  const kit = ".console:not(.inspector-strip)";
  await page.waitForSelector(`${kit} .drum-bus`);
  const drums = async (shown) =>
    await poll(async () => ((await page.locator(`${kit} .drum-lane`).count()) > 0 === shown ? true : null));
  check(await drums(false), "a kit's drum strips are folded at first");
  await fold.click();
  check(await drums(true), "the column's button shows them in the mixer");
  await fold.click();
  check(await drums(false), "and folds them again");
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await page.waitForSelector(".inspector-strip .channel-column[data-track='0']");

  // Another track: the strip follows (the cursor on it, as a click there puts it).
  const name = async () => (await page.locator(".inspector-strip .channel-column > header b").textContent())?.trim();
  const before = await name();
  await page.evaluate(() => window.taktloft.editorApi.goTo(1, 0));
  await page.waitForFunction((was) => document.querySelector(".inspector-strip .channel-column > header b")?.textContent?.trim() !== was, before, { timeout: 4000 }).catch(() => undefined);
  check((await name()) === "Guitar 2" && before === "Guitar 1", "another track: the strip shows it", [before, await name()]);
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));

  // ---- 2. Hints next to the pointer ----------------------------------------------------------

  await page.click('.edit-tabs [data-tab="track"]');
  const hint = page.locator(".hover-info");
  check((await page.locator("p", { hasText: "varies what is written" }).count()) === 0, "the Humanize text is no longer a paragraph");
  const slider = page.locator('[data-field="humanize-slider"]');
  await slider.scrollIntoViewIfNeeded();
  const s = await slider.boundingBox();
  await page.mouse.move(s.x + s.width / 2, s.y + s.height / 2, { steps: 3 });
  await hint.waitFor({ timeout: 3000 }).catch(() => {});
  const box = await hint.boundingBox();
  check(
    (await hint.textContent())?.startsWith("How much this track's player varies") === true,
    "over the Humanize slider its explanation shows",
  );
  check(
    box !== null && Math.abs(box.x - (s.x + s.width / 2) - 14) < 3 && Math.abs(box.y - (s.y + s.height / 2) - 18) < 3,
    "next to the pointer",
    box,
  );
  check((await slider.locator("..").getAttribute("aria-description"))?.startsWith("How much") === true, "screen readers get it too");
  await page.mouse.move(2, 2);
  await page.waitForTimeout(100);
  check((await hint.count()) === 0, "it goes when the pointer leaves");

  await page.goto(demoUrl(url));
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  await page.click('.edit-tabs [data-tab="track"]');
  // The song can come up again on the drums, selected above: only a guitar offers this sound.
  await page.evaluate(() => window.taktloft.app.actions.selectTrack(0));
  const di = page.locator(".sound-option", { hasText: "Taktloft Guitar" }).first();
  await di.waitFor({ timeout: 10000 });
  check((await page.locator(".sound-note", { hasText: "plays its DI signal" }).count()) === 0, "the Taktloft Guitar text is no longer a paragraph");
  await di.scrollIntoViewIfNeeded();
  const d = await di.boundingBox();
  await page.mouse.move(d.x + 20, d.y + d.height / 2, { steps: 3 });
  await hint.waitFor({ timeout: 3000 }).catch(() => {});
  check((await hint.textContent())?.startsWith("A modelled electric guitar") === true, "over Taktloft Guitar its explanation shows");
  await page.mouse.move(2, 2);
  check(errors.length === 0, "no page errors", errors);
  await context.close();
}

// ---- 3. A click in the tempo lane puts the point under the pointer --------------------------

// The default interface size zooms the panels too (0.9), so the pointer was off there as well.
for (const size of [null, "100", "125", "150"]) {
  const { context, page } = await open(size);
  await page.evaluate(() => window.taktloft.dock.toggle("automation"));
  const svg = page.locator('.au-lane[data-lane="tempo"] .au-svg');
  await svg.waitFor({ timeout: 10000 });
  // Without a grid, so nothing snaps.
  const grid = page.locator(".au-tools select").first();
  await grid.selectOption("off");
  // The panel has just opened: the lane's place counts once it no longer moves.
  let lane = await svg.boundingBox();
  await poll(async () => {
    await page.waitForTimeout(100);
    const [was, now] = [lane, await svg.boundingBox()];
    lane = now;
    return JSON.stringify(was) === JSON.stringify(now) ? true : null;
  });
  const at = { x: lane.x + 260, y: lane.y + lane.height * 0.3 };
  const count = (await api(page, "api/automation")).tempo.length;
  const drawn = page.locator('.au-lane[data-lane="tempo"] .au-point');
  const before = await drawn.count();
  await page.mouse.click(at.x, at.y);
  await poll(async () => ((await api(page, "api/automation")).tempo.length > count ? true : null));
  await poll(async () => ((await drawn.count()) > before ? true : null));
  const points = await drawn
    .evaluateAll((els) => els.map((e) => e.getBoundingClientRect()).map((r) => [r.x + r.width / 2, r.y + r.height / 2]));
  const off = points.map(([x, y]) => Math.hypot(x - at.x, y - at.y)).sort((a, b) => a - b)[0];
  check(off < 2, `at interface size ${size ? `${size} %` : "(the default)"} the new tempo point is under the pointer (${off.toFixed(1)} px away)`);
  await context.close();
}

// ---- 4. The speed while playing -------------------------------------------------------------

{
  const { context, page } = await open();
  await needPlayer(url, browser, failures);
  const speed = async (percent) => {
    await page.click("#speed");
    await page.locator("#speed-value").fill(percent);
    await page.keyboard.press("Enter");
    await page.keyboard.press("Escape");
  };
  const seconds = async () => {
    const s = await api(page, "api/playback");
    return s.state === "playing" ? s.seconds : null;
  };
  await speed("50");
  await page.keyboard.press("Control+Space");
  const first = await poll(seconds, { timeout: 20000 });
  await page.waitForTimeout(1500);
  const a = await seconds();
  await page.waitForTimeout(1000);
  const b = await seconds();
  check(a !== null && b !== null && Math.abs(b - a - 0.5) < 0.2, `at 50 % one second plays half a second of music (${(b - a).toFixed(2)})`);
  await speed("100");
  await page.waitForTimeout(400);
  const c = await poll(seconds, { timeout: 5000 });
  check(first !== null && c !== null && c >= b - 0.05, `switched to 100 %, the music goes on where it was (${b?.toFixed(2)} → ${c?.toFixed(2)})`);
  await page.waitForTimeout(1000);
  const e = await seconds();
  check(c !== null && e !== null && Math.abs(e - c - 1) < 0.25, `and plays at full speed at once (${(e - c).toFixed(2)} s of music in 1 s)`);
  await page.keyboard.press("Control+Space");
  await context.close();
}

await browser.close();
if (failures > 0) {
  console.log(`${failures} check(s) failed`);
  process.exit(1);
}
console.log("edit panel strip, hints, tempo clicks and speed: all checks passed");

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
