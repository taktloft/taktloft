// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The interface size setting in a real browser (M1 check 5): for every size, the toolbar, the
// icon rail, the panel tabs and the status bar grow with it (CSS `zoom`), the score canvas and
// the score's own scale don't, nothing scrolls sideways, and real mouse clicks still hit the
// toolbar's buttons: Page view, the View menu (opens under its button, inside the window) and
// the gear (the settings panel opens inside the window; on the start page, the dialog does).
// The default layout leaves the score its share of the dock.
// Finally, choosing a size in the settings applies at once and is remembered after a reload.
// Needs `tools/devserver` with the demo song.
//
//   node scripts/uisize.mjs [URL] [--shots DIR]
//
// On Windows, CHROMIUM can name Edge (msedge.exe), the engine of WebView2.

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
// 100 % is 0.9 of the unscaled size (#350).
const BASE = 0.9;
const SIZES = [80, 90, 100, 110, 125, 150, 175, 200];
const WIDTH = 1200;
const HEIGHT = 800;
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}

const errors = [];

/** A fresh page (nothing remembered but the interface size `percent`) in the Desk layout. */
async function open(percent) {
  const context = await browser.newContext({ viewport: { width: WIDTH, height: HEIGHT } });
  // A clean start on the first load only; a reload keeps what the page saved.
  await context.addInitScript((p) => {
    if (!sessionStorage.getItem("uisize-test")) {
      localStorage.clear();
      localStorage.setItem("uiSize", String(p));
      // The size is in today's unit (an older unit is converted, see settings.mjs).
      localStorage.setItem("sizeUnit", "2");
      sessionStorage.setItem("uisize-test", "1");
    }
  }, percent);
  const page = await context.newPage();
  page.on("pageerror", (e) => errors.push(`${percent} %: ${e.message}`));
  await page.goto(demoUrl(url));
  await ready(page);
  return page;
}

async function ready(page) {
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(300);
}

const zoomOf = (page) =>
  page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom").trim());

const measure = (page) =>
  page.evaluate(() => {
    const rect = (selector) => document.querySelector(selector).getBoundingClientRect();
    return {
      zoom: getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom").trim(),
      toolbar: rect("#toolbar").height,
      titlebar: rect("#titlebar").height,
      statusbar: rect("#statusbar").height,
      compact: document.body.dataset.compact === "true",
      rail: rect("#rail").width,
      tab: rect(".dv-tab").height,
      // The score panel (the canvas and the track names beside it, #95).
      score: rect('.tl-panel[data-panel="score"]').toJSON(),
      dock: { width: document.getElementById("dock").clientWidth, height: document.getElementById("dock").clientHeight },
      // The areas beside the score: are they down to their minimum, across and down?
      atMinimum: (() => {
        const groups = window.taktloft.dock.api.groups.filter(
          (g) => g.api.location.type === "grid" && g.api.isVisible && !g.panels.some((p) => p.id === "score"),
        );
        const s = rect('.tl-panel[data-panel="score"]');
        const across = groups.filter((g) => { const r = g.element.getBoundingClientRect(); return r.right <= s.left + 2 || r.left >= s.right - 2; });
        const down = groups.filter((g) => { const r = g.element.getBoundingClientRect(); return r.bottom <= s.top + 2 || r.top >= s.bottom - 2; });
        return {
          width: across.every((g) => g.width <= g.minimumWidth + 2),
          height: down.every((g) => g.height <= g.minimumHeight + 2),
        };
      })(),
      scrollWidth: document.documentElement.scrollWidth,
      scrollHeight: document.documentElement.scrollHeight,
      scale: window.taktloft.view.scale,
    };
  });

/** Where `selector` is, or null when it isn't on the page. */
const box = (page, selector) =>
  page.evaluate((s) => document.querySelector(s)?.getBoundingClientRect().toJSON() ?? null, selector);

const inside = (r) => r.left >= -1 && r.top >= -1 && r.right <= WIDTH + 1 && r.bottom <= HEIGHT + 1;

/** Clicks the middle of `selector` with the mouse, as a user would, once it stands still and
 *  nothing covers it (Playwright's checks; a click that can't land throws). In the compact
 *  layout (#647: 1200×800 at 175 % and more) a control of the transport is in the ⋯ menu:
 *  open it first. */
async function click(page, selector) {
  const inMenu = await page.evaluate((s) => !!document.querySelector(s)?.closest("#more-menu[hidden]"), selector);
  if (inMenu) await page.click("#more");
  await page.locator(selector).click({ timeout: 10000 });
}

let base = null;
for (const size of SIZES) {
  const page = await open(size);
  const m = await measure(page);
  if (size === 100) base = m;
  const label = `${size} %`;
  check(Math.abs(Number(m.zoom) - (size / 100) * BASE) < 1e-9, `${label}: --ui-zoom is ${m.zoom}`);
  check(m.scrollWidth <= WIDTH, `${label}: nothing scrolls sideways (${m.scrollWidth} <= ${WIDTH})`);
  check(m.scrollHeight <= HEIGHT, `${label}: nothing scrolls down (${m.scrollHeight} <= ${HEIGHT})`);
  // The default layout leaves the score 40 % of the dock (dock.ts, SCORE_SHARE), unless the
  // panels beside it are down to their minimum (a small window at a large size).
  for (const [axis, word] of [["width", "across"], ["height", "down"]]) {
    const share = m.score[axis] / m.dock[axis];
    check(
      share >= 0.4 - 0.01 || m.atMinimum[axis],
      `${label}: the score keeps room ${word} (${Math.round(m.score[axis])} of ${m.dock[axis]} px${share < 0.39 ? ", the panels beside it at their minimum" : ""})`,
    );
  }
  if (shots) await page.screenshot({ path: `${shots}/uisize-${size}.png` });

  // Toolbar buttons under a real mouse: the view toggle, there and back. The page starts in the
  // view the last one left on the server (it sends its view every second), which can be the page
  // view when that one closed soon after its second click (#652).
  const pressed = () => page.getAttribute("#page-view", "aria-pressed");
  const before = await pressed();
  const [there, back] = before === "true" ? ["horizontal", "page"] : ["page", "horizontal"];
  await click(page, "#page-view");
  check((await pressed()) === (before === "true" ? "false" : "true"), `${label}: clicking Page view switches the view (to the ${there} view)`);
  await click(page, "#page-view");
  check((await pressed()) === before, `${label}: clicking it again switches back (to the ${back} view)`);

  // The View menu opens under its button, inside the window.
  await click(page, "#view-menu-button");
  const menu = await box(page, "#view-menu");
  const menuButton = await box(page, "#view-menu-button");
  check(menu !== null, `${label}: the View menu opens`);
  if (menu) {
    check(inside(menu), `${label}: the View menu is inside the window`);
    check(
      Math.abs(menu.top - menuButton.bottom) <= 6 * (size / 100) && Math.abs(menu.left - menuButton.left) <= 2,
      `${label}: the View menu sits under its button`,
    );
  }
  await page.keyboard.press("Escape");
  check((await box(page, "#view-menu")) === null, `${label}: Esc closes the View menu`);

  // The gear opens the settings, floating inside the window, and closes them again.
  await click(page, "#settings");
  await page.waitForSelector(".settings", { timeout: 3000 }).catch(() => undefined);
  const settings = await box(page, ".settings");
  check(settings !== null, `${label}: the gear opens the settings`);
  if (settings) check(inside(settings), `${label}: the settings are inside the window`);
  check(
    (await page.evaluate(() => document.querySelector("#setting-uiSize")?.value)) === String(size),
    `${label}: the settings show this size`,
  );
  await click(page, "#settings");
  check(!(await page.evaluate(() => window.taktloft.dock.isVisible("settings"))), `${label}: the gear closes them`);

  // On the start page the gear opens a dialog instead: inside the window too.
  await page.evaluate(() => {
    document.body.dataset.landing = "true";
  });
  await click(page, "#settings");
  await page.waitForSelector("#settings-dialog[open]", { timeout: 3000 }).catch(() => undefined);
  const dialog = await box(page, "#settings-dialog[open]");
  check(dialog !== null, `${label}: on the start page the gear opens the dialog`);
  if (dialog) {
    check(
      inside(dialog),
      `${label}: the dialog is inside the window (${Math.round(dialog.left)},${Math.round(dialog.top)} – ${Math.round(dialog.right)},${Math.round(dialog.bottom)})`,
    );
  }
  await page.keyboard.press("Escape");
  await page.evaluate(() => {
    document.body.dataset.landing = "false";
  });

  await page.context().close();
  if (size === 200 && base && m.compact) {
    // 1200×800 at 200 % is the compact layout (#647): one top bar, no status bar.
    check(m.toolbar >= 1.8 * base.titlebar, `200 %: the top bar grew (${base.titlebar} -> ${m.toolbar} px)`);
  } else if (size === 200 && base) {
    check(m.toolbar >= 1.8 * base.toolbar, `200 %: the toolbar grew (${base.toolbar} -> ${m.toolbar} px)`);
    check(m.statusbar >= 1.8 * base.statusbar, `200 %: the status bar grew (${base.statusbar} -> ${m.statusbar} px)`);
    check(m.rail >= 1.8 * base.rail, `200 %: the icon rail grew (${base.rail} -> ${m.rail} px)`);
    check(m.tab >= 1.8 * base.tab, `200 %: the panel tabs grew (${base.tab} -> ${m.tab} px)`);
  }
  if (base) check(m.scale === base.scale, `${label}: the score's own scale is unchanged (${m.scale})`);
}

// Choosing a size in the settings applies at once and is remembered after a reload.
{
  const page = await open(100);
  await click(page, "#settings");
  await page.waitForSelector("#setting-uiSize");
  await page.selectOption("#setting-uiSize", "150");
  check((await zoomOf(page)) === "1.35", `choosing 150 % applies at once (--ui-zoom ${await zoomOf(page)})`);
  check((await page.evaluate(() => localStorage.getItem("uiSize"))) === "150", "and is stored");
  await page.reload();
  await ready(page);
  check((await zoomOf(page)) === "1.35", "and is still 150 % after a reload");
  await page.context().close();
}

check(errors.length === 0, `no script errors${errors.length ? `: ${errors.join("; ")}` : ""}`);
await browser.close();
console.log(failed ? `${failed} check(s) failed` : "all checks passed");
process.exit(failed ? 1 : 0);
