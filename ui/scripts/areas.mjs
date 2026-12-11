// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// How the areas around the score nest (#522), in a real browser: the default (bottom across
// the whole width, left and right beside it, top above the score), the same picture whichever
// way areas are opened and closed, "Use whole width / height" in a panel's right-click menu,
// stacked panels staying stacked, and the choice surviving a reload. Needs `tools/devserver`
// with the demo song.
//
//   node scripts/areas.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
await context.addInitScript(() => {
  if (!sessionStorage.getItem("areas-test")) {
    localStorage.clear();
    sessionStorage.setItem("areas-test", "1");
  }
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
const settle = (ms = 300) => page.waitForTimeout(ms);
await settle(500);
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));

/** A panel for each edge, to open and close areas with. */
const PANEL = { left: "inspector", right: "settings", top: "drumgrid", bottom: "overview" };
const TITLES = { inspector: "Edit", settings: "Settings", drumgrid: "Drum grid", overview: "Track overview" };

/** Every open area as a box (the groups of a stacked area together), and the dock's box. */
const areas = () =>
  page.evaluate(() => {
    const dock = window.taktloft.dock;
    const boxes = {};
    for (const group of dock.api.groups) {
      if (group.api.location.type !== "grid" || !group.api.isVisible) continue;
      const id = group.activePanel?.id;
      const edge = id && id !== "score" ? dock.placeOf(id) : null;
      if (!edge) continue;
      const r = group.element.getBoundingClientRect();
      const box = boxes[edge] ?? { l: r.left, t: r.top, r: r.right, b: r.bottom, groups: 0 };
      boxes[edge] = {
        l: Math.min(box.l, r.left),
        t: Math.min(box.t, r.top),
        r: Math.max(box.r, r.right),
        b: Math.max(box.b, r.bottom),
        groups: box.groups + 1,
      };
    }
    const host = document.getElementById("dock").getBoundingClientRect();
    return { host: { l: host.left, t: host.top, r: host.right, b: host.bottom }, ...boxes };
  });

const near = (a, b, tolerance = 3) => Math.abs(a - b) <= tolerance;

/** Whether the open areas nest as `order` says: the first of two crossing areas runs past the
 *  other, to the edge of the dock or as far as the areas outside it. */
function nests(a, order) {
  const wrong = [];
  for (const flat of ["top", "bottom"]) {
    for (const side of ["left", "right"]) {
      if (!a[flat] || !a[side]) continue;
      const flatFirst = order.indexOf(flat) < order.indexOf(side);
      const f = a[flat];
      const s = a[side];
      const covers = flatFirst ? f.l <= s.l + 3 && f.r >= s.r - 3 : s.t <= f.t + 3 && s.b >= f.b - 3;
      if (!covers) wrong.push(`${flat}/${side}`);
    }
  }
  return wrong;
}

async function closeAll() {
  await page.evaluate(() => {
    const dock = window.taktloft.dock;
    for (const id of ["inspector", "settings", "drumgrid", "overview", "mixer", "automation"]) dock.hide(id);
  });
  await settle();
}
async function open(edge) {
  await page.evaluate(
    ({ id, edge }) => {
      const dock = window.taktloft.dock;
      dock.show(id, false);
      if (dock.placeOf(id) !== edge) dock.moveTo(id, edge);
    },
    { id: PANEL[edge], edge },
  );
  await settle(150);
}
const order = () => page.evaluate(() => window.taktloft.dock.layout().areas);
const whole = (edge) => page.evaluate((edge) => window.taktloft.dock.areaWhole(edge), edge);

// ---- The default ----------------------------------------------------------------------------

await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);
{
  const a = await areas();
  const w = a.host.r - a.host.l;
  check(JSON.stringify(await order()) === JSON.stringify(["bottom", "left", "right", "top"]), "the default order is bottom, left, right, top");
  check(a.bottom && near(a.bottom.r - a.bottom.l, w), "the default layout: the bottom area spans the whole width");
  check(!a.left || near(a.left.b, a.bottom.t), "the left area ends where the bottom area starts (it takes the rest of the height)");
}

// Every area open: the picture of the sketch.
await closeAll();
for (const edge of ["left", "right", "top", "bottom"]) await open(edge);
{
  const a = await areas();
  const w = a.host.r - a.host.l;
  check(near(a.bottom.r - a.bottom.l, w), "all four open: the bottom area spans the whole width");
  check(near(a.left.t, a.host.t) && near(a.left.b, a.bottom.t), "all four open: the left area takes the rest of the height");
  check(near(a.right.t, a.host.t) && near(a.right.b, a.bottom.t), "all four open: the right area takes the rest of the height");
  check(near(a.top.l, a.left.r) && near(a.top.r, a.right.l) && near(a.top.t, a.host.t), "all four open: the top area sits above the score, between left and right");
  check(!(await whole("left")) && !(await whole("top")) && (await whole("bottom")), "only the bottom area uses the whole width");
}

// ---- The same picture whichever way areas are opened ------------------------------------------

const EDGES = ["left", "right", "top", "bottom"];
const perms = (list) => (list.length <= 1 ? [list] : list.flatMap((x, i) => perms([...list.slice(0, i), ...list.slice(i + 1)]).map((p) => [x, ...p])));
let badOpen = [];
for (const sequence of perms(EDGES)) {
  await closeAll();
  for (const edge of sequence) await open(edge);
  const wrong = nests(await areas(), ["bottom", "left", "right", "top"]);
  if (wrong.length) badOpen.push(`${sequence.join(">")}: ${wrong.join(",")}`);
}
check(badOpen.length === 0, `opened in any of the 24 orders, the areas nest the same${badOpen.length ? ` (${badOpen.slice(0, 3).join("; ")})` : ""}`);

// Closing the first and reopening it gives the same picture again.
let badClose = [];
for (const first of EDGES) {
  await closeAll();
  for (const edge of EDGES) await open(edge);
  await page.evaluate((id) => window.taktloft.dock.hide(id), PANEL[first]);
  await settle(150);
  await open(first);
  const wrong = nests(await areas(), ["bottom", "left", "right", "top"]);
  if (wrong.length) badClose.push(`${first}: ${wrong.join(",")}`);
}
check(badClose.length === 0, `closing an area and opening it again leaves the nesting alone${badClose.length ? ` (${badClose.join("; ")})` : ""}`);

// Two areas only: a side area with the bottom one, then the other way round.
await closeAll();
await open("left");
await open("bottom");
{
  const a = await areas();
  check(near(a.bottom.r - a.bottom.l, a.host.r - a.host.l), "left opened first, then bottom: bottom still spans the whole width");
}
await closeAll();
await open("bottom");
await open("left");
await page.evaluate((id) => window.taktloft.dock.hide(id), PANEL.bottom);
await settle();
{
  const a = await areas();
  check(near(a.left.t, a.host.t) && near(a.left.b, a.host.b), "left alone (bottom closed) spans the whole height");
}

// ---- The right-click menu ---------------------------------------------------------------------

async function menuItems(id) {
  await page.locator(`.dv-tab:has-text("${TITLES[id]}")`).first().click({ button: "right" });
  await settle(150);
  return page.evaluate(() => [...document.querySelectorAll(".dv-context-menu-item, .dv-context-menu [role=menuitem]")].map((e) => e.textContent.trim()));
}
async function choose(label) {
  await page.locator(".dv-context-menu-item, .dv-context-menu [role=menuitem]").filter({ hasText: label }).first().click();
  await settle(400);
}

await closeAll();
for (const edge of EDGES) await open(edge);
{
  const left = await menuItems("inspector");
  check(left.some((t) => t === "Use whole height"), `a left panel's menu offers "Use whole height" (${left.join(" | ")})`);
  await choose("Use whole height");
  const a = await areas();
  check(near(a.left.t, a.host.t) && near(a.left.b, a.host.b), "Use whole height: the left area spans the whole height");
  check(near(a.bottom.l, a.left.r), "Use whole height: the bottom area starts where the left area ends");
  check((await whole("left")) && !(await whole("bottom")), "the left area counts as whole, the bottom one no longer");
  check(near(a.right.b, a.bottom.t), "the right area still ends above the bottom one");
  const again = await menuItems("inspector");
  check(again.some((t) => t === "✓ Use whole height"), "the entry is checked now");
  await choose("Use whole height");
  const back = await areas();
  check(near(back.bottom.r - back.bottom.l, back.host.r - back.host.l) && near(back.left.b, back.bottom.t), "choosing it again brings the default back");
  check(JSON.stringify(await order()) === JSON.stringify(["bottom", "left", "right", "top"]), "the order is the default again");
}
{
  const top = await menuItems("drumgrid");
  check(top.some((t) => t === "Use whole width"), "a top panel's menu offers \"Use whole width\"");
  await choose("Use whole width");
  const a = await areas();
  check(near(a.top.l, a.host.l) && near(a.top.r, a.host.r) && near(a.top.t, a.host.t), "Use whole width: the top area spans the whole width");
  check(near(a.left.t, a.top.b) && near(a.right.t, a.top.b), "Use whole width: left and right start below the top area");
  check(near(a.bottom.r - a.bottom.l, a.host.r - a.host.l), "the bottom area spans the whole width still");
  await menuItems("drumgrid");
  await choose("Use whole width");
  check((await whole("bottom")) && !(await whole("top")), "back at the default after choosing it again");
}
{
  // Not whole any more: the bottom area, with the sides running past it.
  const bottom = await menuItems("overview");
  check(bottom.some((t) => t === "✓ Use whole width"), "the bottom panel's entry is checked at the default");
  await choose("Use whole width");
  const a = await areas();
  check(near(a.left.t, a.host.t) && near(a.left.b, a.host.b) && near(a.right.b, a.host.b), "bottom not whole: left and right span the whole height");
  check(near(a.bottom.l, a.left.r) && near(a.bottom.r, a.right.l), "bottom not whole: the bottom area sits between them");
  await menuItems("overview");
  await choose("Use whole width");
  check(await whole("bottom"), "and back");
}

// The empty part of a tab strip has the menu too.
{
  await page.evaluate(() => window.taktloft.dock.reset());
  await settle(400);
  await closeAll();
  for (const edge of EDGES) await open(edge);
  const void_ = await page.evaluate(() => {
    const g = window.taktloft.dock.api.getPanel("inspector").group.element.querySelector(".dv-void-container");
    const r = g.getBoundingClientRect();
    return { x: r.x + r.width - 8, y: r.y + r.height / 2 };
  });
  await page.mouse.click(void_.x, void_.y, { button: "right" });
  await settle(200);
  const items = await page.evaluate(() => [...document.querySelectorAll(".dv-context-menu-item, .dv-context-menu [role=menuitem]")].map((e) => e.textContent.trim()));
  check(items.includes("Use whole height"), `right-click on the empty tab strip opens the menu (${items.join(" | ")})`);
  await choose("Use whole height");
  const a = await areas();
  check(near(a.left.t, a.host.t) && near(a.left.b, a.host.b), "and its entry works");
  await page.evaluate(() => window.taktloft.dock.setAreaWhole("left", false));
  await settle(300);
}

// ---- The View menu ----------------------------------------------------------------------------

await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);
await closeAll();
for (const edge of EDGES) await open(edge);
await page.evaluate(() => window.taktloft.dock.show("settings", true));
await settle(200);
{
  await page.locator("#view-menu-button").click();
  await settle(200);
  const entry = page.locator('#view-menu [data-action="area-whole"]');
  check((await entry.count()) === 1 && (await entry.innerText()).includes("Use whole height"), "the View menu offers Use whole height for the panel used last (a right panel)");
  await entry.click();
  await settle(400);
  const a = await areas();
  check(near(a.right.t, a.host.t) && near(a.right.b, a.host.b) && near(a.bottom.r, a.right.l), "choosing it: the right area spans the whole height, the bottom one ends beside it");
  await page.evaluate(() => window.taktloft.dock.setAreaWhole("right", false));
  await settle(300);
}

// ---- A drop creates an area in the right place --------------------------------------------------

await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);
await closeAll();
await open("left");
await page.evaluate(() => {
  // The track overview as a floating panel, to be dragged to the bottom edge of the score.
  const dock = window.taktloft.dock;
  dock.show("overview", false);
  dock.moveTo("overview", "float");
});
await settle(400);
{
  const tab = await page.locator('.dv-tab:has-text("Track overview")').first().boundingBox();
  const to = await page.evaluate(() => {
    const r = window.taktloft.dock.api.getPanel("score").group.element.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height - 8 };
  });
  await page.mouse.move(tab.x + tab.width / 2, tab.y + tab.height / 2);
  await page.mouse.down();
  await page.mouse.move(tab.x + tab.width / 2 + 15, tab.y + 25, { steps: 4 });
  await page.mouse.move(to.x, to.y, { steps: 14 });
  await page.waitForTimeout(150);
  await page.mouse.move(to.x + 1, to.y, { steps: 2 });
  await page.mouse.move(to.x, to.y, { steps: 2 });
  await page.waitForTimeout(150);
  await page.mouse.up();
  await settle(500);
  const a = await areas();
  check(a.bottom && a.left, "the dropped panel is docked at the bottom, the left one is still there");
  check(a.bottom && near(a.bottom.r - a.bottom.l, a.host.r - a.host.l), "dropped at the score's bottom edge, the bottom area spans the whole width (not only beside the left area)");
}

// ---- The choice is remembered -----------------------------------------------------------------

await page.evaluate(() => window.taktloft.dock.setAreaWhole("left", true));
await settle(700);
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await settle(900);
{
  const a = await areas();
  check((await order())[0] === "left", `after a reload the left area is still first (${JSON.stringify(await order())})`);
  check(a.left && near(a.left.t, a.host.t) && near(a.left.b, a.host.b), "after a reload the left area still spans the whole height");
  // A layout without the order (written before this) gets the default nesting.
  await page.evaluate(() => {
    const saved = JSON.parse(localStorage.getItem("layout"));
    delete saved.dock.areas;
    localStorage.setItem("layout", JSON.stringify(saved));
  });
  await page.reload();
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await settle(900);
  const b = await areas();
  check(JSON.stringify(await order()) === JSON.stringify(["bottom", "left", "right", "top"]), "a layout saved without the order gets the default one");
  check(b.bottom && near(b.bottom.r - b.bottom.l, b.host.r - b.host.l), "and its bottom area spans the whole width");
}

// ---- Stacked panels stay stacked ----------------------------------------------------------------

await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);
await closeAll();
for (const edge of EDGES) await open(edge);
await page.evaluate(() => {
  // The mixer under the Edit panel: two panels stacked in the left area.
  const dock = window.taktloft.dock;
  dock.show("mixer", false);
  dock.api.getPanel("mixer").api.moveTo({ group: dock.api.getPanel("inspector").group, position: "bottom" });
});
await settle(400);
{
  const before = await areas();
  check(before.left.groups === 2, "two panels stacked in the left area");
  await page.evaluate(() => window.taktloft.dock.setAreaWhole("bottom", false));
  await settle(500);
  const after = await areas();
  check(after.left.groups === 2, "stacked panels stay stacked when the nesting changes");
  check(near(after.left.t, after.host.t) && near(after.left.b, after.host.b), "and the stacked area now spans the whole height");
  check(near(after.left.r - after.left.l, before.left.r - before.left.l, 4), "with the width it had");
  await page.evaluate(() => window.taktloft.dock.setAreaWhole("bottom", true));
  await settle(500);
  const last = await areas();
  check(last.left.groups === 2 && near(last.bottom.r - last.bottom.l, last.host.r - last.host.l), "back at the default: still stacked, the bottom area spans the whole width");
}

await page.evaluate(() => window.taktloft.dock.reset());
check(errors.length === 0, `no page errors${errors.length ? `: ${errors[0]}` : ""}`);
await browser.close();
console.log(failed === 0 ? "all checks passed" : `${failed} checks failed`);
process.exit(failed === 0 ? 0 : 1);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
