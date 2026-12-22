// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Switching track while the song plays (#716): a click on a track in the mixer, beside the
// score or in the track overview, and a track chosen in Ctrl+K Search, put the cursor on that
// track where the music is, not in the bar the cursor was in, and the playback goes on
// untouched (its clock never jumps back, a loop stays, a view scrolled away stays). Stopped,
// the cursor keeps its bar. Needs `tools/devserver --demo` and an audio device (a null sink is
// fine, e.g. `pulseaudio -D --exit-idle-time=-1 --load=module-null-sink`).
//
//   node scripts/trackswitchplay.mjs [URL]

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
const withDemo = new URL(url);
withDemo.searchParams.set("demo", "");
await page.goto(withDemo.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await needPlayer(url, browser);
const settle = () => page.evaluate(() => window.taktloft.view.settled());
await page.evaluate(() => window.taktloft.dock.reset());
await page.evaluate(() => window.taktloft.dock.show("mixer"));

const cursor = () => page.evaluate(() => window.taktloft.editorApi.cursorAt());
/** The playback's place and clock, and the page's clock at that moment. */
const where = () =>
  page.evaluate(() => {
    const s = window.taktloft.app.state.playback.status;
    return s.state === "playing" ? { bar: s.bar, offset: s.offset, seconds: s.seconds, at: performance.now() } : null;
  });
const playingNow = async () => (await where()) !== null;
const waitForBar = async (bar) => {
  for (let i = 0; i < 300; i++) {
    const w = await where();
    if (w && w.bar >= bar) return w;
    await sleep(100);
  }
  return null;
};
const stop = async () => {
  if (await playingNow()) await page.locator("#play").click();
  await page.waitForFunction(() => window.taktloft.app.state.playback.status.state === "stopped", null, { timeout: 10000 });
};

/** Starts the song at the first bar with the cursor there, and lets it run to `bar`. */
async function playTo(bar) {
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await settle();
  await page.locator("#play").click();
  return await waitForBar(bar);
}

/** What a switch during playback must show: the cursor on `track`, at or after the bar that was
 * playing when the click was made (never back in the old bar), the playback's own clock going
 * on without a jump, and still playing. */
async function switched(name, track, before, click) {
  await click();
  await page.waitForFunction((t) => window.taktloft.editorApi.cursorAt()?.track === t, track, { timeout: 5000 }).catch(() => undefined);
  await sleep(150);
  const at = await cursor();
  const after = await where();
  check(at?.track === track, `${name}: the cursor is on the track`, at);
  check(at !== null && at.bar >= before.bar, `${name}: in the bar that plays, not the old one (cursor bar ${at?.bar}, playing ${before.bar})`, [at, before]);
  check(after !== null, `${name}: the music still plays`);
  if (after) {
    const real = (after.at - before.at) / 1000;
    const clock = after.seconds - before.seconds;
    check(clock >= 0 && clock <= real + 0.6, `${name}: no seek, the clock moved ${clock.toFixed(2)} s in ${real.toFixed(2)} s`);
  }
}

// ---- From the mixer, beside the score, from the overview and from the search -------------

let before = await playTo(2);
check(before !== null, "the song plays to bar 3 (needs an audio device)");
if (!before) {
  await browser.close();
  process.exit(1);
}
check((await cursor())?.bar === 0, "the cursor was left in the first bar");

await switched("mixer", 1, before, () => page.locator('.track-strip[data-track="1"] .scribble').click());
before = await where();
await switched("header", 2, before, () => page.locator(".track-header[data-track='2'] .track-header-name").first().click());
before = await where();
await page.locator(".dv-tab", { hasText: "Track overview" }).click();
await switched("overview", 0, before, () => page.locator(".overview .ov-name").first().click());
before = await where();
await page.locator("#score").focus();
await page.keyboard.press("Control+k");
await page.locator("#search-input").waitFor({ timeout: 3000 });
await page.keyboard.type("#bass");
await sleep(250);
await switched("search", 2, before, () => page.keyboard.press("Enter"));
await stop();
await page.evaluate(() => window.taktloft.dock.show("mixer"));

// ---- Scrolled away: the view stays ---------------------------------------------------------

// (A narrow window, so that the whole song doesn't fit and the playhead can be out of view.)
await page.setViewportSize({ width: 700, height: 420 });
await sleep(300);
before = await playTo(3);
await page.evaluate(() => {
  // What the wheel does: scrolls, then tells the view (it stops following when the playhead is away).
  window.taktloft.view.scrollBy(-2500, 0);
  window.taktloft.view.userScrolled();
});
await sleep(200);
const view = () => page.evaluate(() => ({ x: window.taktloft.view.x, following: window.taktloft.view.following }));
const scrolled = await view();
check(scrolled.following === false, "scrolled past the playhead, the view stops following", scrolled);
const last = 2; // (the bass: below the guitars, out of view in this small window)
// (Through the search: the bass's name beside the score is out of view and not drawn.)
await page.locator("#score").focus();
await page.keyboard.press("Control+k");
await page.locator("#search-input").waitFor({ timeout: 3000 });
await page.keyboard.type("#bass");
await sleep(250);
await page.keyboard.press("Enter");
await sleep(200);
const kept = await view();
check(Math.abs(kept.x - scrolled.x) < 0.01 && kept.following === false, "a switch doesn't scroll the view to the playhead", [scrolled, kept]);
check((await cursor())?.track === last && (await cursor())?.bar >= 2, "but the cursor is on the track at the playhead", await cursor());
const shownStaff = await page.evaluate(() => {
  const v = window.taktloft.view;
  const model = v.system.modelStaves[v.cursor.staff];
  let top = Infinity;
  let bottom = -Infinity;
  for (const i of [model.standard, model.tab]) {
    const drawn = i >= 0 ? v.system.staves[i] : undefined;
    if (!drawn) continue;
    top = Math.min(top, drawn.top);
    bottom = Math.max(bottom, drawn.top + (drawn.lines - 1) * drawn.lineSpacing);
  }
  return { top, bottom, y: v.y, visible: v.canvas.clientHeight / v.scale };
});
check(shownStaff.top >= shownStaff.y && shownStaff.bottom <= shownStaff.y + shownStaff.visible, "the new track's staff is scrolled into view, up or down", shownStaff);
await stop();
await page.setViewportSize({ width: 1500, height: 1000 });
await sleep(300);
await page.evaluate(() => window.taktloft.dock.show("mixer"));

// ---- A loop that plays stays ----------------------------------------------------------------

await page.evaluate(() => window.taktloft.editorApi.selectBars(3, 4));
await page.locator("#loop").click();
await page.locator("#play").click();
before = await waitForBar(2);
await switched("loop", 1, before, () => page.locator('.track-strip[data-track="1"] .scribble').click());
const loop = await page.evaluate(() => ({ looping: window.taktloft.view.looping, bars: window.taktloft.view.selectedBars() }));
check(loop.looping && loop.bars?.[0] === 2 && loop.bars?.[1] === 3, "the loop is still shown and on", loop);
await stop();
await page.locator("#loop").click();

// A loop on one track can't stay when the cursor goes to another: edits would hit the loop's track.
await page.evaluate(() => window.taktloft.editorApi.selectTrackBars(2, 3, 0, 0));
await page.locator("#loop").click();
await page.locator("#play").click();
before = await waitForBar(2);
await switched("loop on one track", 1, before, () => page.locator('.track-strip[data-track="1"] .scribble').click());
check((await page.evaluate(() => window.taktloft.editorApi.selectedTrackBars())) === null, "the selection is gone: edits go where the cursor is");
await stop();
await page.locator("#loop").click();

// ---- Two quick clicks: the last one wins ----------------------------------------------------

// The engine answers the first click's question late (as a slow one can), the second one at once.
await playTo(1);
let asked = 0;
await page.route("**/api/beat-at*", async (route) => {
  if (asked++ === 0) await sleep(600);
  await route.continue();
});
await page.locator('.track-strip[data-track="1"] .scribble').click();
await page.locator('.track-strip[data-track="2"] .scribble').click();
await sleep(1200);
await page.unroute("**/api/beat-at*");
check(asked === 2 && (await cursor())?.track === 2, "two clicks, the first answered late: the cursor ends on the second track", [asked, await cursor()]);
await stop();

// ---- Stopped: the cursor keeps its bar ------------------------------------------------------

await sleep(500); // (Stop puts the cursor back a moment after the status says stopped)
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 5));
await settle();
await page.locator('.track-strip[data-track="1"] .scribble').click();
await sleep(200);
const idle = await cursor();
check(idle?.track === 1 && idle?.bar === 5, "stopped, a click on a track keeps the cursor's bar", idle);

check(errors.length === 0, "no page errors", errors);
await browser.close();
process.exit(failures ? 1 : 0);
