// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The score's scrollbars (issue #91) and scrolling during playback (issue #109): the bars show
// the camera in both views and with zoom, dragging a thumb, clicking the track and the keys of
// a focused bar scroll; while the song plays, scrolling past the play cursor stops the view
// following it (#331: scrolling to another instrument doesn't), the "Follow playback" button
// appears and brings it back, and so does F. Needs `tools/devserver` with
// the demo song; the playback part needs an audio device (a PulseAudio null sink will do) and a
// SoundFont (TAKTLOFT_SOUNDFONT); without them it checks the view's side with a faked play cursor.
//
//   node scripts/scroll.mjs [URL]

import { launchBrowser } from "./browser.mjs";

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
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const frame = () => page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
const camera = () => page.evaluate(() => ({ x: window.taktloft.view.x, y: window.taktloft.view.y }));
const bar = (axis) => page.locator(`#score-scroll-${axis}`);
const thumb = (axis) => page.locator(`#score-scroll-${axis} .thumb`);
const valueNow = async (axis) => Number(await bar(axis).getAttribute("aria-valuenow"));

async function setUp(mode, zoom) {
  await page.evaluate(
    async ([mode, zoom]) => {
      const v = window.taktloft.view;
      v.setZoom(zoom);
      await v.setMode(mode);
      v.scrollTo(v.isPage ? 0 : -2, 0);
    },
    [mode, zoom],
  );
  await sleep(700); // the page view cuts its systems again after a zoom
  await frame();
}

// ---- The horizontal view --------------------------------------------------------------------

await setUp("horizontal", 1);
check(await bar("x").isVisible(), "the horizontal view has a horizontal scrollbar");
check((await bar("x").getAttribute("role")) === "scrollbar", "it is a scrollbar for screen readers");
check((await bar("x").getAttribute("aria-orientation")) === "horizontal", "with its orientation");
check(Boolean(await bar("x").getAttribute("aria-label")), "and a name");
check((await valueNow("x")) === 0, "at the start of the song it is at 0");
const consistentY = await page.evaluate(
  () => (window.taktloft.view.scrollExtent("y") === null) === document.getElementById("score-scroll-y").hidden,
);
check(consistentY, "the vertical bar is there exactly when the staves don't fit the height");
// A low window: the staves no longer fit, the vertical bar comes, beside the horizontal one.
const fitsHeight = await bar("y").isHidden();
await page.setViewportSize({ width: 1400, height: 420 });
await sleep(300);
await frame();
check(await bar("y").isVisible(), `in a low window the horizontal view gets a vertical bar too (hidden before: ${fitsHeight})`);
const [bx, by] = [await bar("x").boundingBox(), await bar("y").boundingBox()];
check(bx.x + bx.width <= by.x + 0.5, "the two bars don't overlap in the corner");
// Shift+wheel scrolls the staves up and down, however the webview reports it (#320): Chromium
// and WebView2 keep the step in deltaY, WebKitGTK moves it to deltaX.
for (const [how, deltaX, deltaY] of [["in deltaY (Chromium)", 0, 200], ["in deltaX (WebKitGTK)", 200, 0]]) {
  await page.evaluate(() => window.taktloft.view.scrollTo(window.taktloft.view.x, 0));
  await frame();
  const before = await camera();
  await page.evaluate(
    ([deltaX, deltaY]) =>
      document.getElementById("score").dispatchEvent(new WheelEvent("wheel", { deltaX, deltaY, shiftKey: true, bubbles: true, cancelable: true })),
    [deltaX, deltaY],
  );
  await frame();
  const after = await camera();
  check(after.y > before.y && after.x === before.x, `Shift+wheel ${how} scrolls down, not sideways (${before.y.toFixed(1)} -> ${after.y.toFixed(1)})`);
}
// A touchpad follows the fingers (#623): down is down and sideways is sideways, no Shift needed.
for (const [how, deltaX, deltaY] of [["down", 0, 12], ["sideways", 12, 0]]) {
  await page.evaluate(() => window.taktloft.view.scrollTo(0, 0));
  await frame();
  const before = await camera();
  await page.evaluate(
    ([deltaX, deltaY]) =>
      document.getElementById("score").dispatchEvent(new WheelEvent("wheel", { deltaX, deltaY, bubbles: true, cancelable: true })),
    [deltaX, deltaY],
  );
  await frame();
  const after = await camera();
  const ok = how === "down" ? after.y > before.y && after.x === before.x : after.x > before.x && after.y === before.y;
  check(ok, `touchpad fingers ${how} scroll ${how} (${before.x.toFixed(1)},${before.y.toFixed(1)} -> ${after.x.toFixed(1)},${after.y.toFixed(1)})`);
}
await sleep(300); // the touchpad gesture is over
await page.setViewportSize({ width: 1400, height: 900 });
await sleep(300);
await frame();

// The wheel moves the camera; the thumb follows.
const box = await page.locator("#score").boundingBox();
const thumbBefore = await thumb("x").boundingBox();
await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
await page.mouse.wheel(0, 600);
await frame();
const thumbAfter = await thumb("x").boundingBox();
check(thumbAfter.x > thumbBefore.x + 1, `the thumb moves with the camera (${thumbBefore.x.toFixed(0)} -> ${thumbAfter.x.toFixed(0)})`);
check((await valueNow("x")) > 0, "aria-valuenow follows");

// Dragging the thumb scrolls.
await page.evaluate(() => window.taktloft.view.canvas.focus());
const x0 = (await camera()).x;
const t = await thumb("x").boundingBox();
await page.mouse.move(t.x + t.width / 2, t.y + t.height / 2);
await page.mouse.down();
await page.mouse.move(t.x + t.width / 2 + 150, t.y + t.height / 2, { steps: 5 });
await page.mouse.up();
await frame();
const x1 = (await camera()).x;
check(x1 > x0 + 5, `dragging the thumb 150 px scrolls the song (${x0.toFixed(1)} -> ${x1.toFixed(1)} staff spaces)`);
const t2 = await thumb("x").boundingBox();
check(Math.abs(t2.x - t.x - 150) < 4, `and the thumb stays under the pointer (moved ${(t2.x - t.x).toFixed(1)} px)`);
check(
  await page.evaluate(() => document.activeElement?.id === "score"),
  "the score keeps the keyboard focus (typing goes on)",
);

// A click on the track pages.
const width = await page.evaluate(() => window.taktloft.view.widthInStaffSpaces);
const track = await bar("x").boundingBox();
await page.mouse.click(track.x + track.width - 30, track.y + track.height / 2);
await frame();
const x2 = (await camera()).x;
check(Math.abs(x2 - x1 - width * 0.9) < 1, `a click on the track right of the thumb pages right (${(x2 - x1).toFixed(1)} of ${width.toFixed(1)})`);

// The keys of a focused scrollbar; they don't move the score's cursor.
const cursorBefore = await page.evaluate(() => JSON.stringify(window.taktloft.view.cursor));
await bar("x").focus();
await page.keyboard.press("End");
await frame();
check((await valueNow("x")) === 100, "End scrolls to the end of the song");
await page.keyboard.press("Home");
await frame();
check((await valueNow("x")) === 0 && (await camera()).x <= -1.9, "Home back to the start");
await page.keyboard.press("ArrowRight");
await frame();
check((await camera()).x > -1.9, "an arrow key scrolls a little");
check(cursorBefore === (await page.evaluate(() => JSON.stringify(window.taktloft.view.cursor))), "the cursor stays where it was");

// Zoom: more zoom, a smaller thumb.
const small = (await thumb("x").boundingBox()).width;
await page.evaluate(() => window.taktloft.view.setZoom(2));
await frame();
const smaller = (await thumb("x").boundingBox()).width;
check(smaller < small, `zooming in makes the thumb smaller (${small.toFixed(0)} -> ${smaller.toFixed(0)} px)`);
await page.evaluate(() => window.taktloft.view.setZoom(1));

// ---- The page view ------------------------------------------------------------------------

await setUp("page", 1.6);
check(await bar("x").isHidden(), "the page view has no horizontal scrollbar (the systems fill the width)");
check(await bar("y").isVisible(), "but a vertical one");
check((await bar("y").getAttribute("aria-orientation")) === "vertical", "with its orientation");
const y0 = (await camera()).y;
const ty = await thumb("y").boundingBox();
await page.mouse.move(ty.x + ty.width / 2, ty.y + ty.height / 2);
await page.mouse.down();
await page.mouse.move(ty.x + ty.width / 2, ty.y + ty.height / 2 + 120, { steps: 5 });
await page.mouse.up();
await frame();
const y1 = (await camera()).y;
check(y1 > y0 + 5, `dragging the vertical thumb scrolls down (${y0.toFixed(1)} -> ${y1.toFixed(1)})`);
await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
const before = await valueNow("y");
await page.mouse.wheel(0, -400);
await frame();
check((await valueNow("y")) < before, "the wheel scrolls back up and the bar follows");
// Everything fits: no scrollbar.
await setUp("page", 0.3);
const fits = await page.evaluate(() => window.taktloft.view.scrollExtent("y") === null);
if (fits) check(await bar("y").isHidden(), "when the whole song fits, the vertical bar goes away");
else console.log("skip the song doesn't fit at 30 % here");

// ---- Scrolling during playback (#109) ---------------------------------------------------------

await setUp("horizontal", 1);
const follow = page.locator("#follow-playback");
check(await follow.isHidden(), "no follow button while stopped");
await page.evaluate(() => {
  const v = window.taktloft.view;
  v.cursor = null;
  v.clearSelection();
});
await page.locator("#play").click();
const playing = await page
  .waitForFunction(() => window.taktloft.view.playhead !== null && window.taktloft.view.playhead > 1, null, { timeout: 15000 })
  .then(() => true)
  .catch(() => false);
if (!playing) {
  // No audio device: the view's side of it, with a playhead set the way the playback poll
  // in main.ts sets it.
  console.log("skip playback doesn't start here (no audio device?); faking the play cursor");
  await page.evaluate(() => {
    const v = window.taktloft.view;
    v.setPlayhead(10, 1);
    v.followPlayhead();
    v.requestDraw();
  });
  await frame();
  check(await follow.isHidden(), "fake playback: while following, no button");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, 3000);
  await frame();
  check(await page.evaluate(() => !window.taktloft.view.following), "fake playback: the wheel stops the following");
  check(await follow.isVisible(), "fake playback: the follow button appears");
  await follow.click();
  await frame();
  check(await page.evaluate(() => window.taktloft.view.playheadInView()), "fake playback: the button jumps to the play cursor");
  check(await follow.isHidden(), "fake playback: the button goes away");
  await page.evaluate(() => {
    window.taktloft.view.playhead = null;
    window.taktloft.view.requestDraw();
  });
} else {
  check(true, "playback starts (audio device present)");
  check(await follow.isHidden(), "while following, no button");
  // Scroll away with the wheel.
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, 3000);
  await frame();
  check(await page.evaluate(() => !window.taktloft.view.following), "the wheel during playback stops the following");
  check(await follow.isVisible(), "the follow button appears");
  check((await follow.textContent()).trim().length > 0 && Boolean(await follow.getAttribute("aria-label")), "with a label");
  const away = (await camera()).x;
  await sleep(1500);
  check((await camera()).x === away, "the view stays where the user scrolled while the song plays on");
  check(await page.evaluate(() => !window.taktloft.view.playheadInView()), "the play cursor is out of view");
  await follow.click();
  await frame();
  check(await page.evaluate(() => window.taktloft.view.following), "the button turns following on again");
  check(await page.evaluate(() => window.taktloft.view.playheadInView()), "and jumps to the play cursor");
  check(await follow.isHidden(), "the button goes away");
  check(await page.evaluate(() => document.activeElement?.id === "score"), "the score has the focus again");

  // The scrollbar counts as scrolling too.
  const tp = await thumb("x").boundingBox();
  await page.mouse.move(tp.x + tp.width / 2, tp.y + tp.height / 2);
  await page.mouse.down();
  await page.mouse.move(tp.x + tp.width / 2 + 200, tp.y + tp.height / 2, { steps: 4 });
  await page.mouse.up();
  await frame();
  check(await page.evaluate(() => !window.taktloft.view.following), "dragging the scrollbar during playback stops the following");
  check(await follow.isVisible(), "and shows the button");

  // Stop, play again: following again.
  await page.locator("#play").click();
  await frame();
  check(await follow.isHidden(), "stopping playback hides the button");
  await page.locator("#play").click();
  await page.waitForFunction(() => window.taktloft.view.playhead !== null, null, { timeout: 15000 });
  await frame();
  check(await page.evaluate(() => window.taktloft.view.following), "starting playback again follows it again");
  check(await follow.isHidden(), "without the button");

  // The page view: scrolling up and down stops the following there too.
  await page.locator("#play").click();
  await setUp("page", 1.6);
  await page.locator("#play").click();
  await page.waitForFunction(() => window.taktloft.view.playhead !== null, null, { timeout: 15000 });
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, 4000);
  await frame();
  check(await follow.isVisible(), "page view: the wheel shows the follow button");
  await follow.click();
  await frame();
  check(await page.evaluate(() => window.taktloft.view.playheadInView()), "page view: the button brings the playing system into view");
  await page.locator("#play").click();
}

// ---- Scrolling near the play cursor keeps following; F follows again (#331) ------------------
// With a faked play cursor (the playback poll in main.ts sets it the same way and calls
// followPlayhead once per frame), so this runs without an audio device too.

await page.request.post(new URL("api/pause", url).href);
await frame();
await page.setViewportSize({ width: 1400, height: 420 }); // the staves don't fit the height
await setUp("horizontal", 1);
const fake = (x, bar) =>
  page.evaluate(
    ([x, bar]) => {
      const v = window.taktloft.view;
      v.playhead = null;
      v.setPlayhead(x, bar);
      v.followPlayhead();
      v.requestDraw();
    },
    [x, bar],
  );
const following = () => page.evaluate(() => window.taktloft.view.following);
await page.evaluate(() => {
  window.taktloft.view.cursor = null;
  window.taktloft.view.clearSelection();
});
const startX = (await camera()).x;
const playWidth = await page.evaluate(() => window.taktloft.view.widthInStaffSpaces);
await fake(startX + playWidth * 0.4, 1);
await frame();
const low = await page.locator("#score").boundingBox();
await page.mouse.move(low.x + low.width / 2, low.y + low.height / 2);
await page.keyboard.down("Shift");
await page.mouse.wheel(0, 200);
await page.keyboard.up("Shift");
await frame();
check((await camera()).y > 0, "#331: Shift+wheel scrolls down to the next instrument");
check(await following(), "#331: scrolling up and down in the horizontal view keeps following");
check(await follow.isHidden(), "#331: without the follow button");
await page.mouse.wheel(0, 40);
await frame();
check(await following(), "#331: a short sideways scroll that keeps the play cursor in reach keeps following");
await page.mouse.wheel(0, 3000);
await frame();
check(!(await following()), "#331: scrolling sideways past the play cursor stops the following");
check(await follow.isVisible(), "#331: and shows the follow button");
await page.locator("#score").focus();
await page.keyboard.press("f");
await frame();
check(await following(), "#331: F follows playback again");
check(await page.evaluate(() => window.taktloft.view.playheadInView()), "#331: and jumps to the play cursor");
check(await follow.isHidden(), "#331: the button goes away");
check(/\(F\)/.test((await follow.getAttribute("title")) ?? ""), "#331: the button's tooltip names the key");

// The page view, with lines taller than the window: scrolling within the line that plays keeps
// following, the next line keeps the same instruments in view, far away it stops.
await setUp("page", 1.6);
const layout = await page.evaluate(() => {
  const v = window.taktloft.view;
  return {
    systems: v.systems.map((s) => s.first),
    tops: v.systems.map((_, k) => v.systemTop(k)),
    height: Math.min(...v.systems.map((s) => s.height)),
    staves: v.systems.map((s) => s.staffTops),
    visible: v.canvas.clientHeight / v.scale,
  };
});
await fake(5, layout.systems[0]);
await frame();
await page.mouse.wheel(0, 120);
await frame();
const down = (await camera()).y;
check(down > 0 && (await following()), "#331: page view: scrolling within the line that plays keeps following");
if (layout.systems.length > 1 && layout.height > layout.visible) {
  // The music goes on to the next line (fake() would start playback afresh).
  await page.evaluate((bar) => {
    const v = window.taktloft.view;
    v.setPlayhead(5, bar);
    v.followPlayhead();
  }, layout.systems[1]);
  // The first staff in view is where it was in the line before.
  const k = Math.max(0, layout.staves[0].findIndex((top) => top >= down - layout.tops[0]));
  const offset = (await camera()).y - layout.tops[1] - layout.staves[1][k] + layout.staves[0][k];
  check(
    Math.abs(offset - (down - layout.tops[0])) < 0.5,
    `#331: page view: the next line keeps the instruments in view (offset ${offset.toFixed(1)}, was ${(down - layout.tops[0]).toFixed(1)})`,
  );
} else {
  console.log("skip the page view's lines fit the window here");
}
await page.mouse.wheel(0, 8000);
await frame();
check(!(await following()), "#331: page view: scrolling the line that plays out of view stops the following");
await page.keyboard.press("f");
await frame();
check((await following()) && (await page.evaluate(() => window.taktloft.view.playheadInView())), "#331: page view: F brings it back");
await page.evaluate(() => {
  window.taktloft.view.playhead = null;
  window.taktloft.view.requestDraw();
});
await page.setViewportSize({ width: 1400, height: 900 });

await page.request.post(new URL("api/pause", url).href);
await setUp("horizontal", 1);
await browser.close();
if (failures > 0) {
  console.log(`${failures} check(s) failed`);
  process.exit(1);
}
console.log("scroll checks passed");

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
