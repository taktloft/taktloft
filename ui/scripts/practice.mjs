// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Practising: the speed in percent and BPM, also while the music plays (#199), the speed
// trainer (#198), the count-in, the beat lights and the countdown (#201), and what is remembered
// per song and per user. Needs `tools/devserver --demo --fake-audio`.
//
//   node scripts/practice.mjs [URL] [--shots DIR]

import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { fileChoosers, launchBrowser, needPlayer, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shots = process.argv.includes("--shots") ? process.argv[process.argv.indexOf("--shots") + 1] : null;
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

let failures = 0;
function check(ok, what, got) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || got === undefined ? "" : ` (${JSON.stringify(got)})`}`);
  if (!ok) failures++;
}

await needPlayer(url, browser, failures);
const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
const page = await context.newPage();
page.on("pageerror", (error) => check(false, `no error in the page: ${error}`));
const ready = async () => {
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await page.waitForFunction(() => document.querySelector(".lcd-tempo b")?.textContent !== "–", null, { timeout: 5000 });
};
const choosers = fileChoosers(page);
await page.goto(url);
await ready();
const shot = async (name) => shots && (await page.screenshot({ path: `${shots}/${name}.png` }));
const api = async (path) => await (await page.request.get(new URL(path, url).href)).json();
const playback = () => api("api/playback");
const near = (a, b) => Math.abs(a - b) < 1e-6;
const shown = () => page.locator("#speed .practice-percent").textContent();
const score = () => page.evaluate(() => document.getElementById("score").focus());
/** Waits until the engine's status is as asked. */
const until = async (what, test, timeout = 10000) => {
  let last;
  const found = await poll(async () => test((last = await playback())) && last, { timeout, every: 30 });
  check(!!found, what, last);
  return found ?? last;
};
/** Waits until the button shows this step of the trainer's three. */
const showsStep = (step) =>
  page.waitForFunction((n) => document.querySelector("#speed .practice-step")?.textContent.trim() === `${n}/3`, step, { timeout: 5000 });
const stop = async () => {
  await page.locator("#stop").click();
  await until("Stop stops", (s) => s.state === "stopped");
};

// ---- The menu and the speed ------------------------------------------------------------------

const covered = await page.evaluate(() =>
  [...document.querySelectorAll(".practice-cells .cell")]
    .filter((cell) => {
      const more = cell.querySelector(".cell-more")?.getBoundingClientRect();
      return more && more.top < cell.querySelector("small").getBoundingClientRect().bottom - 1;
    })
    .map((cell) => cell.querySelector("small").textContent),
);
check(covered.length === 0, "▾ leaves the name above it free", covered);
check((await shown()) === "100 %", "a song starts at 100 %", await shown());
const tempo = Number(await page.locator(".lcd-tempo b").textContent());
await page.click("#speed");
const menu = page.locator("#practice-menu");
check(await menu.isVisible(), "the button opens the menu");
check((await page.getAttribute("#speed", "aria-expanded")) === "true", "and says so");
await page.click("#speed-slower");
check((await shown()) === "95 %", "− goes 5 % down", await shown());
await page.locator("#speed-value").fill("62");
await page.keyboard.press("Enter");
check((await shown()) === "62 %", "a number can be typed", await shown());
await page.click("#speed-faster");
check((await shown()) === "65 %", "+ goes to the next five", await shown());
await page.locator("#speed-value").fill("9000");
await page.keyboard.press("Enter");
check((await shown()) === "300 %", "300 % is the fastest", await shown());
await page.locator("#speed-slider").fill("60");
check((await shown()) === "60 %", "the slider sets it", await shown());
check((await page.locator(".practice-other").textContent()) === `${Math.round(tempo * 0.6)} BPM`, "the tempo is shown too");
await page.locator('#speed-unit [data-value="bpm"]').click();
check((await page.inputValue("#speed-value")) === String(Math.round(tempo * 0.6)), "in BPM it is the same speed");
await page.locator("#speed-value").fill(String(tempo / 2));
await page.keyboard.press("Enter");
check((await shown()) === "50 %", "half the tempo in BPM is 50 %", await shown());
await page.keyboard.press("Escape");
check(!(await menu.isVisible()), "Esc closes the menu");
check(await page.evaluate(() => document.activeElement?.id === "speed"), "and gives the focus back");

// ---- The speed while the music plays (#199) --------------------------------------------------

const beatOf = async () => /\w+ note/.exec(await page.locator("#statusbar").innerText())?.[0];
const note = await poll(beatOf);
/** The window hears of what the player does this much later, as on a slow computer. */
const late = (u) => /\/api\/(play|pause)$/.test(u.pathname);
await page.route(late, async (route) => {
  const response = await route.fetch();
  await new Promise((resolve) => setTimeout(resolve, 300));
  await route.fulfill({ response });
});
await score();
await page.keyboard.press("Space");
await until("it plays at the speed in BPM", (s) => s.state === "playing" && near(s.speed, 0.5));
const before = await playback();
await page.keyboard.press("+");
const faster = await until("+ is faster while it plays", (s) => s.state === "playing" && s.speed > 0.5);
check(faster.seconds >= before.seconds && faster.seconds < before.seconds + 2, "from where it is", [before.seconds, faster.seconds]);
await page.keyboard.press("-");
await until("− is slower", (s) => s.state === "playing" && s.speed < 0.5 && s.speed > 0.45);
check((await beatOf()) === note, "the note under the cursor keeps its value");
// The slider, moved quickly: the last place counts, and the music never stops.
await page.click("#speed");
await page.locator('#speed-unit [data-value="percent"]').click();
let stopped = false;
for (let percent = 50; percent <= 150; percent += 4) {
  await page.locator("#speed-slider").fill(String(percent));
  stopped ||= (await playback()).state !== "playing";
}
check(!stopped, "it plays on while the slider moves");
await until("the slider's last place is heard", (s) => near(s.speed, 1.5));
await page.keyboard.press("Escape");
await stop();
await page.evaluate(() => window.taktloft.view.selectBars(2, 3));
await page.waitForTimeout(600);
const kept = await page.evaluate(() => window.taktloft.view.selection && window.taktloft.view.loopSpan());
check(kept?.from.bar === 2 && kept.to.bar === 3, "bars selected right after Stop stay selected", kept);
await page.unroute(late);
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await poll(async () => (await beatOf()) === note, { timeout: 3000 });
await score();
await page.keyboard.press("+");
await poll(async () => (await beatOf()) !== note, { timeout: 3000 });
const shorter = await beatOf();
check(!!shorter && shorter !== note, "stopped, + makes the note shorter as ever", [note, shorter]);
check((await shown()) === "150 %", "and leaves the speed", await shown());
await page.keyboard.press("Control+z");
// Its answer takes the selection away: first that, then the bars to loop.
await page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));

// ---- The speed trainer (#198) ----------------------------------------------------------------

await page.evaluate(() => window.taktloft.view.selectBars(1, 1));
await score();
await page.keyboard.press("l");
await page.click("#speed");
const type = async (id, value) => {
  await page.locator(id).fill(String(value));
  await page.keyboard.press("Tab");
};
await type("#trainer-from", 200);
await type("#trainer-to", 300);
await type("#trainer-step", 50);
await type("#trainer-repeats", 2);
await page.waitForFunction(() => document.getElementById("trainer-hint").textContent.includes("bar 2"), null, { timeout: 5000 }).catch(() => undefined);
const hint = await page.locator("#trainer-hint").textContent();
check(/bar 2: 6 times, about \d+ seconds/.test(hint), "the menu says how often and how long", hint);
check((await page.locator(".practice-stairs rect").count()) === 3, "and shows the steps as stairs");
await page.locator("#trainer-on").focus();
await page.keyboard.press("Enter");
check(await page.isChecked("#trainer-on"), "Enter switches the trainer on");
check((await shown()) === "200 %", "the button shows its first speed", await shown());
check(await page.isDisabled("#speed-slider"), "the trainer sets the speed now");
await shot("trainer");
await page.keyboard.press("Escape");
await score();
await page.keyboard.press("Space");
const seen = [];
const last = await poll(
  async () => {
    const s = await playback();
    if (s.state !== "playing" || !s.trainer) return null;
    const now = `${s.trainer.step}: ${Math.round(s.speed * 100)}`;
    if (seen.at(-1) !== now) seen.push(now);
    return s.trainer.step === 3 && s.trainer.pass > 2 && s;
  },
  { timeout: 20000, every: 20 },
);
check(!!last && seen.join(", ") === "1: 200, 2: 250, 3: 300", "it goes through the speeds and stays at the last", seen);
check(last?.bar === 1, "in the loop", last);
const stepShown = (await page.locator("#speed .practice-step").innerText()).trim();
check(stepShown === "3/3", "the button shows the step", stepShown);
check((await page.getAttribute("#speed", "aria-label")).includes("step 3 of 3"), "also to a screen reader");
await shot("trainer-playing");
await page.keyboard.press("-");
await until("− goes one step back", (s) => s.trainer?.step === 2 && near(s.speed, 2.5));
await stop();
// From here on each step lasts long, so a busy machine doesn't miss the one it began with.
await page.click("#speed");
await type("#trainer-repeats", 20);
await page.keyboard.press("Escape");
await score();
await page.keyboard.press("Space");
await until("it plays each speed as often as asked", (s) => s.trainer?.step === 1 && s.trainer.passes === 20);
await showsStep(1);
await page.keyboard.press("+");
await until("+ goes one step on", (s) => s.trainer?.step === 2 && near(s.speed, 2.5));
await page.keyboard.press("Space");
await until("Space pauses", (s) => s.state === "stopped");
await page.keyboard.press("Space");
const resumed = await until("and goes on", (s) => s.state === "playing" && !!s.trainer);
check(resumed.trainer?.step === 2, "at the step it was", resumed.trainer);
await stop();
await score();
await page.keyboard.press("Space");
const again = await until("after Stop it plays", (s) => s.state === "playing" && !!s.trainer);
check(again.trainer?.step === 1, "from the first step", again.trainer);
await showsStep(1);
await page.keyboard.press("+");
await until("+ goes one step on again", (s) => s.trainer?.step === 2);
await showsStep(2);
await page.keyboard.press("Space");
await until("Space pauses again", (s) => s.state === "stopped");
await page.locator("#stop").click();
await page.keyboard.press("Space");
const over = await until("it plays after a pause and Stop", (s) => s.state === "playing" && !!s.trainer);
check(over.trainer?.step === 1, "from the first step too", over.trainer);
// The answer to + comes only while the music starts again after a pause: it plays on.
await showsStep(1);
let answer;
const answered = new Promise((resolve) => (answer = resolve));
const goingOn = /api\/play\?.*keep=1/;
const starting = /api\/play\?(?!.*keep=1)/;
await page.route(goingOn, async (route) => {
  const response = await route.fetch();
  await answered;
  await route.fulfill({ response });
});
await page.route(starting, async (route) => {
  const response = await route.fetch();
  answer();
  await page.waitForTimeout(300);
  await route.fulfill({ response });
});
await page.keyboard.press("+");
await until("+ is heard before it is answered", (s) => s.trainer?.step === 2);
await page.keyboard.press("Space");
await until("Space pauses at once", (s) => s.state === "stopped");
await page.keyboard.press("Space");
await until("and plays again", (s) => s.state === "playing" && !!s.trainer);
await page.waitForTimeout(700);
check((await playback()).state === "playing", "a late answer doesn't stop the music");
await page.unroute(goingOn);
await page.unroute(starting);
await stop();
await page.keyboard.press("l");

// ---- Count-in, beat lights, countdown (#201) ---------------------------------------------------

await page.click("#speed");
await page.locator("#trainer-on").click();
await page.locator("#speed-slider").fill("200");
await page.keyboard.press("Escape");
// Each control's ▾ opens its own settings, and no other's (#907).
await page.click("#metronome-more");
check((await page.isVisible("#metronome-volume")) && (await page.locator("#count-in, #speed-slider").count()) === 0, "the metronome's settings hold the metronome's alone");
await page.click("#count-in-more");
check((await page.isVisible("#count-in")) && (await page.locator("#metronome-volume, #speed-slider").count()) === 0, "the count-in's hold the count-in's alone");
await page.locator('#count-in [data-value="0"]').focus();
await page.keyboard.press("ArrowRight");
await page.keyboard.press("ArrowRight");
check((await page.getAttribute('#count-in [data-value="2"]', "aria-checked")) === "true", "the arrow keys choose two bars");
await page.keyboard.press("Escape");
await score();
await page.keyboard.press("Space");
const counts = new Set();
const lights = new Set();
await poll(
  async () => {
    const now = await page.evaluate(() => ({
      text: document.querySelector(".countdown-circle")?.innerText.replace(/\s+/g, " ") ?? null,
      light: [...document.querySelectorAll(".beat-lights i")].map((i) => i.dataset.on).indexOf("true"),
      state: window.taktloft.app.state.playback.status.state,
    }));
    if (now.text) counts.add(now.text);
    if (now.text && counts.size === 6) await shot("countdown");
    if (now.state === "playing") lights.add(now.light);
    return lights.size >= 4;
  },
  { timeout: 15000, every: 15 },
);
check([...counts].join("|") === "1 bar 1 of 2|2 bar 1 of 2|3 bar 1 of 2|4 bar 1 of 2|1 bar 2 of 2|2 bar 2 of 2|3 bar 2 of 2|4 bar 2 of 2", "two bars are counted in large numbers", [...counts]);
check([0, 1, 2, 3].every((k) => lights.has(k)), "a light goes with every beat", [...lights]);
check(!(await page.isVisible(".countdown-circle")), "the countdown is gone when the music plays");
await stop();
check((await page.locator(".beat-lights").count()) === 0, "stopped, there are no lights");
await page.click("#metronome-more");
await page.locator("#beat-lights-on").click();
await page.click("#count-in-more");
await page.locator("#countdown-on").click();
await page.locator("#count-in-silent").check();
await page.keyboard.press("Escape");
await score();
await page.keyboard.press("Space");
await until("it counts in silently", (s) => s.state === "countIn");
await page.waitForFunction(() => window.taktloft.app.state.playback.status.state === "countIn");
check((await page.locator(".countdown-circle, .beat-lights").count()) === 0, "without lights and numbers if they are off");
// The metronome while it plays.
await page.click("#metronome-toggle");
await until("the metronome's button counts in again", (s) => s.state === "countIn");
await stop();
// The count-in's button (#826): off, and on again with its two bars.
const bars = () => page.evaluate(() => Number(localStorage.getItem("countIn")));
check(await page.isChecked("#count-in-on"), "the count-in's button is on");
await page.click("#count-in-toggle");
check((await bars()) === 0 && !(await page.isChecked("#count-in-on")), "a click switches the count-in off", await bars());
await page.click("#count-in-toggle");
check((await bars()) === 2 && (await page.isChecked("#count-in-on")), "another on again with its bars", await bars());
await page.click("#count-in-more");
await page.click('#count-in [data-value="0"]');
check(!(await page.isChecked("#count-in-on")), "Off in the menu switches the button off");
await page.click('#count-in [data-value="2"]');
check(await page.isChecked("#count-in-on"), "a number in the menu switches it on");
await page.keyboard.press("Escape");

// ---- What is remembered -------------------------------------------------------------------------

await page.waitForTimeout(700);
await page.reload();
await ready();
check((await shown()) === "200 %", "the song keeps its speed", await shown());
check(await page.isChecked("#metronome"), "the user keeps the metronome");
await page.click("#count-in-more");
check((await page.getAttribute('#count-in [data-value="2"]', "aria-checked")) === "true", "the count-in");
check(await page.isChecked("#count-in-silent"), "that it is silent");
check(!(await page.isChecked("#countdown-on")), "the numbers");
await page.click("#metronome-more");
check(!(await page.isChecked("#beat-lights-on")), "the lights");
await page.click("#speed");
check((await page.inputValue("#trainer-from")) === "200", "the song keeps its trainer");
await page.locator("#speed-slider").dblclick();
check((await shown()) === "100 %", "a double-click on the slider goes back to 100 %", await shown());
await page.keyboard.press("Escape");
const data = await api("api/song-data").catch(() => null);
if (data) check(typeof data === "object", "the song's data is an object");
// Another song has its own speed, or the one from the settings.
await page.evaluate(() => window.taktloft.settings.setSetting("speed", 80));
await page.locator(".song-tab-new").click();
await page.waitForFunction(() => document.querySelector("#speed .practice-percent")?.textContent === "80 %", null, { timeout: 8000 }).catch(() => undefined);
check((await shown()) === "80 %", "a new song has the speed from the settings", await shown());

// ---- A pickup bar, a simile sign and fermatas (#399, #179, #175) ----------------------------------

const file = join(dirname(fileURLToPath(import.meta.url)), "../../docs/testing/m06/files/time.tlft");
await score();
const chooser = choosers.next();
await page.keyboard.press("Control+o");
await (await chooser).setFiles(file);
const tracks = () => page.evaluate(() => window.taktloft.view.system?.tracks.map((t) => t.name).join());
const opened = await poll(async () => (await tracks()) === "Guitar,Bass", { timeout: 15000 });
check(!!opened, "the example song opens");
await ready();
await page.evaluate(() => {
  const { setSetting } = window.taktloft.settings;
  for (const [id, value] of Object.entries({ metronome: true, countIn: 1, silentCountIn: false, countdown: true, beatLights: true })) setSetting(id, value);
});
/** Plays from bar `from` (its index) until bar `to` and notes the engine's and the page's beats. */
async function watched(from, to) {
  await page.evaluate((bar) => window.taktloft.editorApi.goTo(0, bar), from);
  await score();
  await page.keyboard.press("Space");
  const found = { numbers: [], beats: [] };
  const add = (list, value) => value !== list.at(-1) && list.push(value);
  await poll(
    async () => {
      const now = await page.evaluate(() => {
        const { status } = window.taktloft.app.state.playback;
        const light = [...document.querySelectorAll(".beat-lights i")].findIndex((i) => i.dataset.on === "true") + 1;
        return { state: status.state, bar: status.bar, light, number: document.querySelector(".countdown-circle b")?.textContent };
      });
      if (now.state === "countIn" && now.number) add(found.numbers, now.number);
      if (now.state === "playing" && now.bar < to && now.light > 0) add(found.beats, `${now.bar}:${now.light}`);
      return now.state === "playing" && now.bar >= to;
    },
    { timeout: 30000, every: 15 },
  );
  await stop();
  return { numbers: found.numbers.join(" "), beats: found.beats.join(" ") };
}
const start = await watched(0, 3);
check(start.numbers === "1 2 3 4 1 2 3", "the count goes on until the pickup's beat", start);
check(start.beats === "0:4 1:1 1:2 1:3 1:4 2:1 2:2 2:3 2:4", "the pickup is beat 4, and the bar with the sign has its beats", start);
const held = await watched(7, 8);
check(held.numbers === "1 2 3 4" && held.beats === "7:1 7:2 7:3 7:4", "a bar with a fermata has its four beats", held);
await page.evaluate(() => window.taktloft.view.selectBars(0, 1));
await score();
await page.keyboard.press("l");
await page.click("#speed");
const named = await poll(async () => (await page.locator("#trainer-hint").textContent()).includes("bars 0–1"), { timeout: 5000 });
check(!!named, "the menu numbers the bars as the score does", await page.locator("#trainer-hint").textContent());

await context.close();
await browser.close();
console.log(failures === 0 ? "practice checks passed" : `${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
