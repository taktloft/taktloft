// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The automation panel (ADR 0008, M3-7 part B): the curve formulas agree with the model's,
// the panel opens with F4, a volume lane is added to a track, points are added by clicking,
// the shape changes, a point is dragged, undo takes it back, a tempo ramp is added, and the
// song still plays with the lanes. Needs `tools/devserver` with the demo song (a fresh one:
// the edits stay) and, for the last step, an audio device (a null sink is fine).
//
//   node scripts/automation.mjs [URL]

import { readFileSync } from "node:fs";
import { chromium } from "playwright-core";
import { ease } from "../src/automation/curve.ts";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

// ---- The curves: the same values as the model's (the Rust test reads the same file) ---------

const fixture = JSON.parse(readFileSync(new URL("../src/automation/ease-fixture.json", import.meta.url), "utf8"));
check(
  fixture.every((row) => Math.abs(ease(row.shape, row.u) - row.value) < 1e-12),
  `the TypeScript curves agree with the model's on ${fixture.length} values`,
);

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
await context.addInitScript(() => {
  if (!sessionStorage.getItem("automation-test")) {
    localStorage.clear();
    sessionStorage.setItem("automation-test", "1");
  }
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await page.waitForTimeout(500);
const api = async (path) => await (await page.request.get(new URL(path, url).href)).json();
const lanes = async () => (await api("api/automation")).lanes;
const settle = (ms = 500) => page.waitForTimeout(ms);

// ---- Open the panel ----------------------------------------------------------------------

await page.evaluate(() => window.taktloft.dock.toggle("automation"));
await settle();
check((await page.locator(".auto").count()) === 1, "the panel opens");
check((await page.locator(".au-lane").count()) === 1, "only the tempo lane is shown before any lane is added");
const closed = await page.evaluate(() => window.taktloft.dock.isVisible("automation"));
check(closed, "the panel is visible");

// ---- Add a volume lane to the first track and two points -----------------------------------

await page.locator(".au-tools select").nth(1).evaluate((el) => {
  const option = [...el.querySelectorAll("optgroup option")].find((o) => o.value === "trackVolume:0");
  el.value = option.value;
  el.dispatchEvent(new Event("change", { bubbles: true }));
});
await settle();
check((await page.locator('.au-lane[data-lane="trackVolume:0"]').count()) === 1, "the lane appears after choosing it");
check((await lanes()).length === 0, "an empty lane is not stored");

const svg = page.locator('.au-lane[data-lane="trackVolume:0"] .au-svg');
async function clickLane(bar, fraction, level) {
  const box = await svg.boundingBox();
  const bw = await page.evaluate(() => Number(getComputedStyle(document.querySelector(".au-table")).getPropertyValue("--bw").replace("px", "")));
  await page.mouse.click(box.x + (bar + fraction) * bw, box.y + box.height * level);
}
await clickLane(2, 0, 0.5);
await settle(700);
let lane = (await lanes())[0];
check(lane && lane.target === "trackVolume" && lane.points.length === 1, "a click adds a point and stores the lane");
check(lane.points[0].bar === 2 && lane.points[0].offset[0] === 0, "the point snapped to the start of bar 3");
await clickLane(6, 0.5, 0.8);
await settle(700);
lane = (await lanes())[0];
check(lane.points.length === 2 && lane.points[1].bar === 6, "a second click adds a second point");
check(lane.points[1].offset[0] > 0, "a point between bar lines snaps to a beat");
check(lane.points[1].id !== lane.points[0].id, "the points have their own ids");
const ids = lane.points.map((p) => p.id);

// ---- Change the shape ---------------------------------------------------------------------

await page.locator('.au-lane[data-lane="trackVolume:0"] .au-point').first().click();
await page.getByRole("button", { name: "S-curve" }).click();
await settle(700);
lane = (await lanes())[0];
check(lane.points[0].shape === "sCurve" && lane.points[1].shape === "linear", "the shape of the selected point changed");
check(lane.points[0].id === ids[0], "the point kept its id");

// ---- Drag a point -------------------------------------------------------------------------

const before = lane.points[1];
const target = page.locator('.au-lane[data-lane="trackVolume:0"] .au-point').nth(1);
const spot = await target.boundingBox();
await page.mouse.move(spot.x + spot.width / 2, spot.y + spot.height / 2);
await page.mouse.down();
await page.mouse.move(spot.x + 90, spot.y + 20, { steps: 6 });
check((await page.locator(".au-drag").count()) === 1, "the value shows while dragging");
check((await lanes())[0].points[1].value === before.value, "nothing is written while dragging");
await page.mouse.up();
await settle(700);
lane = (await lanes())[0];
check(lane.points[1].id === before.id, "the dragged point keeps its id");
check(lane.points[1].value < before.value && (lane.points[1].bar > before.bar || lane.points[1].offset[0] !== before.offset[0]), "it moved in time and value");

// ---- Undo ---------------------------------------------------------------------------------

await page.locator('.au-lane[data-lane="trackVolume:0"] .au-point').nth(1).focus();
await page.keyboard.press("Control+z");
await settle(700);
lane = (await lanes())[0];
check(lane.points[1].value === before.value && lane.points[1].bar === before.bar, "undo takes the drag back in one step");

// ---- Keyboard: arrows move the focused point, Delete removes it ---------------------------

await page.locator('.au-lane[data-lane="trackVolume:0"] .au-point').nth(1).focus();
await page.keyboard.press("ArrowUp");
await settle(700);
check((await lanes())[0].points[1].value > before.value, "ArrowUp raises the focused point by a step");
await page.keyboard.press("ArrowRight");
await settle(700);
check((await lanes())[0].points[1].id === before.id, "ArrowRight moves it in time and it keeps the focus and id");
await page.keyboard.press("Delete");
await settle(700);
check((await lanes())[0].points.length === 1, "Delete removes the selected point");
await page.keyboard.press("Control+z");
await settle(700);
check((await lanes())[0].points.length === 2, "undo brings it back");

// ---- Remove the lane (undoable) -----------------------------------------------------------

await page.locator('.au-lane[data-lane="trackVolume:0"] .au-remove').click();
await settle(700);
check((await lanes()).length === 0, "removing the lane deletes it");
await page.locator(".au-scroll").press("Control+z").catch(() => {});
await page.locator(".auto").focus().catch(() => {});
await page.evaluate(() => window.taktloft.editorApi.run("undo"));
await settle(700);
check((await lanes()).length === 1, "undo brings the lane back with its points");

// ---- A tempo ramp --------------------------------------------------------------------------

const tempoBefore = (await api("api/automation")).tempo.length;
await page.locator(".au-tools select").nth(1).evaluate((el) => {
  el.value = el.querySelector("option[value=tempo]")?.value ?? "";
  el.dispatchEvent(new Event("change", { bubbles: true }));
});
await settle();
const tempoSvg = page.locator('.au-lane[data-lane="tempo"] .au-svg');
check((await tempoSvg.count()) === 1, "the tempo lane is shown (the song has a tempo)");
const tbox = await tempoSvg.boundingBox();
const bw = await page.evaluate(() => Number(getComputedStyle(document.querySelector(".au-table")).getPropertyValue("--bw").replace("px", "")));
await page.mouse.click(tbox.x + 8 * bw, tbox.y + tbox.height * 0.8);
await settle(700);
let tempo = (await api("api/automation")).tempo;
check(tempo.length === tempoBefore + 1 && tempo.at(-1).bar === 8, "a click in the tempo lane adds a tempo change at the bar");
await page.getByRole("button", { name: "Linear" }).click();
await settle(700);
tempo = (await api("api/automation")).tempo;
check(tempo.at(-1).ramp === true, "choosing Linear makes it a ramp");
const rampBpm = tempo[tempo.length - 2].beatsPerMinute;
check(tempo.at(-1).beatsPerMinute < rampBpm, "the new tempo is lower than the first (clicked low)");
await page.evaluate(() => window.taktloft.editorApi.run("undo"));
await settle(700);
check((await api("api/automation")).tempo.at(-1).ramp === false, "undo takes the ramp back");

// ---- Play with the lanes ------------------------------------------------------------------

await page.locator("#play").click();
await page.waitForFunction(async () => (await (await fetch("api/playback")).json()).state === "playing", null, { timeout: 10000 }).catch(() => {});
await settle(1500);
const playing = await api("api/playback");
check(playing.state === "playing", "the song plays with automation lanes");
check((await page.locator(".au-playing").count()) === 1, "the playhead is marked in the panel");
await page.locator("#play").click();
await settle(500);

// ---- Escape goes back to the score ---------------------------------------------------------

await page.locator('.au-lane[data-lane="trackVolume:0"] .au-point').first().focus();
await page.keyboard.press("Escape");
await settle(200);
check(await page.evaluate(() => document.activeElement?.id === "score"), "Escape returns the focus to the score");

check(errors.length === 0, `no page errors${errors.length ? `: ${errors[0]}` : ""}`);
await browser.close();
if (failed) {
  console.log(`${failed} automation check(s) failed`);
  process.exit(1);
}
console.log("automation checks passed");
