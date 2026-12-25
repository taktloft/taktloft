// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The status bar (issue #723) in a real browser: the overview follows the cursor, the
// selection and edits; the tips follow the mouse, then the focus, then the score; the
// settings choose the fields and switch the tips off; a narrow window keeps every field
// reachable.
//
//   node scripts/statusbar.mjs [URL]
//
// Needs `tools/devserver` with the demo song (a fresh one: the test edits the song). With
// SHOTS=<dir> it also writes screenshots there.

import { launchBrowser, settingsTopic } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shots = process.env.SHOTS;
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: shots ? 2 : 1 });
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

async function ready() {
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await page.waitForSelector(".status-field");
}

const fields = () =>
  page.evaluate(() => Object.fromEntries([...document.querySelectorAll(".status-field:not([hidden])")].map((f) => [f.dataset.field, f.textContent])));
const tip = () => page.evaluate(() => ({ context: document.getElementById("tip").dataset.context, text: document.getElementById("tip").textContent }));
const barText = () => page.locator("#statusbar").innerText();

/** Waits until the fields say what `test` expects; the last fields either way. */
async function fieldsWhen(test) {
  const until = Date.now() + 5000;
  let now = await fields();
  while (!test(now) && Date.now() < until) {
    await page.waitForTimeout(50);
    now = await fields();
  }
  return now;
}

async function shot(name) {
  if (shots) await page.screenshot({ path: `${shots}/${name}.png` });
}

const demo = new URL(url);
demo.searchParams.set("demo", "");
await page.goto(demo.href);
await ready();
await page.evaluate(() => localStorage.clear());
await page.reload();
await ready();
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await page.mouse.move(700, 300);

// ---- The overview -------------------------------------------------------------------------

let now = await fields();
check("the overview says where the cursor is", /^Bar 1 of \d+$/.test(now.bar) && /^Beat 1 of \d+$/.test(now.beat), now);
check("track, note, value and voice", !!now.track && /^String \d/.test(now.note) && /note/.test(now.value) && now.voice === "Voice 1", now);
check("bar fill is off by default", now.fill === undefined, now);
check("no +n button where everything fits", !(await page.isVisible(".status-more")));
check("no performance readouts", !/ms|Engine|First page|Latency/.test(await barText()), await barText());
check("the score's tips", (await tip()).context === "fretted" && /type a fret/.test((await tip()).text), await tip());
await shot("cursor");

await page.keyboard.press("ArrowRight");
now = await fieldsWhen((f) => f.beat?.startsWith("Beat 2 "));
check("it follows the cursor", now.beat.startsWith("Beat 2 "), now);

await page.keyboard.press("3");
now = await fieldsWhen((f) => /fret 3 /.test(f.note ?? ""));
check("it follows an edit", /fret 3 \([A-G]#?\d\)/.test(now.note), now);

await page.keyboard.press("Shift+ArrowRight");
now = await fieldsWhen((f) => f.beats === "Beats 2");
check("a selection is counted", /^Bars 1 \(\d+\)$/.test(now.bars) && now.beats === "Beats 2" && /^Notes \d+$/.test(now.notes), now);
check("its tracks, range and length", now.tracks === "Tracks 1" && /^Range [A-G]/.test(now.range) && /^Length \d+:\d\d$/.test(now.length), now);
check("marked as a selection", (await page.locator(".status-selection").innerText()) === "Selection");
check("the selection's tips", (await tip()).context === "selection" && /copy/.test((await tip()).text), await tip());
await shot("selection");
await page.keyboard.press("Escape");
await fieldsWhen((f) => !!f.bar);

// ---- Tips where the mouse and the focus are -----------------------------------------------

await page.hover(".ov-name >> nth=0");
check("over a track's name", (await tip()).context === "overviewName", await tip());
// The mixer is the second tab under the track overview.
await page.evaluate(() => window.taktloft.dock.show("mixer"));
await page.waitForSelector(".console .fader-input");
await page.hover(".console .fader-input >> nth=0");
check("over a fader", (await tip()).context === "fader" && /Right-click to type a value/.test((await tip()).text), await tip());
await shot("fader");
await page.hover(".console .knob >> nth=0");
check("over a knob", (await tip()).context === "knob" && /double-click to centre/.test((await tip()).text), await tip());
await page.mouse.move(700, 300);
check("back over the score", (await tip()).context === "fretted", await tip());
await page.focus(".console .fader-input >> nth=0");
check("a focused fader takes the arrows", (await tip()).context === "faderKeys" && /↑ ↓ set the fader/.test((await tip()).text), await tip());

// The keys each tip names have to work on the focused control.
const faderValue = () => page.evaluate(() => document.querySelector(".console .fader-input").getAttribute("aria-valuenow"));
const was = await faderValue();
await page.keyboard.press("ArrowDown");
check("and the arrow moves it", (await faderValue()) !== was, [was, await faderValue()]);
await page.keyboard.press("ArrowUp");
await page.focus(".console .knob >> nth=0");
check("a focused pan knob", (await tip()).context === "panKeys" && /← → set the pan/.test((await tip()).text), await tip());
await page.evaluate(() => window.taktloft.dock.show("overview"));
await page.focus(".ov-name >> nth=1");
check("a focused name in the track overview", (await tip()).context === "overviewNameKeys" && /go to the track/.test((await tip()).text), await tip());
await page.keyboard.press("Enter");
let there = await fieldsWhen((f) => !!f.track && f.track !== now.track);
check("and Enter goes there", there.track !== now.track, [now.track, there.track]);
await page.evaluate(() => window.taktloft.app.actions.focusScore());

// ---- Settings -----------------------------------------------------------------------------

await page.keyboard.press("Control+,");
await page.waitForSelector(".settings");
await page.focus("#setting-language");
check("no tip while typing goes into a field", (await tip()).text === "", await tip());
await settingsTopic(page, "statusbar");
await shot("settings");
check("a checkbox per field", (await page.locator('[id^="setting-status"]').count()) === 14, await page.locator('[id^="setting-status"]').count());
await page.click("#setting-statusVoice");
await page.click("#setting-statusFill");
now = await fieldsWhen((f) => !!f.fill);
check("a field can be switched off and on", now.voice === undefined && /^Bar fill .+ of \d+\/\d+$/.test(now.fill), now);
await page.click("#setting-statusTips");
check("the tips can be hidden", (await tip()).text === "", await tip());
await page.reload();
await ready();
now = await fields();
check("both are remembered", now.voice === undefined && !!now.fill && (await tip()).text === "", now);
// Closed first: a layout saved late, after the clearing, would bring the settings back.
await page.evaluate(() => window.taktloft.dock.hide("settings"));
await page.evaluate(() => localStorage.clear());
await page.reload();
await ready();
await page.evaluate(() => window.taktloft.app.actions.focusScore());

// ---- Little room --------------------------------------------------------------------------

// The narrowest Desk layout (below it, the compact layout hides the bar), a long message and
// all seven of the cursor's fields.
await page.evaluate(() => window.taktloft.settings.setSetting("statusFill", true));
await page.setViewportSize({ width: 720, height: 700 });
const message = "Opened a song with a very long name, which takes its room in the status bar.taktloft";
await page.evaluate((text) => (document.getElementById("status").textContent = text), message);
await page.waitForSelector(".status-more:not([hidden])");
const inside = await page.evaluate(() => {
  const bar = document.getElementById("statusbar").getBoundingClientRect();
  return ["status", "overview-fields"].every((id) => {
    const r = document.getElementById(id).getBoundingClientRect();
    return r.left >= bar.left - 1 && r.right <= bar.right + 1;
  });
});
check("nothing is pushed out of the bar", inside);
check("a cut-off message can still be read", (await page.getAttribute("#status", "title")) === message);
check("the bar number stays", !!(await fields()).bar, await fields());
const tipWidth = await page.evaluate(() => document.getElementById("tip").offsetWidth);
check("the tip keeps its room", tipWidth >= 180, tipWidth);
await shot("narrow");
await page.click(".status-more");
const listed = await page.locator(".status-all-row").count();
check("+n lists every field", listed === 7, listed);
await shot("narrow-all");
await page.keyboard.press("Escape");
check("Escape closes the list", (await page.locator(".status-all").count()) === 0);

check("no page errors", errors.length === 0, errors);
await browser.close();
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed}/${results.length} passed`);
process.exit(failed ? 1 : 0);
