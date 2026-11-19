// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The panel shell in a real browser (M2 UI shell): docking to every edge (with the View menu
// and with the mouse), the score refusing tabs on its centre, resizing, the saved layout,
// reset, pop-out windows (the same Solid code that runs in the desktop app), theme in the
// pop-out, and the function keys. Needs `tools/devserver` with the demo song.
//
//   node scripts/panels.mjs [URL]

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
// A clean start on the first load only; reloads keep what the page saved.
await context.addInitScript(() => {
  if (!sessionStorage.getItem("panels-test")) {
    localStorage.clear();
    sessionStorage.setItem("panels-test", "1");
  }
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await page.waitForTimeout(500);
// The server keeps which tracks are shown between runs: start with all of them.
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));

const box = async (selector, p = page) => {
  const b = await p.locator(selector).first().boundingBox();
  return b;
};
const settle = (ms = 400) => page.waitForTimeout(ms);
const panelBox = (id) => box(`.tl-panel[data-panel="${id}"]`);

/** Opens the View menu with the keyboard and picks the item that matches `selector`. */
async function pickFromMenu(selector, p = page) {
  await p.locator("#view-menu-button").focus();
  await p.keyboard.press("Enter");
  await p.waitForSelector("#view-menu");
  for (let k = 0; k < 20; k++) {
    const match = await p.evaluate((s) => document.activeElement?.matches(s) ?? false, selector);
    if (match) break;
    await p.keyboard.press("ArrowDown");
  }
  await p.keyboard.press("Enter");
  await settle();
}

const savedLayout = () => page.evaluate(() => JSON.parse(localStorage.getItem("layout") ?? "null"));

// ---- 1. The default layout ------------------------------------------------------------------

let tracks = await panelBox("tracks");
let score = await panelBox("score");
check(tracks && score && tracks.x + tracks.width <= score.x + 2, "the track panel is left of the score");
check(
  await page.evaluate(() => {
    const top = (id) => window.taktloft.dock.api.getPanel(id).group.element.getBoundingClientRect().top;
    return Math.abs(top("tracks") - top("score")) < 3;
  }),
  "panel and score start at the same height",
);
check((await page.locator("#score").evaluate((c) => c.closest(".tl-panel")?.dataset.panel)) === "score", "the canvas is in the score panel");
check((await page.locator("#score").getAttribute("id")) === "score", "the canvas keeps its id");
check((await page.locator('.dv-tab:has-text("Tracks")').count()) === 1, "the track panel has a tab");
check(await page.evaluate(() => window.taktloft.dock.api.getPanel("score").group.header.hidden), "the score has no tab header");

// ---- 2. Dock to every edge with the View menu -----------------------------------------------

await page.keyboard.press("F9");
await settle(200);
const focusedInPanel = () =>
  page.evaluate(() => document.activeElement?.closest?.('.tl-panel[data-panel="tracks"]') !== null && document.activeElement?.closest?.(".tl-panel") !== null);
check(await focusedInPanel(), "F9 focuses the track panel");
const relative = async (edge) => {
  const t = await panelBox("tracks");
  const s = await panelBox("score");
  if (edge === "right") return t.x >= s.x + s.width - 2;
  if (edge === "left") return t.x + t.width <= s.x + 2;
  if (edge === "bottom") return t.y >= s.y + s.height - 2;
  return t.y + t.height <= s.y + 2;
};
for (const edge of ["right", "bottom", "top", "left"]) {
  await pickFromMenu(`[data-move="${edge}"]`);
  check(await relative(edge), `the View menu moves the panel to the ${edge}`);
  score = await panelBox("score");
  check(score.width > 300 && score.height > 200, `the score keeps its size with the panel at the ${edge}`);
}
const canvasOk = await page.evaluate(() => {
  const c = document.getElementById("score");
  return c.clientWidth > 300 && window.taktloft.view.canvas === c;
});
check(canvasOk, "the canvas is the same element after the moves and has a size");

// A real drag: the tab onto the right edge of the score.
{
  const tab = await box('.dv-tab:has-text("Tracks")');
  const s = await panelBox("score");
  await page.mouse.move(tab.x + tab.width / 2, tab.y + tab.height / 2);
  await page.mouse.down();
  await page.mouse.move(tab.x + tab.width / 2 + 20, tab.y + 20, { steps: 4 });
  await page.mouse.move(s.x + s.width - 30, s.y + s.height / 2, { steps: 12 });
  await page.waitForTimeout(250);
  await page.mouse.up();
  await settle();
  check(await relative("right"), "dragging the tab onto the score's right edge docks it there");
}

// ---- 3. Nothing is dropped onto the score's centre ------------------------------------------

{
  const before = await page.evaluate(() => window.taktloft.dock.api.groups.length);
  const tab = await box('.dv-tab:has-text("Tracks")');
  const s = await panelBox("score");
  await page.mouse.move(tab.x + tab.width / 2, tab.y + tab.height / 2);
  await page.mouse.down();
  await page.mouse.move(tab.x + tab.width / 2 - 20, tab.y + 20, { steps: 4 });
  await page.mouse.move(s.x + s.width / 2, s.y + s.height / 2, { steps: 12 });
  await page.waitForTimeout(250);
  await page.mouse.up();
  await settle();
  const after = await page.evaluate(() => ({
    groups: window.taktloft.dock.api.groups.length,
    same: window.taktloft.dock.api.getPanel("tracks").group.id === window.taktloft.dock.api.getPanel("score").group.id,
  }));
  check(!after.same && after.groups === before, "dropping on the score's centre is refused (no tab)");
  check(await relative("right"), "the panel stays where it was");
}

// ---- 4. Resize ------------------------------------------------------------------------------

await pickFromMenu('[data-move="left"]');
{
  const t0 = await panelBox("tracks");
  const w0 = await page.evaluate(() => document.getElementById("score").clientWidth);
  const sashes = await page.locator(".dv-sash").all();
  let sash = null;
  for (const candidate of sashes) {
    const b = await candidate.boundingBox();
    if (b && b.width < 12 && b.height > 200 && Math.abs(b.x + b.width / 2 - (t0.x + t0.width)) < 8) sash = b;
  }
  check(sash !== null, "there is a sash between the panel and the score");
  if (sash) {
    await page.mouse.move(sash.x + sash.width / 2, sash.y + sash.height / 2);
    await page.mouse.down();
    await page.mouse.move(sash.x + sash.width / 2 + 40, sash.y + sash.height / 2, { steps: 5 });
    await page.mouse.move(sash.x + sash.width / 2 + 80, sash.y + sash.height / 2, { steps: 5 });
    await page.mouse.up();
    await settle();
    const t1 = await panelBox("tracks");
    const w1 = await page.evaluate(() => document.getElementById("score").clientWidth);
    check(Math.abs(t1.width - t0.width - 80) <= 6, `dragging the sash by 80 px widens the panel (${t0.width.toFixed(0)} -> ${t1.width.toFixed(0)})`);
    check(w1 < w0 - 60, `the canvas follows (${w0} -> ${w1} px)`);
  }
}

// ---- 5. The layout is remembered ------------------------------------------------------------

await settle(600);
const widthBefore = (await panelBox("tracks")).width;
check((await savedLayout())?.version === 1, "the layout is saved in localStorage");
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await settle(600);
{
  const t = await panelBox("tracks");
  const s = await panelBox("score");
  check(t.x + t.width <= s.x + 2 && Math.abs(t.width - widthBefore) <= 2, "after a reload the panel is where and as wide as it was");
}

// ---- 6. Reset the layout --------------------------------------------------------------------

await pickFromMenu('[data-move="bottom"]');
await pickFromMenu('[data-action="reset"]');
await settle(600);
{
  const t = await panelBox("tracks");
  check(Math.abs(t.width - 264) <= 3 && t.x < 5, `Reset layout brings the default back (${t.width.toFixed(0)} px wide)`);
  check((await page.locator("#message-text").textContent()).includes("default places"), "a message says the layout was reset");
  check((await savedLayout()) !== null, "the layout key is written again");
}

// ---- 9. Keys: F9 hides and shows, Esc leaves, Ctrl+F6 cycles --------------------------------

await page.locator("#score").focus();
await page.keyboard.press("F9");
await settle(200);
check(await focusedInPanel(), "F9 with the panel shown but not focused focuses it");
await page.keyboard.press("Escape");
check(await page.evaluate(() => document.activeElement?.id === "score"), "Esc in the panel returns to the score");
await page.keyboard.press("F9");
await settle(200);
await page.keyboard.press("F9");
await settle(300);
check((await page.locator('.tl-panel[data-panel="tracks"]').count()) === 0, "F9 with the panel focused hides it");
check(await page.evaluate(() => document.activeElement?.id === "score"), "the focus goes back to the score");
await page.keyboard.press("F9");
await settle(300);
check((await panelBox("tracks"))?.x < 5, "F9 shows it again where it was");
check(await focusedInPanel(), "and focuses it");
await page.keyboard.press("Control+F6");
check(await page.evaluate(() => document.activeElement?.id === "score"), "Ctrl+F6 goes on to the score");
await page.keyboard.press("Control+F6");
check(await focusedInPanel(), "Ctrl+F6 goes on to the panel");
await page.keyboard.press("Control+Shift+F6");
check(await page.evaluate(() => document.activeElement?.id === "score"), "Ctrl+Shift+F6 goes back");

// ---- 7. A pop-out window --------------------------------------------------------------------

{
  await page.locator("#score").focus();
  const popupPromise = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
  await pickFromMenu('[data-move="window"]');
  const popup = await popupPromise;
  check(popup !== null, "Separate window opens a window");
  if (popup) {
    await popup.waitForSelector(".track-list", { timeout: 10000 });
    check(true, "the track list is in the pop-out");
    check((await page.locator('.tl-panel[data-panel="tracks"]').count()) === 0, "and no longer in the main window");
    check(
      (await page.locator("#score").evaluate((c) => c.ownerDocument === document && c.closest(".tl-panel")?.dataset.panel === "score")) === true,
      "the score stays in the main window",
    );
    // Solid's events work in the other document.
    await popup.locator(".track").nth(1).click();
    await page.waitForFunction(() => window.taktloft.app.state.song.tracks.filter((t) => t.shown).length === 1, null, { timeout: 5000 });
    check(true, "a click in the pop-out reaches the app (the score shows one track)");
    await popup.locator(".track-list").evaluate((el) => el.focus());
    // Theme and size follow.
    const before = await popup.evaluate(() => document.documentElement.dataset.theme);
    await page.locator("#theme").click();
    await settle(200);
    const after = await popup.evaluate(() => document.documentElement.dataset.theme);
    const main = await page.evaluate(() => document.documentElement.dataset.theme);
    check(before !== after && after === main, `the pop-out follows the theme (${before} -> ${after})`);
    await page.locator("#theme").click();
    // The reload with the window open: the panel comes back floating.
    await settle(600);
    await page.reload();
    await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
    await settle(600);
    check(
      (await page.locator('.dv-floating-groups .tl-panel[data-panel="tracks"], .dv-resize-container .tl-panel[data-panel="tracks"]').count()) === 1,
      "after a reload with the window open, the panel comes back floating",
    );
    await page.evaluate(() => window.taktloft.dock.moveTo("tracks", "left"));
    await settle();
    // And closing a pop-out docks the panel back.
    const second = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
    await pickFromMenu('[data-move="window"]');
    const popup2 = await second;
    if (popup2) {
      await popup2.waitForSelector(".track-list");
      // The first F9 focuses the panel unless it has the focus already; the next one hides it.
      for (let k = 0; k < 3; k++) {
        if (popup2.isClosed() || (await page.evaluate(() => window.taktloft.dock.api.getPanel("tracks") === undefined))) break;
        await popup2.keyboard.press("F9").catch(() => undefined);
        await settle(300);
      }
      check(await page.evaluate(() => window.taktloft.dock.api.getPanel("tracks") === undefined), "F9 twice in the pop-out hides the panel");
      await page.keyboard.press("F9");
      await settle(500);
      check((await page.locator('.tl-panel[data-panel="tracks"]').count()) === 1, "F9 in the main window shows it again");
      const popup3 = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
      await pickFromMenu('[data-move="window"]');
      const p3 = await popup3;
      if (p3) {
        await p3.waitForSelector(".track-list");
        await p3.close();
        await settle(800);
        check((await page.locator('.tl-panel[data-panel="tracks"]').count()) === 1, "closing the window puts the panel back in the main window");
      } else {
        check(false, "the third window opened");
      }
    } else {
      check(false, "the second window opened");
    }
  }
}

await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
check(errors.length === 0, `no page errors${errors.length ? `: ${errors[0]}` : ""}`);
await browser.close();
console.log(failed === 0 ? "all checks passed" : `${failed} checks failed`);
process.exit(failed === 0 ? 0 : 1);
