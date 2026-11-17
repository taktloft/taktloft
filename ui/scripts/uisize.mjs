// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The interface size setting in a real browser (plan §17, M1 step 13): for every size, the
// toolbar, track panel and status bar grow with it (CSS `zoom`), the score canvas and the
// score's own scale don't, nothing scrolls sideways, and real mouse clicks still hit the
// toolbar's buttons and land the settings popover under its button. Also changes the size
// through the popover. Needs `tools/devserver` (the demo song is enough).
//
//   node scripts/uisize.mjs [URL] [--shots DIR]
//
// On Windows, CHROMIUM can name Edge (msedge.exe), the engine of WebView2.

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8326/";
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
const SIZES = [90, 100, 110, 125, 150, 175, 200];
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

/** A fresh page with the interface size `percent` remembered, in the horizontal view. */
async function open(percent) {
  const page = await browser.newPage({ viewport: { width: 1200, height: 800 } });
  await page.addInitScript((p) => {
    localStorage.setItem("uiSize", String(p));
    localStorage.setItem("view", "horizontal");
  }, percent);
  await page.goto(url);
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await page.waitForTimeout(300);
  return page;
}

const measure = (page) =>
  page.evaluate(() => {
    const rect = (id) => document.getElementById(id).getBoundingClientRect();
    const v = window.taktloft.view;
    return {
      zoom: getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom").trim(),
      toolbar: rect("toolbar").height,
      statusbar: rect("statusbar").height,
      tracks: rect("tracks").width,
      canvas: { width: rect("score").width, height: rect("score").height, right: rect("score").right },
      scrollWidth: document.documentElement.scrollWidth,
      innerWidth: window.innerWidth,
      scale: v.scale,
    };
  });

/** Clicks the middle of `selector` with the mouse, as a user would. */
async function click(page, selector) {
  const box = await page.locator(selector).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
}

let base = null;
for (const size of SIZES) {
  const page = await open(size);
  const m = await measure(page);
  if (size === 100) base = m;
  const label = `${size} %`;
  check(Math.abs(Number(m.zoom) - size / 100) < 1e-9, `${label}: --ui-zoom is ${m.zoom}`);
  check(m.scrollWidth <= m.innerWidth, `${label}: nothing scrolls sideways (${m.scrollWidth} <= ${m.innerWidth})`);
  check(m.canvas.height >= 0.4 * 800, `${label}: the score keeps room (${Math.round(m.canvas.height)} px high)`);
  check(Math.abs(m.canvas.right - m.innerWidth) <= 1, `${label}: the score reaches the right edge`);
  if (shots) await page.screenshot({ path: `${shots}/uisize-${size}.png` });

  // Toolbar buttons under a real mouse: the view toggle, there and back.
  const pressed = () => page.getAttribute("#page-view", "aria-pressed");
  await click(page, "#page-view");
  check((await pressed()) === "true", `${label}: clicking Page view switches to it`);
  await click(page, "#page-view");
  check((await pressed()) === "false", `${label}: clicking it again switches back`);

  // The settings popover opens under its button, inside the window.
  await click(page, "#settings");
  const popover = await page.evaluate(() => {
    const panel = document.getElementById("settings-panel")?.getBoundingClientRect();
    const button = document.getElementById("settings").getBoundingClientRect();
    return panel && { panel: panel.toJSON(), button: button.toJSON(), width: window.innerWidth, height: window.innerHeight };
  });
  check(!!popover, `${label}: the settings popover opens`);
  if (popover) {
    const { panel, button } = popover;
    check(
      panel.left >= 0 && panel.right <= popover.width + 1 && panel.bottom <= popover.height + 1,
      `${label}: the popover is inside the window`,
    );
    check(Math.abs(panel.top - button.bottom) <= 6 * (size / 100), `${label}: the popover sits under its button`);
    // Right-aligned to its button, unless that would stick out on the left (a wrapped
    // toolbar puts the button near the left edge): then it starts at the left margin.
    const fits = button.right - panel.width >= 4;
    check(
      fits ? Math.abs(panel.right - button.right) <= 2 : Math.abs(panel.left - 4) <= 2,
      `${label}: the popover lines up with its button (${fits ? "right edges" : "moved in from the left"})`,
    );
  }
  await page.keyboard.press("Escape");
  await page.close();
  if (size === 200 && base) {
    check(m.toolbar >= 1.8 * base.toolbar, `200 %: the toolbar grew (${base.toolbar} -> ${m.toolbar} px)`);
    check(m.statusbar >= 1.8 * base.statusbar, `200 %: the status bar grew (${base.statusbar} -> ${m.statusbar} px)`);
    check(m.tracks >= 1.5 * base.tracks || base.tracks === 0, `200 %: the track panel grew (${base.tracks} -> ${m.tracks} px)`);
    check(m.scale === base.scale, `200 %: the score's own scale is unchanged (${m.scale})`);
  }
}

// Changing the size in the popover applies at once and is remembered.
{
  const page = await open(100);
  await click(page, "#settings");
  await page.selectOption("#ui-size", "150");
  const zoom = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom").trim());
  check(zoom === "1.5", `choosing 150 % applies at once (--ui-zoom ${zoom})`);
  check((await page.evaluate(() => localStorage.getItem("uiSize"))) === "150", "and is remembered");
  await page.close();
}

await browser.close();
console.log(failed ? `${failed} check(s) failed` : "all checks passed");
process.exit(failed ? 1 : 0);
