// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The tuner (#202) in a real browser, on pretend inputs: a row per string of the cursor's track,
// all strings of a strum at once with cents, arrow or ✓; the choice of the input here and in the
// settings; the messages for no input, one that is unplugged and one the system doesn't allow;
// the concert pitch; and that nothing listens or asks once the panel is closed.
//
//   node scripts/tuner.mjs [URL] [--shots DIR]
//
// Needs `tools/devserver --demo --fake-audio`. With `--shots` it saves pictures of the panel.

import { join } from "node:path";
import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shots = process.argv.includes("--shots") ? process.argv[process.argv.indexOf("--shots") + 1] : null;
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: shots ? 1.5 : 1 });
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
let asked = 0;
page.on("request", (r) => {
  if (r.url().includes("/api/tuner?")) asked++;
});
/** Changes the pretend devices; says whether something records from the interface. */
const devices = async (query = "") => (await (await fetch(new URL(`api/fake-audio?${query}`, url), { method: "POST" })).json()).recording;
const GUITAR = "40:-14,45:1,50:-2,55:21,59:3,64:-1";
await devices(`input=back&strings=${encodeURIComponent(GUITAR)}`);

const load = async () => {
  await page.goto(url);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
};
await load();

const panel = page.locator(".tuner");
const goTo = (track) => page.evaluate((t) => window.taktloft.editorApi.goTo(t, 0), track);
const names = () => panel.locator(".tuner-name").allTextContents();
const values = () => panel.locator(".tuner-value").evaluateAll((all) => all.map((v) => v.textContent.trim()));
const text = () => panel.innerText();
const shows = (what, wanted) => poll(async () => (await text()).includes(wanted), { timeout: 12000 }).then(async () => check((await text()).includes(wanted), what, await text()));
const shot = async (name) => {
  if (shots) await page.screenshot({ path: join(shots, `built-${name}.png`) });
};
/** Waits until every string but `missing` has a value, and reads the cents. */
async function cents(count) {
  await poll(async () => (await values()).filter(Boolean).length === count, { timeout: 25000 });
  return (await values()).map((v) => Number.parseInt(v.replace("−", "-"), 10));
}
const near = (now, wanted) => now.length === wanted.length && now.every((c, i) => Math.abs(c - wanted[i]) <= 2);

// ---- Opening ------------------------------------------------------------------------------------

check(!(await devices()) && asked === 0, "closed: nothing listens and nobody asks");
await page.click('#rail [data-panel="tuner"]');
await panel.waitFor();
check((await names()).join(" ") === "E4 B3 G3 D3 A2 E2", "a row per string, the highest at the top", await names());
await shows("the tuning's name", "Standard");
await shows("nothing heard yet", "Nothing heard yet");
await shot("input");

// ---- Tuning -------------------------------------------------------------------------------------

const labels = () => page.$$eval("#tuner-input option", (os) => os.map((o) => o.textContent.trim()));
const inputs = "No input|System default (Microphone)|Microphone|USB interface, input 1|USB interface, input 2";
// The devices come in after the panel.
await poll(async () => (await labels()).join("|") === inputs, { timeout: 5000 });
const pressed = () => page.getAttribute("#tuner-one", "aria-pressed");
check((await pressed()) === "true", "one string at a time to begin with");
await page.click("#tuner-one");
check((await pressed()) === "false", "a click, and it listens for all");
check((await labels()).join("|") === inputs, "the inputs to choose from", await labels());
await page.selectOption("#tuner-input", { label: "USB interface, input 1" });
let now = await cents(6);
check(near(now, [-1, 3, 21, -2, 1, -14]), "all strings of a strum at once, with their cents", now);
const said = await values();
check(/21 ↓ down$/.test(said[2]) && /14 ↑ up$/.test(said[5]) && said[0].endsWith("✓"), "arrows, words and ✓ say it without colour", said);
check((await panel.locator(".tuner-string").nth(2).getAttribute("aria-label")).startsWith("G3: +2"), "a row has a name for screen readers");
check((await page.evaluate(() => document.querySelector(".tuner-level span").offsetWidth)) > 0, "the level moves");
check(await devices(), "the input is open");
await shot("play");

await devices(`strings=${encodeURIComponent("40:0,45:1,50:-2,55:2,59:3,64:-1")}`);
await poll(async () => (await values()).every((v) => v.endsWith("✓")), { timeout: 20000 });
check((await values()).every((v) => v.endsWith("✓")), "tuned: ✓ everywhere", await values());

await devices("strings=45:12");
await page.click("#tuner-one");
await poll(async () => (await cents(1))[4] === 12, { timeout: 15000 });
now = await values();
check(/^\+1[123] ↓/.test(now[4]) && now.filter(Boolean).length === 1, "one string: only the one that is played", now);
await shot("one");
await load();
await panel.waitFor();
check((await pressed()) === "true", "it is remembered");
await page.click("#tuner-one");

// ---- The track ----------------------------------------------------------------------------------

await goTo(2);
await poll(async () => (await names()).join(" ") === "G2 D2 A1 E1");
check((await names()).join(" ") === "G2 D2 A1 E1", "the bass has its own strings", await names());
await devices(`strings=${encodeURIComponent("28:-9,33:2,38:12,43:0")}`);
now = await cents(4);
check(near(now, [0, 12, 2, -9]), "and they are heard", now);
await goTo(3);
await page.waitForTimeout(400);
check((await names()).length === 4, "a drum track keeps the strings before it");
await goTo(0);
await devices(`strings=${encodeURIComponent(GUITAR)}`);
await cents(6);

// ---- The concert pitch --------------------------------------------------------------------------

check((await text()).includes("A\u00a0=\u00a0440\u00a0Hz"), "the concert pitch is shown", await text());
await page.click("#tuner-reference");
await page.waitForSelector('[data-setting-control="tunerReference"]');
await page.evaluate(() => window.taktloft.settings.setSetting("tunerReference", 444));
await poll(async () => Math.abs((await cents(6))[1] - (3 - 15.7)) <= 2, { timeout: 15000 });
now = await cents(6);
check(Math.abs(now[1] - -13) <= 2, "another concert pitch moves every string", now);
check((await page.$$eval("#setting-inputDevice option", (os) => os.length)) === 5, "the settings have the same inputs");
await page.evaluate(() => window.taktloft.settings.setSetting("tunerReference", 440));
await page.click("#settings");

// ---- What goes wrong ----------------------------------------------------------------------------

await devices("input=unplugged");
await shows("unplugged: a message", "USB interface, input 1 isn’t connected. The tuner listens again when it is back.");
await poll(async () => (await page.$$eval("#tuner-input option", (os) => os.at(-1).textContent.trim())).endsWith("(not connected)"));
check((await page.$eval("#tuner-input", (s) => s.selectedOptions[0].textContent.trim())) === "USB interface, input 1 (not connected)", "it stays chosen");
await devices("input=back");
await cents(6);
check((await panel.locator(".tuner-problem").textContent()) === "", "plugged in again: it goes on");
await devices("input=denied");
await shows("not allowed: a message", "isn’t allowed to listen");
await shot("denied");
await devices("input=back");
await page.selectOption("#tuner-input", { label: "No input" });
await shows("no input: a message", "No input is chosen");
check(!(await devices()), "and nothing listens");
await page.selectOption("#tuner-input", { label: "USB interface, input 1" });
await cents(6);

// ---- Closing ------------------------------------------------------------------------------------

await page.evaluate(() => window.taktloft.app.actions.focusScore());
await page.keyboard.press("F10");
await page.waitForTimeout(200);
await page.keyboard.press("F10");
await panel.waitFor({ state: "detached" }).catch(() => {});
await poll(async () => !(await devices()));
check(!(await devices()), "closed: the input is closed");
const before = asked;
await page.waitForTimeout(500);
check(asked === before, "and nobody asks any more", asked - before);
await page.keyboard.press("F10");
await panel.waitFor();
check((await page.$eval("#tuner-input", (s) => s.selectedOptions[0].textContent.trim())) === "USB interface, input 1", "F10 shows it again, with the same input");

// ---- Other sizes --------------------------------------------------------------------------------

const setting = (id, value) => page.evaluate(([id, value]) => window.taktloft.settings.setSetting(id, value), [id, value]);
/** The rows and values that are not wholly inside the panel, with their sizes. */
const cutOff = () =>
  panel.evaluate((root) => {
    const room = root.getBoundingClientRect();
    const px = (b) => [b.left, b.top, b.right, b.bottom].map(Math.round);
    return [...root.querySelectorAll(".tuner-string, .tuner-value")].flatMap((e) => {
      const b = e.getBoundingClientRect();
      const inside = b.left >= room.left - 1 && b.right <= room.right + 1 && b.top >= room.top - 1 && b.bottom <= room.bottom + 1;
      if (inside && e.scrollWidth <= e.clientWidth + 1) return [];
      return [{ class: e.className, text: e.textContent, box: px(b), panel: px(room), content: e.scrollWidth, width: e.clientWidth }];
    });
  });
async function size(name, width, height, uiSize = 100, theme = "light") {
  await setting("theme", theme);
  await setting("uiSize", uiSize);
  await page.setViewportSize({ width, height });
  // Too small for the docks, the panel is a sheet. The window hears of its size a little later,
  // and then puts the open panels away.
  const small = width < 700 || uiSize === 200;
  await page.waitForFunction((s) => (document.body.dataset.compact === "true") === s, small, { timeout: 10000 });
  await page.evaluate(() => window.taktloft.dock.show("tuner", false));
  await page.waitForFunction(() => document.querySelector(".tuner")?.clientWidth > 0, null, { timeout: 10000 });
  await cents(6);
  // The panel changes its layout a frame after its size.
  await poll(async () => (await cutOff()).length === 0, { timeout: 10000 });
  const cut = await cutOff();
  check(cut.length === 0, `${name}: every string can be read`, cut);
  await shot(name);
}
await size("dark", 1440, 900, 100, "dark");
await size("small", 800, 600);
await size("small-80", 1440, 900, 80);
await size("large-200", 1440, 900, 200);
await size("tiny-320", 320, 256);
await page.click("#tuner-options");
check((await page.locator("#tuner-options-menu").innerText()).includes("USB interface, input 2"), "the smallest sheet has the inputs in a menu");
check((await page.locator("#tuner-options-menu").innerText()).includes("One string"), "and the switch");
await page.keyboard.press("Escape");

check(errors.length === 0, "no page errors", errors);
await browser.close();
console.log(failed ? `${failed} checks failed` : "all checks passed");
process.exit(failed ? 1 : 0);
