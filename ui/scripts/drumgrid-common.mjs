// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the browser tests of the drum grid share (split from one script, #405): opens the demo
// song in a browser, shows the grid (Ctrl+Shift+D, the cursor on a guitar), and has the
// helpers the topics use. Each topic is a script of its own (drumgrid-<topic>.mjs, started
// like the others: `node scripts/drumgrid-song.mjs [URL]`; `npm run test:drumgrid` runs them
// all). Needs `tools/devserver` with the demo song. Any topic that changes the song undoes it
// again.

import { launchBrowser, poll } from "./browser.mjs";

/** Starts the browser on the demo song with the drum grid open; `finish()` ends the script. */
export async function startDrumGrid() {
  const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
  const browser = await launchBrowser({
    args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
  });
  const page = await browser.newPage({ viewport: { width: 1500, height: 950 }, deviceScaleFactor: process.env.SHOT ? 2 : 1 });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(demoUrl(url));
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  const results = [];
  function check(name, ok, detail) {
    results.push({ name, ok });
    console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  }
  const settle = () => page.evaluate(() => window.taktloft.view.settled());
  const drumTracks = () => page.evaluate(() => window.taktloft.app.state.song.tracks.flatMap((t, i) => (t.instrument === 1 ? [i] : [])));
  const goTo = (track, bar = 0) => page.evaluate(([t, b]) => window.taktloft.editorApi.goTo(t, b), [track, bar]);
  const picker = page.locator(".drumgrid select.drumgrid-track");
  const drums = await drumTracks();
  await goTo(0);
  await page.keyboard.press("Control+Shift+D");
  await page.waitForSelector(".drumgrid-cell", { timeout: 10000 });
  const drum = drums[0];
  const laneNames = () => page.locator(".drumgrid-lane-name").allTextContents();
  const standard = ["Crash 1", "Crash 2", "Ride", "Ride bell", "Hi-hat", "High tom", "Mid tom", "Floor tom", "Snare", "Kick"];
  const scroller = page.locator(".drumgrid-scroll");
  const kitSize = () => page.evaluate(async (t) => (await window.taktloft.editorApi.inspectTrackBar(t, 0)).track.drumPieces.length, drum);
  const savedLanes = () => page.evaluate(async (t) => {
    const track = (await window.taktloft.editorApi.inspectTrackBar(t, 0)).track;
    return (await window.taktloft.editorApi.drumGrid({ track: track.id, firstBar: 0, bars: 1, step: [1, 16] })).lanes;
  }, drum);
  const picker2 = page.locator(".drumgrid-picker");
  /** The lanes as "name|number", and the numbers "Add lane" offers. */
  const laneLabels = () =>
    page.locator(".drumgrid-head").evaluateAll((hs) => hs.map((h) => `${h.querySelector(".drumgrid-lane-name").textContent}|${h.querySelector(".drumgrid-lane-midi")?.textContent}`));
  async function offeredNumbers() {
    await openPicker("");
    const numbers = await picker2.locator(".drumgrid-pick .drumgrid-lane-midi").allTextContents();
    await page.keyboard.press("Escape");
    return numbers;
  }
  /** #338, point 2: no two lanes show the same name and number; "Add lane" offers no note that
   * has a lane, and each note once (a note sounds the same whichever piece it is written with). */
  async function laneRules(where) {
    const labels = await laneLabels();
    check(`${where}: no two lanes show the same name and number`, new Set(labels).size === labels.length, labels);
    const numbers = await offeredNumbers();
    const shown = new Set(labels.map((l) => l.split("|")[1]));
    check(`${where}: Add lane offers no note that has a lane`, numbers.length > 0 && !numbers.some((n) => shown.has(n)), { numbers, shown: [...shown] });
    check(`${where}: Add lane offers each note once`, new Set(numbers).size === numbers.length, numbers);
  }
  async function openPicker(query) {
    if (!(await picker2.isVisible())) await page.locator(".drumgrid button.drumgrid-add").click();
    await picker2.locator(".drumgrid-search").fill(query);
    await page.waitForTimeout(100);
  }
  const head = (name) => page.locator(".drumgrid-head", { has: page.locator(".drumgrid-lane-name", { hasText: new RegExp(`^${name}$`) }) });
  const cellOf = (lane, bar, stepIndex) => page.locator(`.drumgrid-cell[data-lane="${lane}"][data-bar="${bar}"][data-step="${stepIndex}"]`);
  /** Undo with the focus in the score. The grid asks the engine again once edits pause, so a
   * check after it waits for what it expects (`until`). */
  const undoInScore = async () => {
    await page.evaluate(() => window.taktloft.view.canvas.focus());
    await page.keyboard.press("Control+z");
    await settle();
  };
  /** Waits (at most 5 s) until `condition` (async) holds; whether it did. For what the grid shows
   * after an edit: it re-renders when edits pause, later on a slow machine (#651, #652). */
  const until = async (condition) => (await poll(async () => (await condition().catch(() => false)) === true, { timeout: 5000 })) !== null;
  /** Scrolls the grid to `x` and waits until it stays there; returns where it is. Choosing a tile or
   * an undo brings the score's cursor into view once the engine has answered, on a slow machine
   * after a scroll that follows at once. */
  const scrollTo = async (x) => {
    let at = 0;
    await until(async () => {
      await scroller.evaluate((e, left) => { e.scrollLeft = left; }, x);
      await page.waitForTimeout(500);
      at = await scroller.evaluate((e) => e.scrollLeft);
      return Math.abs(at - x) < 1;
    });
    return at;
  };
  /** The bounding box of `locator`, waiting for it: the grid makes its cells anew when it
   * re-renders, and a box read in between is null (#651). */
  const box = async (locator) => {
    const found = await poll(() => locator.boundingBox().catch(() => null), { timeout: 5000 });
    if (!found) throw new Error(`no bounding box for ${locator}`);
    return found;
  };

  /** Ends the script: checks the page had no errors, closes the browser, prints the count and exits. */
  async function finish() {
    check("no page errors", errors.length === 0, errors);
    await browser.close();
    const failed = results.filter((r) => !r.ok).length;
    console.log(`${results.length - failed}/${results.length} passed`);
    process.exit(failed ? 1 : 0);
  }

  return { page, check, settle, drumTracks, goTo, picker, drums, drum, laneNames, standard, scroller, kitSize, savedLanes, picker2, laneLabels, laneRules, openPicker, head, cellOf, undoInScore, until, scrollTo, box, finish };
}

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
