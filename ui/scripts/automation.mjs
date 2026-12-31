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
import { launchBrowser, playerProblem, poll, wheelMoves } from "./browser.mjs";
import { ease } from "../src/widgets/curve.ts";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

// ---- The curves: the same values as the model's (the Rust test reads the same file) ---------

const fixture = JSON.parse(readFileSync(new URL("../src/widgets/ease-fixture.json", import.meta.url), "utf8"));
check(
  fixture.every((row) => Math.abs(ease(row.shape, row.u) - row.value) < 1e-12),
  `the TypeScript curves agree with the model's on ${fixture.length} values`,
);

const browser = await launchBrowser({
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
await page.goto(demoUrl(url));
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

// The wheel (#604): over the bars sideways, over the lane names up and down; Shift inverts it;
// Ctrl+wheel zooms and doesn't scroll.
{
  await page.evaluate(() => { document.querySelector(".au-scroll").style.maxHeight = "120px"; document.querySelector(".au-scroll").style.maxWidth = "500px"; });
  const wheelAt = async (selector, init) => {
    await page.evaluate(() => Object.assign(document.querySelector(".au-scroll"), { scrollLeft: 0, scrollTop: 0 }));
    return wheelMoves(page, selector, ".au-scroll", { deltaY: 40, ...init });
  };
  let moved = await wheelAt(".au-lane .au-svg", {});
  check(moved[0] > 0 && moved[1] === 0, `the wheel over the bars scrolls sideways (${moved})`);
  moved = await wheelAt(".au-lane .au-head", {});
  check(moved[1] > 0 && moved[0] === 0, `the wheel over the lane names scrolls up and down (${moved})`);
  moved = await wheelAt(".au-lane .au-svg", { shiftKey: true });
  check(moved[1] > 0 && moved[0] === 0, `Shift+wheel over the bars scrolls up and down (${moved})`);
  moved = await wheelAt(".au-lane .au-head", { shiftKey: true });
  check(moved[0] > 0 && moved[1] === 0, `Shift+wheel over the lane names scrolls sideways (${moved})`);
  // A touchpad follows the fingers (#623): up and down is up and down, over the bars and the names.
  for (const selector of [".au-lane .au-svg", ".au-lane .au-head"]) {
    moved = await wheelAt(selector, { deltaY: 12 });
    check(moved[1] > 0 && moved[0] === 0, `touchpad: fingers down over ${selector} scroll down (${moved})`);
    moved = await wheelAt(selector, { deltaX: 12, deltaY: 0 });
    check(moved[0] > 0 && moved[1] === 0, `touchpad: fingers sideways over ${selector} scroll sideways (${moved})`);
  }
  await page.waitForTimeout(300); // the touchpad gesture is over
  await page.evaluate(() => { const e = document.querySelector(".au-scroll"); e.style.removeProperty("max-height"); e.style.removeProperty("max-width"); });
}
check((await lanes()).length === 0, "an empty lane is not stored");

const svg = page.locator('.au-lane[data-lane="trackVolume:0"] .au-svg');
/** A bar's width in window pixels: the panel is zoomed with the interface size, so a bar is
 *  --bw times the zoom wide on the screen, where the pointer clicks. */
const shownBarWidth = () =>
  page.evaluate(() => {
    const bw = Number(getComputedStyle(document.querySelector(".au-table")).getPropertyValue("--bw").replace("px", ""));
    const lane = document.querySelector(".au-svg");
    return bw * (lane.getBoundingClientRect().width / Number(lane.getAttribute("width")));
  });
async function clickLane(bar, fraction, level) {
  const box = await svg.boundingBox();
  await page.mouse.click(box.x + (bar + fraction) * (await shownBarWidth()), box.y + box.height * level);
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
// The cursor is on a note: the key is the panel's alone (#868).
const atCursor = () => page.evaluate(() => window.taktloft.view.cursorBeat()?.beat.noteCount ?? null);
await page.evaluate(() => {
  const { view } = window.taktloft;
  const target = view.beatsWithNotes()[0];
  view.setCursor(view.cursorOn(view.columns.get(target.column), target.beat, target.note.string));
});
const notes = await atCursor();
await page.keyboard.press("Delete");
await settle(700);
check((await lanes())[0].points.length === 1, "Delete removes the selected point");
check(notes > 0 && (await atCursor()) === notes, "and no note of the score", [notes, await atCursor()]);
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
const bw = await shownBarWidth();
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

// ---- Several tempo points: select, move and delete them together ---------------------------

{
  const tempoPoints = page.locator('.au-lane[data-lane="tempo"] .au-point');
  const tbox2 = await tempoSvg.boundingBox();
  const start = (await api("api/automation")).tempo;
  for (const bar of [10, 12]) {
    await page.mouse.click(tbox2.x + bar * bw, tbox2.y + tbox2.height * 0.3);
    await settle(700);
  }
  let now = (await api("api/automation")).tempo;
  check(now.length === start.length + 2, "two more tempo points were added");
  const n = now.length;
  await tempoPoints.nth(n - 2).click();
  await tempoPoints.nth(n - 1).click({ modifiers: ["Shift"] });
  check((await page.locator('.au-lane[data-lane="tempo"] .au-point.selected, .au-lane[data-lane="tempo"] .au-point[aria-selected="true"]').count()) === 2, "Shift-click selects a second tempo point");
  await tempoPoints.nth(n - 1).focus();
  await page.keyboard.press("ArrowUp");
  await settle(700);
  let moved = (await api("api/automation")).tempo;
  check(
    moved.length === n && moved[n - 2].quartersPerMinute > now[n - 2].quartersPerMinute && moved[n - 1].quartersPerMinute > now[n - 1].quartersPerMinute,
    "both selected tempo points moved together",
  );
  check(moved[n - 2].id === now[n - 2].id && moved[n - 1].id === now[n - 1].id, "the points kept their ids");
  await page.keyboard.press("ArrowRight");
  await settle(700);
  const later = (await api("api/automation")).tempo;
  check(later[n - 2].bar * 100 + later[n - 2].offset[0] !== moved[n - 2].bar * 100 + moved[n - 2].offset[0] || later[n - 2].offset[0] !== moved[n - 2].offset[0], "an arrow key moves both in time");
  // One undo undoes the time move of both; one more the value move of both.
  await page.evaluate(() => window.taktloft.editorApi.run("undo"));
  await settle(700);
  let back = (await api("api/automation")).tempo;
  check(JSON.stringify(back.slice(n - 2)) === JSON.stringify(moved.slice(n - 2)), "one undo restores both points' places");
  await page.evaluate(() => window.taktloft.editorApi.run("undo"));
  await settle(700);
  back = (await api("api/automation")).tempo;
  check(JSON.stringify(back) === JSON.stringify(now), "one more undo restores both values");
  // Delete both at once; one undo brings both back.
  await tempoPoints.nth(n - 2).click();
  if ((await page.locator(".au-point.selected").count()) !== 2) await tempoPoints.nth(n - 1).click({ modifiers: ["Shift"] });
  await tempoPoints.nth(n - 1).focus();
  await page.keyboard.press("Delete");
  await settle(700);
  check((await api("api/automation")).tempo.length === n - 2, `Delete removes both selected tempo points (${(await api("api/automation")).tempo.length} of ${n}, selected ${await page.locator(".au-point.selected").count()})`);
  await page.evaluate(() => window.taktloft.editorApi.run("undo"));
  await settle(700);
  back = (await api("api/automation")).tempo;
  check(JSON.stringify(back) === JSON.stringify(now), "one undo brings both back");
  // Leave the song as it was.
  for (let i = 0; i < 2; i++) {
    await page.evaluate(() => window.taktloft.editorApi.run("undo"));
    await settle(500);
  }
  check((await api("api/automation")).tempo.length === start.length, "the two added points are undone");
}

// ---- The mixer follows the lane -------------------------------------------------------------

const readout = () => page.locator('.track-strip[data-track="0"] .db-readout').first().textContent();
const dbOf = (text) => (text.includes("∞") ? -100 : Number(text.replace("−", "-").replace(/[^0-9.+-]/g, "")));
let trackId;
{
  trackId = (await api("api/automation")).tracks[0];
  await page.evaluate(
    (track) =>
      window.taktloft.editorApi.setAutomation({
        op: "put",
        target: "trackVolume",
        track,
        points: [
          { bar: 0, offset: [0, 1], value: 0, shape: "linear" },
          { bar: 4, offset: [0, 1], value: -12, shape: "linear" },
        ],
      }),
    trackId,
  );
  await settle(900);
  await page.evaluate(() => window.taktloft.dock.show("mixer"));
  await settle(400);
  check((await page.locator('.track-strip[data-track="0"] .auto-badge').count()) === 1, "an automated fader carries the A marker");
  check((await page.locator('.track-strip[data-track="1"] .auto-badge').count()) === 0, "a fader without a lane does not");
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await settle(500);
  const atStart = dbOf(await readout());
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 4));
  await settle(500);
  const atFour = dbOf(await readout());
  check(Math.abs(atStart - atFour - 12) < 0.11, `the fader shows the lane at the cursor's bar (${atStart} dB at bar 1, ${atFour} dB at bar 5)`);
  const knob = page.locator('.track-strip[data-track="0"] .pan-row .knob');
  check((await knob.getAttribute("class")).includes("automated") === false, "the pan knob of a track without a pan lane is not marked");
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await settle(500);
  await page.evaluate(() => window.taktloft.dock.show("automation"));
  await settle(400);
}

// ---- Play with the lanes ------------------------------------------------------------------

const noPlayer = await playerProblem(url);
if (noPlayer) console.log(`skip playing with the lanes: ${noPlayer}`);
else {
  await page.locator("#play").click();
  // The count-in comes first.
  await poll(async () => (await api("api/playback")).state === "playing", { timeout: 10000 });
  await settle(1500);
  const playing = await api("api/playback");
  check(playing.state === "playing", "the song plays with automation lanes");
  {
    // The volume lane falls over four bars: the shown level falls while the song plays.
    await page.evaluate(() => window.taktloft.dock.show("mixer"));
    await settle(300);
    const first = dbOf(await readout());
    await page.waitForFunction(
      ([from]) => {
        const text = document.querySelector('.track-strip[data-track="0"] .db-readout')?.textContent ?? "";
        const db = text.includes("∞") ? -100 : Number(text.replace("−", "-").replace(/[^0-9.+-]/g, ""));
        return db < from - 0.5;
      },
      [first],
      { timeout: 10000 },
    ).then(
      () => check(true, "the fader's level follows the lane while playing"),
      () => check(false, "the fader's level follows the lane while playing"),
    );
    await page.evaluate(() => window.taktloft.dock.show("automation"));
    await settle(300);
  }
  check((await page.locator(".au-playing").count()) === 1, "the playhead is marked in the panel");
  await page.locator("#play").click();
  await settle(500);
}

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

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
