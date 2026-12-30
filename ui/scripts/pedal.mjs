// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The sustain pedal and piano fingering (#238): Shift+P and Alt+1 to Alt+5, their tiles on the
// Note tab (only for tracks that have them), undo, and the look in Page and style. Needs
// `tools/devserver` with the demo song.
//
//   node scripts/pedal.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 950 } });
page.on("pageerror", (e) => console.log("page error:", e.message));
const demo = new URL(url);
demo.searchParams.set("demo", "");
await page.goto(demo.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const inspect = () => page.evaluate(() => window.taktloft.editorApi.inspect());
const pedal = async () => (await inspect()).beats?.pedal ?? null;
const finger = async () => (await inspect()).notes?.finger ?? null;
const key = async (combo) => {
  await page.keyboard.press(combo);
  await settle();
};

const group = (id) => page.locator(`.palette-group[data-group="${id}"]`);
const tile = (id, name) => group(id).getByRole("button", { name });
/** Puts the cursor on a beat of a track. */
const goTo = async (track, bar) => {
  await page.evaluate(([t, b]) => window.taktloft.editorApi.goTo(t, b), [track, bar]);
  await settle();
  await page.evaluate(() => document.getElementById("score").focus());
};
/** Waits until `read` gives `wanted`. */
const until = async (read, wanted) => {
  for (let i = 0; i < 40; i++) {
    if ((await read()) === wanted) return true;
    await page.waitForTimeout(100);
  }
  return false;
};

// The first track of the demo song is a guitar.
await goTo(0, 0);
await page.getByRole("tab", { name: "Note", exact: true }).first().click();
check("a guitar has no pedal tiles", (await group("pedal").count()) === 0 && (await group("fingering").count()) === 0);
await page.evaluate(() => document.getElementById("score").focus());
await key("Shift+P");
check("Shift+P on a guitar changes nothing", (await pedal()) === null);
check("and says why", await until(() => page.evaluate(() => /no sustain pedal/.test(document.body.textContent)), true));

// A piano with a quarter in each of two bars.
await page.evaluate(() => window.taktloft.editorApi.set({ addTrack: { preset: "piano", name: "Keys" } }));
await settle();
const piano = (await page.evaluate(() => window.taktloft.app.state.song.tracks.length)) - 1;
await goTo(piano, 0);
await key("5");
check("a piano has the pedal's four tiles and five fingers", (await group("pedal").getByRole("button").count()) === 4 && (await group("fingering").getByRole("button").count()) === 5);

check("no pedal at first", (await pedal()) === null);
await key("Shift+P");
check("Shift+P presses it", (await pedal()) === "down");
await key("Control+z");
check("undo takes it back in one step", (await pedal()) === null);
await key("Control+Shift+z");
check("redo presses it again", (await pedal()) === "down");
check("its tile is on", await until(() => tile("pedal", /Press the pedal/).getAttribute("aria-pressed"), "true"));

await goTo(piano, 1);
await key("5");
await key("Shift+P");
check("where it is down Shift+P renews it", (await pedal()) === "change");
await key("Shift+P");
check("then lifts it", (await pedal()) === "up");
await key("Shift+P");
check("then takes the mark away", (await pedal()) === null);
await tile("pedal", /Lift the pedal/).click();
check("the tile lifts it", await until(pedal, "up"));
await tile("pedal", /Renew the pedal/).click();
check("another tile replaces the mark", await until(pedal, "change"));

await page.evaluate(() => document.getElementById("score").focus());
await key("Alt+3");
check("Alt+3 writes finger 3", (await finger()) === 3);
await key("Alt+1");
check("Alt+1 replaces it", (await finger()) === 1);
await key("Alt+1");
check("Alt+1 again removes it", (await finger()) === null);
await tile("fingering", /Finger 5/).click();
check("a tile writes a finger", await until(finger, 5));

// How it looks: lines by default, the old signs on request. The marks stay.
const look = async () => (await inspect()).stylesheet.pedalMarks;
check("the pedal is drawn with lines", (await look()) === "lines");
await page.getByRole("tab", { name: "Song", exact: true }).first().click();
await page.getByRole("button", { name: /Page and style/ }).first().click();
await page.locator('.style-nav [data-subject="notation"]').click();
const choice = page.locator('[data-setting="pedalMarks"] select');
await choice.selectOption("classic");
check("Page and style has the old signs", await until(look, "classic"));
await settle();
check("the marks stay", (await pedal()) === "change");

const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} of ${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);
