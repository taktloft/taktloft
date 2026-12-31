// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer while the song plays (issue #90): the strips stay the same elements, a silent
// track's meter does not spill over its neighbours (a canvas that was never drawn is 300 px
// wide), every fader can be reached and dragged, and an automated fader or knob can be moved
// while its lane plays (it sets the trim; while held it shows the trim, then the lane again).
// Needs `tools/devserver` with the demo song and an audio device (a null sink is fine, e.g.
// `pulseaudio -D --exit-idle-time=-1 --load=module-null-sink`). Leaves the song as it was.
//
//   node scripts/mixerplay.mjs [URL]

import { launchBrowser, needPlayer } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failures = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failures++;
}
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const page = await browser.newPage({ viewport: { width: 1500, height: 1000 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await needPlayer(url, browser);
const api = async (path) => await (await page.request.get(new URL(path, url).href)).json();
const settle = () => page.evaluate(() => window.taktloft.view.settled());

// The default layout (the mixer is one of the tabs at the bottom; bring it to the front), the
// cursor in the first bar.
await page.evaluate(() => window.taktloft.dock.reset());
await page.evaluate(() => window.taktloft.dock.show("mixer"));
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await settle();
const tracksBefore = await page.evaluate(() => window.taktloft.app.state.song.tracks.length);

// A new, empty track: silent while the song plays, so its meter is never drawn by a level.
await page.evaluate(() => window.taktloft.editorApi.set({ addTrack: { preset: "electricGuitar", name: "Silent" } }));
await settle();
await page.waitForFunction((n) => document.querySelectorAll(".track-strip").length === n + 1, tracksBefore, { timeout: 5000 });
const silent = tracksBefore;

// Volume and pan lanes on the first track that move all through the first bars.
const trackId = (await api("api/automation")).tracks[0];
for (const [target, from, to] of [
  ["trackVolume", 0, -24],
  ["trackPan", -1, 1],
]) {
  await page.evaluate(
    (request) => window.taktloft.editorApi.setAutomation(request),
    {
      op: "put",
      target,
      track: trackId,
      points: [
        { bar: 0, offset: [0, 1], value: from, shape: "linear" },
        { bar: 8, offset: [0, 1], value: to, shape: "linear" },
      ],
    },
  );
}
await sleep(1000);
check((await page.locator('.track-strip[data-track="0"] .auto-badge').count()) === 2, "the first track's fader and pan knob follow their lanes");

// Watch the strips: none may be taken out or put in while the song plays.
await page.evaluate(() => {
  window.__strips = [...document.querySelectorAll(".channel-strip")];
  window.__stripsRemoved = 0;
  new MutationObserver((records) => {
    for (const r of records) for (const n of r.removedNodes) if (n.nodeType === 1 && n.matches(".channel-strip, .fader, .knob")) window.__stripsRemoved++;
  }).observe(document.querySelector(".console"), { subtree: true, childList: true });
});

await page.locator("#play").click();
const started = await page
  .waitForFunction(() => window.taktloft.app.state.playback.status.state === "playing", null, { timeout: 30000 })
  .then(() => true)
  .catch(() => false);
check(started, "the song plays (needs an audio device)");
if (!started) {
  console.log(await page.locator("#status").textContent());
  await browser.close();
  process.exit(1);
}
await sleep(1500);

// ---- Layout while playing --------------------------------------------------------------

const layout = () =>
  page.evaluate(() =>
    [...document.querySelectorAll(".channel-strip")].map((strip) => {
      const row = strip.querySelector(".fader-row");
      const canvas = strip.querySelector(".meter-canvas");
      const input = strip.querySelector(".fader-input").getBoundingClientRect();
      const hit = document.elementFromPoint(input.x + input.width / 2, input.y + input.height / 2);
      return {
        meter: canvas ? canvas.getBoundingClientRect().width : null,
        spill: row.scrollWidth - row.clientWidth,
        reachable: !!hit?.closest(".fader-input") && strip.contains(hit),
      };
    }),
  );
const shown = await layout();
check(shown.every((s) => s.meter !== null), "every strip shows its meter while playing", shown);
check(shown[silent].meter !== null && shown[silent].meter <= 8, "a silent track's meter is one bar wide, not the canvas's 300 px", shown[silent]);
check(
  shown.every((s) => s.meter <= 18 && s.spill <= 1),
  "no fader row spills over its strip",
  shown.map((s) => [s.meter, s.spill]),
);
check(shown.every((s) => s.reachable), "every fader is on top where it is drawn (nothing covers it)", shown);

/** Waits until the playhead has moved on by `bars` (a slow audio device can hold it back). */
async function progress(bars) {
  const where = () => page.evaluate(() => {
    const s = window.taktloft.app.state.playback.status;
    return s.state === "playing" ? s.bar + s.offset : null;
  });
  const start = await where();
  for (let i = 0; i < 100; i++) {
    await sleep(100);
    const now = await where();
    if (start !== null && now !== null && now >= start + bars) return true;
  }
  return false;
}

const faderValue = (track) => page.locator(`.track-strip[data-track="${track}"] .fader-input`).getAttribute("aria-valuenow");
{
  const a = await faderValue(0);
  const moved = await progress(0.5);
  const b = await faderValue(0);
  check(moved && a !== b, "the automated fader moves with its lane while playing", [a, b, moved]);
}

// ---- Dragging while playing ---------------------------------------------------------------

const mix = async () => (await api("api/mixer")).tracks;

const mixBefore = await mix();

async function dragFader(track, from, to) {
  const box = await page.locator(`.track-strip[data-track="${track}"] .fader-input`).boundingBox();
  const x = box.x + box.width / 2;
  await page.mouse.move(x, box.y + box.height * from);
  await page.mouse.down();
  await page.mouse.move(x, box.y + box.height * to, { steps: 8 });
  // Held still: the playing lane must not take the fader away from the hand.
  const held = [];
  for (let i = 0; i < 5; i++) {
    held.push(await faderValue(track));
    await sleep(100);
  }
  await page.mouse.up();
  return held;
}

{
  const before = (await mix())[1].volume;
  await dragFader(1, 0.3, 0.6);
  await sleep(300);
  const after = (await mix())[1].volume;
  check(after < before - 3, "a fader without a lane can be dragged while playing", [before, after]);
}
{
  const before = (await mix())[0].volume;
  const held = await dragFader(0, 0.3, 0.55);
  check(new Set(held).size === 1, "an automated fader stays under the hand while held", held);
  await sleep(300);
  const after = (await mix())[0].volume;
  check(after < before - 3, "dragging an automated fader while playing sets its trim", [before, after]);
  const store = await page.evaluate(() => window.taktloft.app.state.mixer.tracks[0].volume);
  check(store === after, "the strip and the player agree on the trim", [store, after]);
  await sleep(500);
  const a = await faderValue(0);
  const moved = await progress(0.5);
  const b = await faderValue(0);
  check(moved && a !== b, "let go, the fader follows its lane again (trim plus lane)", [a, b]);
}
{
  const knob = page.locator('.track-strip[data-track="0"] .pan-row .knob');
  const box = await knob.boundingBox();
  const before = (await mix())[0].pan;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 - 40, { steps: 6 });
  await page.mouse.up();
  await sleep(300);
  const after = (await mix())[0].pan;
  check(Math.abs(after - before) >= 0.3, "an automated pan knob can be turned while playing", [before, after]);
}

const removed = await page.evaluate(() => ({ removed: window.__stripsRemoved, same: window.__strips.every((s) => s.isConnected) }));
check(removed.removed === 0 && removed.same, "the strips, faders and knobs stay the same elements while playing", removed);

// ---- Stop and put everything back -------------------------------------------------------

await page.locator("#play").click();
await page.waitForFunction(() => window.taktloft.app.state.playback.status.state === "stopped", null, { timeout: 5000 });
// The three drags (a step each, #863), then the lanes and the track.
for (let i = 0; i < 3; i++) {
  await page.evaluate(() => window.taktloft.editorApi.run("undo"));
  await settle();
}
await sleep(500);
const levels = (tracks) => tracks.map((t) => [t.volume, t.pan]);
check(JSON.stringify(levels((await mix()).slice(0, 2))) === JSON.stringify(levels(mixBefore.slice(0, 2))), "three undos take the drags back", levels(await mix()));
for (let i = 0; i < 3; i++) {
  await page.evaluate(() => window.taktloft.editorApi.run("undo"));
  await settle();
}
await sleep(500);
const end = await api("api/automation");
check(end.lanes.every((l) => l.points.length === 0) && (await page.evaluate(() => window.taktloft.app.state.song.tracks.length)) === tracksBefore, "undo takes the lanes and the track away again", end.lanes);
check(errors.length === 0, "no page errors", errors);

await browser.close();
console.log(failures === 0 ? "all passed" : `${failures} failed`);
process.exit(failures === 0 ? 0 : 1);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
