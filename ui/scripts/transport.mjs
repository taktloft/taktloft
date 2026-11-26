// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The transport's keys and buttons (#103, #112): Space plays from the cursor's beat and
// pauses with the cursor where the music was, Ctrl+Space plays from the start of the song and
// stops back at where the play started, Back goes to the start of the song, and Space always
// means playback, whatever button, checkbox or panel was clicked last (but not in a text
// field). Also: switching a guitar between Amp and DI while it plays goes on without a break.
// Needs `tools/devserver` with the demo song and an audio device (a null sink is fine).
//
//   node scripts/transport.mjs [URL]

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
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
const cdp = await page.context().newCDPSession(page);

/** Space (with Ctrl if `ctrl`), as a real key press: keydown with its character, then keyup. */
async function space(ctrl = false) {
  const base = { key: " ", code: "Space", windowsVirtualKeyCode: 32, modifiers: ctrl ? 2 : 0 };
  await cdp.send("Input.dispatchKeyEvent", { type: "keyDown", text: ctrl ? undefined : " ", ...base });
  await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  await sleep(50);
}
const state = async () => (await api("api/playback")).state;
const waitFor = async (wanted, what) => {
  for (let i = 0; i < 100; i++) {
    if ((await state()) === wanted) return true;
    await sleep(100);
  }
  check(false, `${what} (waited for ${wanted})`);
  return false;
};
const position = (s) => s.bar + s.offset;
/** Waits until the playhead really moves: an audio device can take a moment to start (a cold
 * PulseAudio sink takes about 2 s), and the checks below time how far the music got. */
const moving = async () => {
  const from = await api("api/playback");
  for (let i = 0; i < 50; i++) {
    await sleep(100);
    const now = await api("api/playback");
    if (now.state === "playing" && position(now) > position(from) + 1e-3) return;
  }
};
/** The cursor: column and the index of its beat among the beats of its staff and voice. */
const cursor = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const c = v.cursor;
    if (!c) return null;
    const column = v.columns.get(c.column);
    const beats = column.beats.filter((b) => b.staff === c.staff && b.voice === c.voice);
    const index = c.beat ? beats.findIndex((b) => b.id.join() === c.beat.join()) : -1;
    return { column: c.column, index, selection: v.selection !== null };
  });
const after = (a, b) => a.column > b.column || (a.column === b.column && a.index > b.index);

// Put the cursor on the third beat of the second bar of the first staff.
const target = await page.evaluate(() => {
  const v = window.taktloft.view;
  const system = v.system;
  const tab = system.staves[system.modelStaves[0].tab];
  const column = v.columns.get(1);
  const beats = column.beats.filter((b) => b.staff === 0 && b.voice === 0);
  const beat = beats[2];
  return {
    x: (v.offsets[1] + beat.x - v.x) * v.scale,
    y: (tab.top + tab.lineSpacing - v.y) * v.scale,
  };
});
// Warm up the audio device once (a cold sink starts late), so the timed checks below measure
// Taktloft, not the device.
await post("api/play?bar=0");
await moving();
await post("api/pause");
await waitFor("stopped", "the warm-up play stops");

const box = await page.locator("#score").boundingBox();
await page.mouse.click(box.x + target.x, box.y + target.y);
const start = await cursor();
check(start?.column === 1 && start.index === 2, "the cursor is on the third beat of bar 2");

// ---- Space plays from the cursor's beat, not from the bar's start -------------------------------

await space();
await waitFor("playing", "Space starts playback");
const first = await api("api/playback");
check(first.bar === 1 && first.offset > 0.1, `playback starts inside bar 2 at the cursor's beat (bar ${first.bar + 1}, offset ${first.offset.toFixed(3)})`);
await sleep(1500);

// ---- Space while playing pauses, the cursor stays where the music was --------------------------

const beforePause = await api("api/playback");
await space();
await waitFor("stopped", "Space pauses");
await sleep(300);
const paused = await cursor();
check(paused !== null && after(paused, start), `Pause leaves the cursor further on (bar ${paused?.column + 1}, beat ${paused?.index + 1})`);
check(paused?.column === beforePause.bar, "on the bar that was playing");

// ---- Space again goes on from there; Ctrl+Space stops back at that start -----------------------

await space();
await waitFor("playing", "Space plays again");
const resumed = await api("api/playback");
check(position(resumed) >= position(first) && resumed.bar === paused.column, "it goes on from the paused beat");
await sleep(1200);
await space(true);
await waitFor("stopped", "Ctrl+Space stops");
await sleep(300);
const stopped = await cursor();
check(stopped?.column === paused.column && stopped.index === paused.index, "Stop puts the cursor back where the play started");

// ---- Ctrl+Space while stopped plays from the song's start; Back while playing -------------------

await space(true);
await waitFor("playing", "Ctrl+Space plays");
const fromTop = await api("api/playback");
check(fromTop.bar === 0, `Ctrl+Space plays from the start of the song (bar ${fromTop.bar + 1})`);
await sleep(2500);
const later = await api("api/playback");
await page.locator("#back").click();
await sleep(400);
const backed = await api("api/playback");
check(backed.state === "playing" && position(backed) < position(later), `Back while playing goes on from the start (${position(later).toFixed(2)} -> ${position(backed).toFixed(2)})`);
await page.locator("#stop").click();
await waitFor("stopped", "the Stop button stops");
await sleep(300);
const top = await cursor();
check(top?.column === 0 && top.index === 0, "after a play from the start, Stop puts the cursor on the song's first beat");

// ---- Back while stopped -------------------------------------------------------------------------

await page.evaluate(() => {
  const v = window.taktloft.view;
  v.selectBars(2, 3);
});
await page.mouse.click(box.x + target.x, box.y + target.y);
await page.evaluate(() => window.taktloft.view.selectBars(2, 3));
await page.locator("#back").click();
await sleep(300);
const home = await cursor();
check(home?.column === 0 && home.index === 0 && !home.selection, "Back while stopped puts the cursor on the first beat and clears the selection");

// ---- Space always plays (#112) ------------------------------------------------------------------

// A checkbox clicked with the mouse: Space plays and doesn't toggle it.
const metronome = page.locator("#metronome");
await page.locator("#metronome-toggle").click();
const ticked = await metronome.isChecked();
await metronome.focus();
await space();
await waitFor("playing", "Space with the metronome checkbox focused plays");
check((await metronome.isChecked()) === ticked, "and leaves the checkbox as it was");
await space();
await waitFor("stopped", "Space with the checkbox focused pauses");
await page.locator("#metronome-toggle").click(); // back as it was

// A button in a panel, clicked with the mouse (the track list's Show all, or any dock button).
const panelButton = page.locator("#dock button:not([disabled])").first();
const label = await panelButton.evaluate((b) => b.getAttribute("aria-label") ?? b.textContent);
const zoom = await page.evaluate(() => window.taktloft.view.zoom);
await page.locator("#zoom-in").evaluate((b) => b.focus());
await space();
await waitFor("playing", "Space with the zoom button focused plays");
check((await page.evaluate(() => window.taktloft.view.zoom)) === zoom, "and doesn't press the zoom button");
await space();
await waitFor("stopped", "pause");
await panelButton.evaluate((b) => b.focus());
const clicks = await panelButton.evaluate((b) => {
  window.__clicks = 0;
  b.addEventListener("click", () => window.__clicks++);
  return 0;
});
await space();
await waitFor("playing", `Space with a panel button focused (${label?.trim().slice(0, 30)}) plays`);
await space(true);
await waitFor("stopped", "Ctrl+Space with a panel button focused stops");
check((await page.evaluate(() => window.__clicks)) === clicks, "the panel button was not pressed");

// Enter still presses a focused button.
await page.locator("#zoom-in").evaluate((b) => b.focus());
await cdp.send("Input.dispatchKeyEvent", { type: "keyDown", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13, text: "\r" });
await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 });
await sleep(300);
check((await page.evaluate(() => window.taktloft.view.zoom)) > zoom, "Enter on a focused button presses it");

// The track list: Space plays, it doesn't choose a track.
const list = page.locator(".track-list");
if (await list.count()) {
  const shown = await page.evaluate(() => window.taktloft.app.state.song.tracks.map((t) => t.shown).join());
  await list.focus();
  await space(true);
  await waitFor("playing", "Ctrl+Space in the track list plays");
  await space(true);
  await waitFor("stopped", "and stops");
  const now = await page.evaluate(() => window.taktloft.app.state.song.tracks.map((t) => t.shown).join());
  check(now === shown, "the track list's choice stays as it was");
}

// A text field keeps its Space.
await page.evaluate(() => {
  const input = document.createElement("input");
  input.id = "test-text";
  document.body.append(input);
  input.focus();
});
await space();
await sleep(300);
check((await state()) === "stopped", "Space in a text field doesn't play");
check((await page.locator("#test-text").inputValue()) === " ", "it types a space");
await page.evaluate(() => document.getElementById("test-text").remove());

// ---- Amp and DI switch without a break ----------------------------------------------------------

const sounds = await api("api/sounds");
const guitar = sounds.tracks?.findIndex((t) => t.plays === "guitar" || t.plays === "guitar-clean") ?? -1;
if (guitar < 0) {
  check(false, "the demo song has a guitar track for the Amp/DI switch");
} else {
  const was = sounds.tracks[guitar].plays;
  await page.evaluate(() => window.taktloft.view.setCursor(window.taktloft.view.cursor));
  await space(true);
  await waitFor("playing", "play for the Amp/DI switch");
  await moving();
  await sleep(1500);
  const before = await api("api/playback");
  await post(`api/sounds/set?track=${guitar}&kind=${was === "guitar" ? "guitar-clean" : "guitar"}`);
  const seen = [];
  for (let i = 0; i < 10; i++) {
    seen.push(await api("api/playback"));
    await sleep(100);
  }
  check(seen.every((s) => s.state === "playing"), "the song keeps playing through the switch");
  const forward = seen.every((s, i) => position(s) >= position(i === 0 ? before : seen[i - 1]) - 1e-6);
  check(forward, `the playhead never jumps back (${position(before).toFixed(3)} -> ${position(seen.at(-1)).toFixed(3)})`);
  const switched = (await api("api/sounds")).tracks[guitar].plays;
  check(switched !== was, `the track plays ${switched} now`);
  await post(`api/sounds/set?track=${guitar}&kind=${was}`);
  await post("api/pause");
}

await browser.close();
if (failures > 0) {
  console.log(`${failures} check(s) failed`);
  process.exit(1);
}
console.log("transport checks passed");

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
