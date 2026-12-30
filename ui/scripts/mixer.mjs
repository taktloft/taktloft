// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer's insert rack (add with +, bypass with the power button, remove, move by
// dragging), the built-in amp as the guitar's first insert and its settings panel, and the
// strips' layout (in line with inserts, names shown in a small panel) and a click on a track's
// name, and the track overview panel (where tracks play, a click moves the cursor, mute and
// volume). Starts its own
// `tools/devserver` with the CLAP test plugin (`tools/testplugin`) in a plugin folder of its
// own. Needs a SoundFont (the player loads plugins only with one).
//
//   cargo build -p testplugin && node scripts/mixer.mjs [PORT]
//
// Environment: DEVSERVER (default: the newer of target/release and target/debug), TESTPLUGIN (default
// ../target/debug/libtestplugin.so, testplugin.dll on Windows, libtestplugin.dylib on macOS),
// TAKTLOFT_SOUNDFONT, CHROMIUM.

import { spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { devserverBinary, launchBrowser, poll } from "./browser.mjs";

const port = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 8438);
const root = resolve(import.meta.dirname, "../..");
const devserver = devserverBinary(root);
const pluginFile = { win32: "testplugin.dll", darwin: "libtestplugin.dylib" }[process.platform] ?? "libtestplugin.so";
const plugin = process.env.TESTPLUGIN ?? join(root, "target/debug", pluginFile);
const work = mkdtempSync(join(tmpdir(), "taktloft-mixer-"));
const clap = join(work, "clap");
mkdirSync(clap);
copyFileSync(plugin, join(clap, "Taktloft Test Gain.clap"));
const url = `http://127.0.0.1:${port}/`;

// The amp insert exists only with a player, and the player needs a SoundFont: the one
// `build.sh` uses, if the sounds were fetched (else TAKTLOFT_SOUNDFONT or the devserver's own search).
const soundfont = join(root, "apps/desktop/sounds/MuseScore_General.sf3");
const server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist"), "--test-song", ...(existsSync(soundfont) ? ["--soundfont", soundfont] : [])], {
  cwd: root,
  stdio: "ignore",
  env: { ...process.env, TAKTLOFT_PLUGIN_PATH_ONLY: clap },
});
// However the script ends, the devserver it started doesn't stay behind on its port.
process.on("exit", () => server.kill("SIGKILL"));
// The devserver loads the SoundFont before it answers.
if (!(await poll(async () => fetch(`${url}api/song`).then((r) => r.ok, () => false), { timeout: 60000 }))) {
  throw new Error("the devserver didn't start");
}

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 1000 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
// A page that starts with `?demo` has the mixer of the empty song it found first (#463); the
// reload starts it on the demo that the server now has.
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.waitForTimeout(500);
// The mixer is the second tab under the track overview: bring it to the front.
await page.evaluate(() => window.taktloft.dock.show("mixer"));
await page.waitForTimeout(400);
// Tall enough for full strips, whatever height the fonts of this machine need.
await page.evaluate(() => window.taktloft.dock.api.getPanel("mixer").group.api.setSize({ height: 600 }));
await page.locator('.console.mixer[data-view="full"]').waitFor();
const json = (path) => page.evaluate((p) => fetch(p).then((r) => r.json()), path);

// ---- The insert rack ---------------------------------------------------------------------
const strip = (track) => page.locator(`.console:not(.inspector-strip) .channel-strip[data-track="${track}"]`);
const rack = strip(0).locator(".insert-rack");
const slots = (track) => page.evaluate((t) => document.querySelectorAll(`.console:not(.inspector-strip) .channel-strip[data-track="${t}"] .rack-slot`).length, track);
const strips = await page.locator(".console:not(.inspector-strip) .channel-strip").count();
// The mixer shows as many strips as fit (#352): each of them has a rack.
check("each strip has an insert rack", strips > 0 && (await page.locator(".console:not(.inspector-strip) .channel-strip .insert-rack").count()) === strips, strips);

// Modifier clicks on controls select without operating them. A plain click resets the anchor.
const marked = () => page.locator(".console:not(.inspector-strip) .track-strip.selected").evaluateAll((els) => els.map((el) => el.dataset.track).join(","));
await strip(0).locator(".scribble").click();
await strip(2).locator(".mix-toggle.solo").click({ modifiers: ["Control"] });
check("Ctrl adds one strip without toggling solo", (await marked()) === "0,2" && (await strip(2).locator(".mix-toggle.solo").getAttribute("aria-pressed")) === "false");
await strip(3).locator(".fader-input").click({ modifiers: ["Shift"] });
check("Shift extends the selection from the last Ctrl click", (await marked()) === "0,2,3");
await strip(2).locator(".input-stage .knob").click();
check("a plain click on a selected channel isolates it", (await marked()) === "2");
await strip(0).locator(".scribble").click({ modifiers: ["Shift"] });
check("the recent single click anchors a backwards range", (await marked()) === "0,1,2");
await strip(1).locator(".scribble").click({ button: "right" });
check("right-click preserves the selected channels", (await marked()) === "0,1,2");
await page.keyboard.press("Escape");
await strip(3).locator(".pan-row .knob").click();
check("a normal click outside the selection replaces it", (await marked()) === "3");
await strip(3).locator(".scribble").click({ modifiers: ["Control"] });
check("Ctrl can deselect the final strip", (await marked()) === "");
await strip(0).locator(".scribble").click();

// ---- The amp: the guitar's first insert (#382) ------------------------------------------------
let inserts = await json("api/inserts");
const amp0 = inserts.tracks[0][0];
const bars = (i) => strip(i).locator(".clip-led i").count();
check("mono guitar and stereo drums use their own layouts even before playback", (await bars(0)) === 1 && (await bars(3)) === 2);
check("the demo guitar's rack starts with the amp", (await rack.locator(".rack-name").first().textContent()) === "Taktloft Amp");
check("the player has it, with the preset's settings", amp0?.format === "built-in" && amp0.amp?.preset === "crunch" && amp0.amp.gain === amp0.amp.defaults.gain, amp0);
const sounds = await json("api/sounds");
check("the guitar plays its DI into it", sounds.tracks[0].plays === "guitar" && sounds.tracks[0].amp === undefined, sounds.tracks[0]);
check("the DI/Amp switch is gone", (await page.locator(".amp-switch").count()) === 0);

await rack.locator(".rack-name").first().click();
await page.waitForSelector(".amp-panel .amp-knob");
check("its name opens the amp's settings", (await page.locator(".amp-panel .knob[role=slider]").count()) === 5);
check("the panel shows the preset", (await page.locator(".amp-panel select").inputValue()) === "crunch");
const gainKnob = page.locator('.amp-panel [data-knob="gain"] .knob');
const ampOf = async () => (await json("api/inserts")).tracks[0][0].amp;
const gain = (await ampOf()).gain;
await gainKnob.focus();
await gainKnob.press("ArrowUp");
await poll(async () => (await json("api/inserts")).tracks[0][0].amp.gain !== gain, { timeout: 5000 });
check("an arrow key turns Gain up", (await ampOf()).gain === gain + 0.5, await ampOf());
check("the knob shows its value", (await page.locator('.amp-panel [data-knob="gain"] .amp-knob-value').textContent()) === (gain + 0.5).toFixed(1));
await gainKnob.press("End");
await page.waitForTimeout(300);
check("End turns it all the way up", (await ampOf()).gain === 10);
await page.evaluate(() => window.taktloft.editorApi.run("undo"));
await poll(async () => (await json("api/inserts")).tracks[0][0].amp.gain === gain + 0.5, { timeout: 5000 });
check("undo takes one step back", (await ampOf()).gain === gain + 0.5, await ampOf());
await page.waitForFunction((g) => document.querySelector('.amp-panel [data-knob="gain"] .amp-knob-value')?.textContent === g, (gain + 0.5).toFixed(1)).catch(() => {});
check("and the panel follows", (await page.locator('.amp-panel [data-knob="gain"] .amp-knob-value').textContent()) === (gain + 0.5).toFixed(1));
await gainKnob.dblclick();
await page.waitForTimeout(300);
check("a double-click goes back to the preset's value", (await ampOf()).gain === gain);

// A drag: the amp follows; letting go is one undo step from where it started.
const treble = (await ampOf()).treble;
const box = await page.locator('.amp-panel [data-knob="treble"] .knob').boundingBox();
await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
await page.mouse.down();
for (let y = 1; y <= 5; y++) await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 - y * 10);
await page.mouse.up();
await page.waitForTimeout(400);
const dragged = (await ampOf()).treble;
check("dragging a knob up turns it up", dragged > treble, { treble, dragged });
await page.evaluate(() => window.taktloft.editorApi.run("undo"));
await page.waitForTimeout(400);
check("undo takes the whole drag back", (await ampOf()).treble === treble, await ampOf());

await page.locator(".amp-panel select").selectOption("clean");
await page.waitForTimeout(400);
let amp = await ampOf();
check("another preset sets its own knobs", amp.preset === "clean" && amp.gain === amp.defaults.gain && amp.gain !== gain, amp);
await page.evaluate(() => window.taktloft.editorApi.run("undo"));
await page.waitForTimeout(400);
check("undo brings the preset back", (await ampOf()).preset === "crunch");
await page.keyboard.press("Escape");
await page.waitForTimeout(200);
check("Escape closes the panel", (await page.locator(".amp-panel").count()) === 0);

await rack.locator(".rack-power").first().click();
await page.waitForFunction(() => document.querySelector('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot')?.classList.contains("bypassed"));
check("the power button bypasses the amp", (await json("api/inserts")).tracks[0][0].bypass === true);
await rack.locator(".rack-power").first().click();
await page.waitForFunction(() => !document.querySelector('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot')?.classList.contains("bypassed"));
await rack.locator(".rack-slot").first().hover();
await rack.locator(".rack-remove").first().click();
await page.waitForFunction(() => document.querySelectorAll('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot').length === 0);
check("× removes the amp", (await json("api/inserts")).tracks[0].length === 0);
await rack.locator(".rack-add").click();
await page.waitForFunction(() => document.querySelector(".insert-popover .picker-item") !== null, null, { timeout: 15000 });
check("the amp is first in the + list", (await page.locator(".insert-popover .picker-name").first().textContent()) === "Taktloft Amp");
await page.locator(".insert-popover .picker-search").fill("taktloft amp");
await page.locator(".insert-popover .picker-search").press("Enter");
await page.waitForFunction(() => document.querySelectorAll('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot').length === 1, null, { timeout: 15000 });
amp = (await json("api/inserts")).tracks[0][0];
check("+ adds it again, with the track's preset", amp?.amp?.preset === "crunch", amp);

// ---- Plugins ----------------------------------------------------------------------------------
await rack.locator(".rack-add").click();
await page.waitForSelector(".insert-popover .picker-search");
await page.waitForFunction(() => document.querySelector(".insert-popover .picker-item") !== null, null, { timeout: 15000 });
check("+ opens the plugin search", await page.locator(".insert-popover .picker-item").first().isVisible());
await page.locator(".insert-popover .picker-search").fill("test gain");
await page.locator(".insert-popover .picker-search").press("Enter");
await page.waitForFunction(() => document.querySelectorAll('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot').length === 2, null, { timeout: 15000 });
check("Enter adds the plugin and the popover closes", (await page.locator(".insert-popover").count()) === 0);
check("the rack shows it after the amp", (await rack.locator(".rack-name").nth(1).textContent()) === "Taktloft Test Gain");
inserts = await json("api/inserts");
check("the stereo insert opens two real meter bars", (await bars(0)) === 2 && (await strip(0).locator(".meter-canvas").evaluate((el) => el.clientWidth)) === 18);
check("the player has it on track 1", inserts.tracks[0].length === 2 && inserts.tracks[0][1].name === "Taktloft Test Gain", inserts.tracks[0]);

await rack.locator(".rack-power").nth(1).click();
await page.waitForFunction(() => document.querySelectorAll('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot')[1]?.classList.contains("bypassed"));
inserts = await json("api/inserts");
check("bypass recovers the mono meter", (await bars(0)) === 1);
check("the power button bypasses it", inserts.tracks[0][1].bypass === true);
await rack.locator(".rack-power").nth(1).click();
await page.waitForFunction(() => !document.querySelectorAll('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot')[1]?.classList.contains("bypassed"));

// Drag the plugin above the amp.
const before = (await json("api/inserts")).tracks[0].map((i) => i.id);
await rack.locator(".rack-slot").nth(1).dragTo(rack.locator(".rack-slot").nth(0),{targetPosition:{x:40,y:2}});
await page.waitForTimeout(500);
const after = (await json("api/inserts")).tracks[0].map((i) => i.id);
check("dragging a row moves the insert", after.join() === [before[1], before[0]].join(), { before, after });
await rack.locator(".rack-slot").first().hover();
await rack.locator(".rack-remove").first().click();
await page.waitForFunction(() => document.querySelectorAll('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot').length === 1);
check("× removes it", (await json("api/inserts")).tracks[0].length === 1);
check("the master has a rack too", (await page.locator(".master-strip .insert-rack .rack-add").count()) === 1);
check("the song now has unsaved changes", (await json("api/song")).dirty === true);
void slots;

// ---- One line across the strips, names always shown, a click on a name (#561, #527) -----------
// Track 1 gets a second insert, so the strips have 2, 1, 0 and 0: the knobs, buttons, faders,
// level fields and names still line up, at the default height and at the panel's smallest.
await rack.locator(".rack-add").click();
await page.waitForFunction(() => document.querySelector(".insert-popover .picker-item") !== null, null, { timeout: 15000 });
await page.locator(".insert-popover .picker-search").fill("test gain");
await page.locator(".insert-popover .picker-search").press("Enter");
await page.waitForFunction(() => document.querySelectorAll('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot').length === 2, null, { timeout: 15000 });
await page.waitForTimeout(200);
/** The top of each part in every strip (the master too), and whether each name is fully shown. */
const layout = () =>
  page.evaluate(() => {
    const parts = [".pan-row", ".mute-solo", ".fader-row", ".db-readout", ".scribble"];
    const console_ = document.querySelector(".console:not(.inspector-strip)").getBoundingClientRect();
    const strips = [...document.querySelectorAll(".console:not(.inspector-strip) .channel-strip")];
    const tops = Object.fromEntries(parts.map((p) => [p, strips.flatMap((s) => { const part = s.querySelector(p); return part ? [Math.round(part.getBoundingClientRect().top)] : []; })]));
    const names = strips.map((s) => {
      const r = s.querySelector(".scribble").getBoundingClientRect();
      const strip = s.getBoundingClientRect();
      return r.height >= 20 && r.bottom <= Math.min(strip.bottom, console_.bottom) + 0.5;
    });
    return { tops, names, height: Math.round(console_.height) };
  });
const inLine = (l) => Object.values(l.tops).every((tops) => tops.every((t) => Math.abs(t - tops[0]) <= 1));
let lines = await layout();
check("strips with 2, 1 and no inserts are in line", inLine(lines), lines.tops);
check("... and every name is shown", lines.names.every(Boolean), lines.names);
const mixerHeight = await page.evaluate(() => window.taktloft.dock.api.getPanel("mixer").group.height);
await page.evaluate(() => window.taktloft.dock.api.getPanel("mixer").group.api.setSize({ height: 180 }));
await page.waitForTimeout(300);
lines = await layout();
check("in the smallest panel the strips are still in line", inLine(lines), lines);
check("... and every name is still shown", lines.names.every(Boolean), lines);
await page.evaluate((height) => window.taktloft.dock.api.getPanel("mixer").group.api.setSize({ height }), mixerHeight);
await rack.locator(".rack-slot").nth(1).hover();
await rack.locator(".rack-remove").nth(1).click();
await page.waitForFunction(() => document.querySelectorAll('.console:not(.inspector-strip) .channel-strip[data-track="0"] .rack-slot').length === 1);

// A click on a track's name: the cursor goes to that track and the Edit panel shows its Track tab.
await page.evaluate(() => (window.taktloft.dock.show("inspector"), window.taktloft.dock.show("mixer")));
await page.locator('.edit-tabs [id="edit-tab-note"]').click();
await strip(2).locator(".scribble").click();
await page.waitForTimeout(400);
const named = await page.evaluate(() => ({
  cursor: window.taktloft.editorApi.cursorAt()?.track,
  tab: document.querySelector('[id="edit-tab-track"]')?.getAttribute("aria-selected"),
}));
check("a click on a strip's name puts the cursor on its track", named.cursor === 2, named);
check("... and shows the Edit panel's Track tab", named.tab === "true", named);
check("... and marks the strip", (await strip(2).locator(".scribble").getAttribute("aria-current")) === "true");
await strip(0).locator(".scribble").click();
await page.waitForTimeout(300);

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
await poll(async () => (await json("api/mixer")).tracks[1].mute, { timeout: 5000 });
let mixer = await json("api/mixer");
check("M mutes the track", mixer.tracks[1].mute === true, { mixer: mixer.tracks[1], pressed: await page.locator('.ov-track[data-track="1"] .mix-toggle.mute').getAttribute("aria-pressed") });
check("a click on a drum bar leaves the overview in front", await page.locator(".overview .ov-track").first().isVisible());
await page.locator(".dv-tab", { hasText: "Mixer" }).click();
check("the mixer's M follows", (await strip(1).locator(".mix-toggle.mute").getAttribute("aria-pressed")) === "true");
await page.locator(".dv-tab", { hasText: "Track overview" }).click();
await page.waitForSelector(".overview .ov-track");
await page.locator('.ov-track[data-track="1"] .track-volume').fill("-12");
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
