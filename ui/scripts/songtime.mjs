// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The time cell of the transport's display (#645): the song's playing time and where the
// playhead or the cursor is, as m:ss. Checks that
//   - it shows the cursor's time while stopped (0:00 at the start, later in a later bar) and
//     the length the engine reports,
//   - it shows the playhead's time while playing (a status as the player reports it) and goes
//     back to the cursor's time when stopped,
//   - at the smallest and largest interface size, at a laptop's width and in small windows,
//     the cell is whole (nothing cut off), overlaps no other cell, stays inside the window,
//     can be clicked, and the page doesn't scroll sideways (#627, #629),
//   - the transport stays on one row from 1280 px wide at the default size, also with a wide
//     fallback font (machines without Inter).
// Needs `tools/devserver` with the demo song (no audio device needed).
//
//   node scripts/songtime.mjs [URL]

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

function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}

/** A fresh page with the interface size `size` (percent) in a window of `width` × `height`. */
async function open(width, height, size, language = "en") {
  const context = await browser.newContext({ viewport: { width, height } });
  await context.addInitScript(([p, language]) => {
    if (!sessionStorage.getItem("songtime-test")) {
      localStorage.clear();
      localStorage.setItem("uiSize", String(p));
      localStorage.setItem("language", language);
      // The size is in today's unit (an older unit is converted, see settings.mjs).
      localStorage.setItem("sizeUnit", "2");
      sessionStorage.setItem("songtime-test", "1");
    }
  }, [size, language]);
  const page = await context.newPage();
  page.on("pageerror", (e) => check(false, `page error: ${e.message}`));
  await page.goto(demoUrl(url));
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, {
    timeout: 30000,
  });
  // The cell reads the inspection, which arrives a moment after the start.
  await page.waitForFunction(() => /\d:\d\d \/ \d+:\d\d/.test(document.querySelector(".lcd-time b")?.textContent ?? ""), null, {
    timeout: 10000,
  });
  return page;
}

/** A wide fallback font, as on machines without Inter. */
const WIDE_FONT = 'html, body, button, input, select { font-family: "DejaVu Sans", Verdana, sans-serif !important; }';

const cell = (page) => page.evaluate(() => document.querySelector(".lcd-time b").textContent.replace(/\s+/g, " ").trim());
const seconds = (text) => text.split(":").reduce((total, part) => total * 60 + Number(part), 0);
/** "0:28 / 1:09" as [28, 69]. */
const parse = (text) => text.split(" / ").map(seconds);

// ---- What it shows -------------------------------------------------------------------------
{
  const page = await open(1400, 900, 100);
  const label = await page.evaluate(() => document.querySelector(".lcd-time small").textContent);
  check(label === "Time", `the cell is labelled "${label}"`);
  const [start, length] = parse(await cell(page));
  check(start === 0, "stopped at the start of the song: 0:00");
  const engine = await page.evaluate(async () => (await window.taktloft.editorApi.inspect(true)).timing.songSeconds);
  check(Math.abs(length - engine) <= 0.5, `the length is the engine's (${engine.toFixed(1)} s shows as ${length} s)`);
  check(length > 10 && length < 600, "the demo song plays for between ten seconds and ten minutes");

  // A click in the score moves the cursor to a later bar: its time follows.
  await page.locator("#dock").click({ position: { x: 700, y: 200 } });
  await page.waitForFunction(() => !document.querySelector(".lcd-time b").textContent.startsWith("0:00"), null, { timeout: 5000 }).catch(() => {});
  const [later, sameLength] = parse(await cell(page));
  check(later > 0 && later < length, `the cursor in a later bar shows a later time (${later} s of ${length} s)`);
  check(sameLength === length, "the length doesn't change with the cursor");

  // Playing: the playhead's time, as the player reports it (the song's own time).
  const status = (s) => page.evaluate((s) => window.taktloft.app.set("playback", "status", s), s);
  await status({ state: "playing", bar: 5, offset: 0.25, seconds: 12.9, x: null });
  const [playhead] = parse(await cell(page));
  check(playhead === 12, `while playing it shows the playhead's time, rounded down (${playhead} s for 12.9 s)`);
  await status({ state: "playing", bar: 31, offset: 1, seconds: length + 0.4, x: null });
  const [end] = parse(await cell(page));
  check(end === length, "at the very end it never reads past the length");
  await status({ state: "countIn", beat: 2, beats: 4 });
  const [counting] = parse(await cell(page));
  check(counting === later, "during the count-in it shows where the cursor is");
  await status({ state: "stopped" });
  const [back] = parse(await cell(page));
  check(back === later, "stopped again, it shows the cursor's time");
  const hint = await page.evaluate(() => document.querySelector(".lcd-time").title);
  check(hint.length > 20, "the cell explains itself in a tooltip");
  await page.context().close();
}

// ---- Sizes and windows ---------------------------------------------------------------------
// [window width, height, interface size %]: the smallest and largest size, laptop widths, and
// small windows (a small window at a large size stands in for browser zoom).
const CASES = [
  [1280, 800, 100],
  [1366, 768, 100],
  [1400, 900, 100],
  [1500, 900, 100],
  [1920, 1080, 100],
  [1280, 800, 80],
  [1280, 800, 200],
  [960, 640, 200],
  [800, 600, 125],
  [560, 420, 80],
  [480, 360, 200],
];
for (const [width, height, size] of CASES) {
  const label = `${width}×${height} at ${size} %`;
  const page = await open(width, height, size);
  const m = await page.evaluate(() => {
    const rect = (e) => e.getBoundingClientRect();
    const time = document.querySelector(".lcd-time");
    const lcd = document.querySelector(".lcd");
    const cells = [...lcd.children].map(rect);
    const t = rect(time);
    const overlap = cells.some((c, i) => cells.some((o, j) => j > i && c.left < o.right - 0.5 && o.left < c.right - 0.5 && c.top < o.bottom && o.top < c.bottom));
    const middle = document.elementFromPoint(t.left + t.width / 2, t.top + t.height / 2);
    const transport = rect(document.querySelector("#transport"));
    return {
      left: t.left,
      right: t.right,
      top: t.top,
      bottom: t.bottom,
      whole: time.scrollWidth <= time.clientWidth + 1 && lcd.scrollWidth <= lcd.clientWidth + 1,
      overlap,
      clickable: !!middle?.closest(".lcd-time"),
      sideways: document.documentElement.scrollWidth > window.innerWidth,
      inside: t.left >= 0 && t.right <= window.innerWidth && t.top >= 0,
      transportHeight: transport.height,
      zoom: Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")),
      width: window.innerWidth,
    };
  });
  check(m.whole, `${label}: nothing in the display is cut off`);
  check(!m.overlap, `${label}: the cells don't overlap`);
  check(m.inside, `${label}: the time cell is inside the window`);
  check(m.clickable, `${label}: the time cell can be clicked`);
  check(!m.sideways, `${label}: the page doesn't scroll sideways`);
  // The default size at a laptop's width: the transport keeps one row (its minimum height is 44
  // px at the unscaled size).
  if (size === 100 && width >= 1280) {
    check(m.transportHeight <= 44 * m.zoom + 2, `${label}: the transport stays on one row (${Math.round(m.transportHeight)} px high)`);
    const wide = await page.evaluate((font) => {
      const style = document.createElement("style");
      style.textContent = font;
      document.head.append(style);
      return document.querySelector("#transport").getBoundingClientRect().height;
    }, WIDE_FONT);
    check(wide <= 44 * m.zoom + 2, `${label}: also with a wide font (${Math.round(wide)} px high)`);
  }
  await page.context().close();
}

// German has the longer words. A button's icon must not go to make room for them.
for (const width of [1280, 1366, 1400]) {
  const page = await open(width, 800, 100, "de");
  const found = await page.evaluate((font) => {
    const transport = document.querySelector("#transport");
    const height = () => transport.getBoundingClientRect().height;
    const icons = () => [...transport.querySelectorAll("button svg")].map((e) => e.getBoundingClientRect().width);
    const [before, shown] = [height(), icons()];
    const style = document.createElement("style");
    style.textContent = font;
    document.head.append(style);
    return {
      loop: document.querySelector("#loop, .loop")?.textContent,
      language: document.documentElement.lang,
      heights: [before, height()],
      // What is left of the row (0 once it wraps), and how wide the groups are.
      room: Math.round(transport.querySelector(".spacer").getBoundingClientRect().width),
      groups: [...transport.children].map((e) => Math.round(e.getBoundingClientRect().width)),
      icons: shown.every((w, k) => Math.abs(w - icons()[k]) < 0.5) && shown.length > 8,
      sideways: document.documentElement.scrollWidth > window.innerWidth,
      zoom: Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")),
    };
  }, WIDE_FONT);
  const label = `${width} px wide in German`;
  check(found.language === "de", `${label}: the page is German`);
  check(found.heights.every((h) => h <= 44 * found.zoom + 2), `${label}: the transport stays on one row, also with a wide font (${found.heights.map(Math.round).join(", ")} px high, ${found.room} px left; ${found.groups.join(" ")})`);
  check(found.icons && !found.sideways, `${label}: every icon stays, and nothing goes sideways`);
  await page.context().close();
}

await browser.close();
if (failures) {
  console.log(`${failures} check(s) failed`);
  process.exit(1);
}
