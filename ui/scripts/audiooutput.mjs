// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The audio output in the settings (#203) in a real browser, on pretend devices: the devices
// and the buffer sizes to choose from, the test sound, another device while the music plays, a
// device that is unplugged (a message, the music goes on on the default) and plugged in again,
// and the choice after a reload.
//
//   node scripts/audiooutput.mjs [URL]
//
// Needs `tools/devserver --demo --fake-audio`.

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

const DEVICE = "#setting-outputDevice";
const BUFFER = "#setting-outputBuffer";
const openAudio = async () => {
  if (!(await page.isVisible(".settings"))) await page.click("#settings");
  await page.waitForSelector(".settings");
  await page.click('.settings .style-nav button:has-text("Audio")');
  await page.waitForFunction((s) => document.querySelector(s)?.options.length > 2, DEVICE, { timeout: 10000 });
};
const options = (select) => page.$$eval(`${select} option`, (os) => os.map((o) => o.textContent));
const output = async () => (await fetch(new URL("api/audio-output", url))).json();
const plug = (there) => fetch(new URL(`api/fake-audio?unplug=${there ? 0 : 1}`, url), { method: "POST" });
const body = () => page.evaluate(() => document.body.innerText);
const says = (text) => page.waitForFunction((t) => document.body.innerText.includes(t), text, { timeout: 5000 }).then(() => true, () => false);
/** The seconds of the song that play, once they moved on. */
async function playsOn() {
  let last = Infinity;
  for (let i = 0; i < 100; i++) {
    const { seconds } = await (await fetch(new URL("api/playback", url))).json();
    if (seconds > last) return seconds;
    last = seconds ?? Infinity;
    await page.waitForTimeout(50);
  }
  return null;
}
const choose = async (label) => {
  await page.selectOption(DEVICE, { label });
  await page.waitForTimeout(300);
};

await plug(true);
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
await openAudio();
check("the devices, the default first", (await options(DEVICE)).join("|") === "System default (Speakers)|Speakers|Headphones", await options(DEVICE));
check("the buffer sizes with their time", (await options(BUFFER)).slice(0, 4).join("|") === "Automatic|64 samples (1.3 ms)|128 samples (2.7 ms)|256 samples (5.3 ms)", await options(BUFFER));
const exclusive = async (on) => {
  await page.selectOption("#setting-outputDriver", on ? "exclusive" : "shared");
  await page.waitForTimeout(300);
  return (await output()).problem;
};
check("exclusive and shared, where the device can", !(await exclusive(true)) && !(await exclusive(false)));

await page.click("#audio-test");
await page.waitForTimeout(300);
check("the test sound plays without a message", !(await body()).includes("Can't play") && (await output()).sampleRate === 48000, await output());

await choose("Headphones");
check("another device", (await output()).sampleRate === 44100, await output());
check("the buffer's time follows its rate", (await options(BUFFER))[1] === "64 samples (1.5 ms)", await options(BUFFER));

// While the music plays.
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await page.keyboard.press("Space");
await page.waitForFunction(() => window.taktloft.app.state.playback.playing, null, { timeout: 15000 });
const before = await playsOn();
check("the music plays on it", before !== null);
check("no test sound over the music", await page.isDisabled("#audio-test"));
await choose("Speakers");
const after = await playsOn();
check("the music goes on on another device", after !== null && after > before - 0.1 && after < before + 4, { before, after });
await page.selectOption(BUFFER, "256");
await page.waitForTimeout(300);
check("and with another buffer", (await playsOn()) !== null);

await choose("Headphones");
await plug(false);
const gone = "Headphones isn’t available. Taktloft plays on Speakers until it is back.";
check("unplugged: a message", await says(gone));
check("unplugged: the music goes on", (await playsOn()) !== null);
check("the settings say so too", await page.waitForFunction((t) => document.querySelector(".output-problem")?.textContent === t, gone, { timeout: 5000 }).then(() => true, () => false), await page.textContent(".output-problem"));
await page.click("#settings");
await openAudio();
check("the chosen device stays chosen", (await options(DEVICE)).at(-1) === "Headphones (not connected)", await options(DEVICE));
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await page.keyboard.press("Space");
await page.waitForFunction(() => !window.taktloft.app.state.playback.playing);

// Plugged in again: the next play is there.
await plug(true);
await page.keyboard.press("Space");
check("plugged in again: it plays there", (await playsOn()) !== null && (await output()).sampleRate === 44100 && !(await output()).problem, await output());
await page.keyboard.press("Space");

// Kept on this computer.
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
await openAudio();
const chosen = await page.$eval(DEVICE, (s) => s.selectedOptions[0].textContent);
check("the choice is kept", chosen === "Headphones" && (await page.inputValue(BUFFER)) === "256", chosen);

check("no errors", errors.length === 0, errors);
await browser.close();
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed}/${results.length} passed`);
process.exit(failed ? 1 : 0);
