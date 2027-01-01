// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Playback polish (plan §10.3, M1 step 15): an edit made while the song plays is cued into
// the music without stopping it, and the metronome's volume slider is remembered. A click on
// a note while it plays goes on playing from there (#304), and so do Ctrl+←/→ (#466). Needs
// `tools/devserver` with a song (the demo song will do) and an audio device (a null sink is
// fine).
//
//   node scripts/playback.mjs [URL]

import { launchBrowser, needPlayer, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failures = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failures++;
}

const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
const api = async (path) => await (await page.request.get(new URL(path, url).href)).json();
const post = (path) => page.request.post(new URL(path, url).href);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// ---- The metronome's volume -------------------------------------------------------------

await page.click("#metronome-more");
const slider = page.locator("#metronome-volume");
check((await slider.inputValue()) === "0", "the metronome volume starts at 0 dB");
await slider.evaluate((el) => {
  el.value = "-20";
  el.dispatchEvent(new Event("input", { bubbles: true }));
});
await sleep(300);
check(Math.abs((await api("api/mixer")).metronome + 20) < 0.01, "the engine's metronome level follows the slider");
check((await slider.getAttribute("aria-valuetext")).includes("20"), "the slider tells the level");
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await sleep(300);
await page.click("#metronome-more");
check((await page.locator("#metronome-volume").inputValue()) === "-20", "the level is remembered");
check(Math.abs((await api("api/mixer")).metronome + 20) < 0.01, "and sent to the engine when the app starts");
await page.locator("#metronome-volume").dblclick();
check((await page.locator("#metronome-volume").inputValue()) === "0", "a double-click resets it to 0 dB");
await sleep(300);
check(Math.abs((await api("api/mixer")).metronome) < 0.01, "the engine is back at 0 dB too");
// Its bottom is silence, also for a level stored when that was -60 dB.
await page.locator("#metronome-volume").press("Home");
await sleep(300);
check((await api("api/mixer")).metronome === -100, "the bottom of the slider is silence");
check((await page.locator("#metronome-volume").getAttribute("aria-valuetext")).includes("∞"), "and says so");
await page.evaluate(() => {
  const key = Object.keys(localStorage).find((k) => /metronomeVolume$/.test(k));
  localStorage.setItem(key, "-60");
});
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await page.click("#metronome-more");
check((await page.locator("#metronome-volume").inputValue()) === "-100", "an old level at the bottom stays silent");
await page.locator("#metronome-volume").dblclick();
await sleep(300);
await page.keyboard.press("Escape");

// ---- An edit while the song plays ----------------------------------------------------------

await needPlayer(url, browser, failures);

const cdp = await page.context().newCDPSession(page);
async function press(key, code, keyCode) {
  const base = { key, code, modifiers: 0, windowsVirtualKeyCode: keyCode };
  await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", ...base });
  await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  await page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
}

// Put the cursor on the first note of the first guitar's tab staff.
const target = await page.evaluate(() => {
  const v = window.taktloft.view;
  const system = v.system;
  const tab = system.staves[system.modelStaves[0].tab];
  const column = v.columns.get(0);
  const beat = column.beats.find((b) => b.staff === 0 && b.noteCount > 0);
  const note = column.notes[beat.firstNote];
  const line = tab.lines - 1 - note.string;
  return {
    x: (v.offsets[0] + beat.x - v.x) * v.scale,
    y: (tab.top + line * tab.lineSpacing - v.y) * v.scale,
  };
});
const box = await page.locator("#score").boundingBox();
await page.mouse.click(box.x + target.x, box.y + target.y);

const cursorFret = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const found = v.cursorBeat();
    for (let k = 0; k < found.beat.noteCount; k++) {
      const note = found.column.notes[found.beat.firstNote + k];
      if (note.string === v.cursor.string) return note.fret;
    }
    return null;
  });
const original = await cursorFret();

await page.locator("#play").click();
// The count-in comes first.
await poll(async () => (await api("api/playback")).state === "playing", { timeout: 15000 });
await sleep(600);
// The engine reports peak levels while playing; the UI keeps the latest in its store.
const sawLevel = await page
  .waitForFunction(() => window.taktloft.app.state.meters?.tracks.some((v) => Math.max(...v) > 0.001), null, { timeout: 5000 })
  .then(() => true)
  .catch(() => false);
check(sawLevel, "while playing, the UI receives peak levels above silence");
const before = await api("api/playback");
// Edits while the music plays: type frets on the cursor's note, several in a burst.
const last = original === 3 ? 4 : 3;
for (const [key, code, keyCode] of [
  ["5", "Digit5", 53],
  ["7", "Digit7", 55],
  [String(last), `Digit${last}`, 48 + last],
]) {
  await press(key, code, keyCode);
}
// The music goes on, forward, while the edit is compiled and swapped in.
const seen = [];
for (let i = 0; i < 12; i++) {
  await sleep(100);
  seen.push(await api("api/playback"));
}
check(seen.every((s) => s.state === "playing"), "the song keeps playing through the edits");
const position = (s) => s.bar + s.offset;
const forward = seen.every((s, i) => i === 0 || position(s) >= position(seen[i - 1]) - 1e-6);
check(forward, "the playhead keeps moving forward (no jump back when the edit is cued)");
check(
  position(seen.at(-1)) > position(before),
  `the music has moved on from before the edit (${position(before).toFixed(3)} -> ${position(seen.at(-1)).toFixed(3)})`,
);
const fret = await cursorFret();
check(fret !== null && fret !== original, `the edit reached the score (fret ${original} became ${fret})`);

// ---- A click while the song plays: the music goes on from there (#304) -------------------

/** Screen point of the first note in master bar `bar` of the first guitar's tab staff. */
const noteIn = (bar) =>
  page.evaluate(async (bar) => {
    const v = window.taktloft.view;
    await v.ensureColumn(bar);
    const system = v.system;
    const tab = system.staves[system.modelStaves[0].tab];
    const column = v.columns.get(bar);
    const beat = column.beats.find((b) => b.staff === 0 && b.noteCount > 0);
    if (!beat) return null;
    const note = column.notes[beat.firstNote];
    const line = tab.lines - 1 - note.string;
    return {
      x: (v.offsets[bar] + beat.x - v.x) * v.scale,
      y: (tab.top + line * tab.lineSpacing - v.y) * v.scale,
    };
  }, bar);
const playingBar = async () => {
  const s = await api("api/playback");
  return s.state === "playing" ? s.bar : null;
};
// Back to the first bar, still playing; then a click on a note further on.
await page.locator("#back").click();
await sleep(300);
const jumpBar = await page.evaluate(() => Math.min(3, window.taktloft.view.system.masterBars.length - 1));
const spot = await noteIn(jumpBar);
check(spot !== null, `bar ${jumpBar + 1} has a note to click`);
if (spot) {
  await page.mouse.click(box.x + spot.x, box.y + spot.y);
  await sleep(400);
  const now = await playingBar();
  check(now !== null && now >= jumpBar && now <= jumpBar + 1, `a click on a note while playing goes on from there (bar ${now})`);
  await page.locator("#score").focus();
  await page.keyboard.press("Control+Space");
  await sleep(300);
  const back = await page.evaluate(() => window.taktloft.view.cursor?.column);
  check(back === jumpBar, `Stop takes the cursor back to the clicked note's bar (${back})`);
  check((await api("api/playback")).state === "stopped", "and stops");
  // Not playing, a click only moves the cursor.
  await page.mouse.click(box.x + target.x, box.y + target.y);
  await sleep(300);
  check((await api("api/playback")).state === "stopped", "a click while stopped doesn't start playback");
}

// ---- Ctrl+←/→ while the song plays: the music goes to the bar the cursor goes to (#466) -----

if (spot) {
  // Start from the clicked note's bar, then step on by bars with the keys.
  await page.mouse.click(box.x + spot.x, box.y + spot.y);
  await page.locator("#play").click();
  await sleep(400);
  const cursorColumn = () => page.evaluate(() => window.taktloft.view.cursor?.column);
  const afterKey = async (key) => {
    await page.keyboard.press(key);
    await sleep(250);
    return [await cursorColumn(), await playingBar()];
  };
  check((await playingBar()) !== null, "playing again from the clicked note");
  let [column, bar] = await afterKey("Control+ArrowRight");
  check(column === jumpBar + 1 && bar !== null && bar >= column && bar <= column + 1, `Ctrl+→ while playing: the next bar (cursor bar ${column}, playing bar ${bar})`);
  // Into the middle of the bar, with the music two bars ahead of the cursor: Ctrl+← goes to
  // the start of this bar (not the previous one), and the music comes back there.
  for (let i = 0; i < 2; i++) await page.keyboard.press("ArrowRight");
  let ahead = false;
  for (let i = 0; i < 75 && !ahead; i++) {
    const now = await playingBar();
    ahead = now !== null && now >= column + 2;
    if (!ahead) await sleep(200);
  }
  check(ahead, "the music runs on ahead of the cursor");
  [column, bar] = await afterKey("Control+ArrowLeft");
  check(column === jumpBar + 1 && bar !== null && bar >= column && bar <= column + 1, `Ctrl+← from the middle of a bar: back to its start (cursor bar ${column}, playing bar ${bar})`);
  [column, bar] = await afterKey("Control+ArrowLeft");
  check(column === jumpBar && bar !== null && bar >= column && bar <= column + 1, `Ctrl+← again: the previous bar (cursor bar ${column}, playing bar ${bar})`);
  // The selecting keys move the cursor and select, but don't touch the music.
  const before = await playingBar();
  await page.keyboard.press("Control+Shift+ArrowRight");
  await sleep(250);
  const sel = await page.evaluate(() => window.taktloft.view.selection !== null);
  const during = await playingBar();
  check(sel && during !== null && during >= before && during <= before + 1, `Ctrl+Shift+→ selects and the music goes on (playing bar ${before} -> ${during})`);
  await page.locator("#stop").click().catch(() => undefined);
  await sleep(300);
  check((await api("api/playback")).state === "stopped", "Stop stops");
  // Not playing, Ctrl+→ only moves the cursor.
  await page.locator("#score").focus();
  await page.keyboard.press("Control+ArrowRight");
  await sleep(300);
  check((await api("api/playback")).state === "stopped", "Ctrl+→ while stopped doesn't start playback");
}

await post("api/pause");
await browser.close();
if (failures > 0) {
  console.log(`${failures} check(s) failed`);
  process.exit(1);
}
console.log("playback checks passed");

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
