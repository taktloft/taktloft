// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Moving panels with the mouse (#105) and resizing two splits at once (#98), in a real browser
// with real mouse drags: docking at each edge of the score, tabs, the split limits (two
// stacked at the sides, two side by side at the top and bottom, two by two in a window),
// dragging a tab out of the window, dropping into a window, the corner handles, and the saved
// layout. Needs `tools/devserver` with the demo song.
//
//   node scripts/docking.mjs [URL] [--shots DIR]
//
// With --shots, screenshots go to DIR/98/ and DIR/105/ (DIR: docs/design/issues).

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: shots ? 2 : 1 });
await context.addInitScript(() => {
  if (!sessionStorage.getItem("docking-test")) {
    localStorage.clear();
    sessionStorage.setItem("docking-test", "1");
  }
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
const settle = (ms = 400) => page.waitForTimeout(ms);
await settle(500);
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));

/** Since issue #99 no panel is docked at the left by default: the drum grid stands in. */
async function ensureLeft() {
  await page.evaluate(() => {
    window.taktloft.dock.show("drumgrid", false);
    window.taktloft.dock.moveTo("drumgrid", "left");
    // As wide as the old palette was.
    window.taktloft.dock.api.getPanel("drumgrid").group.api.setSize({ width: 220 });
  });
  await settle(400);
}

const TITLES = {
  settings: "Settings",
  inspector: "Edit",
  mixer: "Mixer",
  overview: "Track overview",
  drumgrid: "Drum grid",
  automation: "Automation",
};

/** Group facts from the dock: per group its panels, where it is and its box. */
const groups = () =>
  page.evaluate(() => {
    const api = window.taktloft.dock.api;
    return api.groups
      .filter((g) => g.api.isVisible || g.api.location.type !== "grid")
      .map((g) => {
        const r = g.element.getBoundingClientRect();
        return { id: g.id, type: g.api.location.type, panels: g.panels.map((p) => p.id), x: r.x, y: r.y, w: r.width, h: r.height };
      });
  });
const groupOf = async (id) => (await groups()).find((g) => g.panels.includes(id));
const placeOf = (id) => page.evaluate((id) => window.taktloft.dock.placeOf(id), id);
const areaCount = async (edge) => {
  const all = await groups();
  const ids = await page.evaluate(() => window.taktloft.dock.api.groups.map((g) => g.id));
  const places = await page.evaluate(
    (ids) => ids.map((id) => window.taktloft.dock.placeOf(window.taktloft.dock.api.getGroup(id).activePanel?.id ?? "")),
    ids,
  );
  return all.filter((g) => g.type === "grid" && places[ids.indexOf(g.id)] === edge).length;
};

/** A point in a group's content: fx, fy from 0 to 1 of its box below the tab strip. */
async function pointIn(id, fx, fy) {
  return page.evaluate(
    ({ id, fx, fy }) => {
      const group = window.taktloft.dock.api.getPanel(id).group;
      const content = group.element.querySelector(".dv-content-container") ?? group.element;
      const r = content.getBoundingClientRect();
      return { x: r.x + r.width * fx, y: r.y + r.height * fy };
    },
    { id, fx, fy },
  );
}
const tabBox = (id) => page.locator(`.dv-tab:has-text("${TITLES[id]}")`).first().boundingBox();

/** Drags a panel's tab to a point. `during` runs while the mouse is held over the target. */
async function dragTab(id, to, during) {
  const tab = await tabBox(id);
  await page.mouse.move(tab.x + tab.width / 2, tab.y + tab.height / 2);
  await page.mouse.down();
  await page.mouse.move(tab.x + tab.width / 2 + 15, tab.y + 25, { steps: 4 });
  await page.mouse.move(to.x, to.y, { steps: 14 });
  await page.waitForTimeout(150);
  // Once more: the first moves of a drag only start it.
  await page.mouse.move(to.x + 1, to.y, { steps: 2 });
  await page.mouse.move(to.x, to.y, { steps: 2 });
  await page.waitForTimeout(150);
  const result = during ? await during() : undefined;
  await page.mouse.up();
  await settle();
  return result;
}
/** Whether a drop overlay is shown (and how big). */
const overlay = () =>
  page.evaluate(() => {
    const el = [...document.querySelectorAll(".dv-drop-target-selection, .dv-drop-target-anchor")].find((e) => {
      const r = e.getBoundingClientRect();
      return r.width > 0 && r.height > 0 && getComputedStyle(e).display !== "none" && getComputedStyle(e).visibility !== "hidden";
    });
    return el ? el.getBoundingClientRect().toJSON() : null;
  });
async function shot(name, clip, on = page) {
  if (!shots) return;
  await on.screenshot({ path: `${shots}/${name}.png`, ...(clip ? { clip } : {}) });
}

// ---- #98: corner handles --------------------------------------------------------------------


{
  const corners = await page.locator(".tl-corner").all();
  check(corners.length >= 1, `the default layout has corner handles where splitters meet (${corners.length})`);
  check((await page.locator(".tl-corner").first().evaluate((e) => getComputedStyle(e).cursor)) === "move", "a corner handle shows the four-way cursor");
  // The corner at the Edit panel's right edge (it is on the left) and the mixer's top edge (the
  // default layout, #350).
  const edit = await groupOf("inspector");
  const mixer = await groupOf("mixer");
  let corner = null;
  for (const c of corners) {
    const b = await c.boundingBox();
    const cx = b.x + b.width / 2;
    const cy = b.y + b.height / 2;
    if (Math.abs(cx - (edit.x + edit.w)) < 8 && Math.abs(cy - mixer.y) < 8) corner = { x: cx, y: cy, b };
  }
  check(corner !== null, "there is a handle where the Edit panel's splitter meets the mixer's");
  if (corner) {
    await page.mouse.move(corner.x, corner.y);
    await settle(500);
    await shot("98/corner-handle", { x: corner.x - 160, y: corner.y - 110, width: 320, height: 220 });
    await page.mouse.down();
    await page.mouse.move(corner.x + 20, corner.y - 20, { steps: 4 });
    await page.mouse.move(corner.x + 50, corner.y - 40, { steps: 6 });
    await shot("98/corner-drag", { x: corner.x - 110, y: corner.y - 150, width: 320, height: 220 });
    check((await page.evaluate(() => getComputedStyle(document.body).cursor)) === "move", "the cursor stays the four-way one while dragging");
    await page.mouse.up();
    await settle();
    const edit2 = await groupOf("inspector");
    const mixer2 = await groupOf("mixer");
    check(Math.abs(edit2.w - edit.w - 50) <= 4, `the corner drag widens the Edit panel by 50 px (${edit.w.toFixed(0)} -> ${edit2.w.toFixed(0)})`);
    check(Math.abs(mixer2.h - mixer.h - 40) <= 4, `and makes the mixer 40 px taller (${mixer.h.toFixed(0)} -> ${mixer2.h.toFixed(0)}) in one drag`);
    const moved = (await page.locator(".tl-corner").all()).length;
    check(moved === corners.length, "the handles are rebuilt after the drag");
    let follows = false;
    for (const c of await page.locator(".tl-corner").all()) {
      const b = await c.boundingBox();
      if (Math.abs(b.x + b.width / 2 - (edit2.x + edit2.w)) < 8 && Math.abs(b.y + b.height / 2 - mixer2.y) < 8) follows = true;
    }
    check(follows, "and the handle sits on the junction's new place");
  }
}

// The sizes of a corner drag stay when the dock is laid out while the button is held (a
// re-layout used to bring back the inner split's old proportions on release, #98), with the
// bottom area inside the middle column (default) and across the whole width.
for (const across of [false, true]) {
  await page.evaluate(() => window.taktloft.dock.reset());
  await settle(500);
  if (across) {
    await page.evaluate(() => window.taktloft.dock.api.getPanel("mixer").group.api.moveTo({ position: "bottom" }));
    await settle(500);
  }
  const where = across ? "with the bottom across the whole width" : "in the default layout";
  const edit = await groupOf("inspector");
  const mixer = await groupOf("mixer");
  let corner = null;
  for (const c of await page.locator(".tl-corner").all()) {
    const b = await c.boundingBox();
    const cx = b.x + b.width / 2;
    const cy = b.y + b.height / 2;
    if (Math.abs(cx - (edit.x + edit.w)) < 8 && Math.abs(cy - mixer.y) < 8) corner = { x: cx, y: cy };
  }
  check(corner !== null, `there is a handle where the Edit panel meets the mixer ${where}`);
  if (!corner) continue;
  await page.mouse.move(corner.x, corner.y);
  await page.mouse.down();
  await page.mouse.move(corner.x + 20, corner.y - 20, { steps: 4 });
  await page.mouse.move(corner.x + 40, corner.y - 40, { steps: 6 });
  await page.evaluate(() => {
    const api = window.taktloft.dock.api;
    api.layout(api.width, api.height, true);
  });
  await page.mouse.up();
  await settle();
  const edit2 = await groupOf("inspector");
  const mixer2 = await groupOf("mixer");
  check(
    Math.abs(edit2.w - edit.w - 40) <= 4 && Math.abs(mixer2.h - mixer.h - 40) <= 4,
    `a corner drag keeps both sizes after release ${where} (Edit panel ${edit.w.toFixed(0)} -> ${edit2.w.toFixed(0)}, mixer ${mixer.h.toFixed(0)} -> ${mixer2.h.toFixed(0)})`,
  );
}

// ---- #105: dock at each edge of the score -------------------------------------------------------

await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);
await ensureLeft();
{
  const leftWidth = (await groupOf("drumgrid")).w;
  // The inspector to the score's top edge: no area there yet, so a new one.
  const s = await pointIn("score", 0.5, 0.04);
  const shown = await dragTab("inspector", s, async () => {
    const box = await overlay();
    await shot("105/drop-score-top");
    return box;
  });
  check(shown !== null, "dragging onto the score's top edge shows a drop overlay");
  check((await placeOf("inspector")) === "top", "and docks the panel at the top");
  // To the bottom: the area with the mixer is there, so a tab of it.
  await dragTab("inspector", await pointIn("score", 0.5, 0.96));
  let g = await groupOf("inspector");
  check((await placeOf("inspector")) === "bottom" && g.panels.includes("mixer"), "dropped on the score's bottom edge it joins the bottom area as a tab");
  await dragTab("inspector", await pointIn("score", 0.04, 0.5));
  g = await groupOf("inspector");
  check((await placeOf("inspector")) === "left" && g.panels.includes("drumgrid"), "on the left edge it joins the left panel as a tab");
  check(Math.abs(g.w - leftWidth) <= 2, `and the left area keeps its width (${leftWidth.toFixed(0)} -> ${g.w.toFixed(0)}): the score takes the room`);
  await dragTab("inspector", await pointIn("score", 0.96, 0.5));
  check((await placeOf("inspector")) === "right", "on the right edge it docks at the right");
  // The centre of the score: nothing.
  const none = await dragTab("drumgrid", await pointIn("score", 0.5, 0.5), overlay);
  check(none === null && (await placeOf("drumgrid")) === "left", "the score's centre shows no overlay and takes nothing");
}

// ---- Tabs: on another panel's tab strip or centre ----------------------------------------------

{
  const strip = await page.evaluate(() => {
    const g = window.taktloft.dock.api.getPanel("mixer").group.element.querySelector(".dv-void-container, .dv-tabs-and-actions-container");
    const r = g.getBoundingClientRect();
    return { x: r.x + r.width - 30, y: r.y + r.height / 2 };
  });
  await dragTab("inspector", strip, () => shot("105/drop-as-tab", { x: 500, y: 380, width: 780, height: 420 }));
  const g = await groupOf("inspector");
  check(g.panels.includes("mixer") && g.panels.length >= 3, "dropped next to the mixer's tabs it opens as a tab there");
  check((await page.evaluate(() => window.taktloft.dock.api.getPanel("inspector").group.activePanel.id)) === "inspector", "the dropped panel is the tab in front");
  await page.evaluate(() => window.taktloft.dock.moveTo("inspector", "right"));
  await settle();
}

// ---- Splits at the side: two stacked at most ---------------------------------------------------

{
  // The inspector below the left panel. (Not at the very bottom: the left panel ends above the
  // bottom area now, and there the drum grid's lanes reach it.)
  const target = await pointIn("drumgrid", 0.5, 0.9);
  const shown = await dragTab("inspector", target, async () => {
    const box = await overlay();
    await shot("105/drop-split-below", { x: 0, y: 60, width: 700, height: 740 });
    return box;
  });
  check(shown !== null, "the bottom edge of the left panel shows an overlay");

  const p = await groupOf("drumgrid");
  const i = await groupOf("inspector");
  check(p.id !== i.id && Math.abs(p.x - i.x) < 3 && i.y >= p.y + p.h - 3, "dropped there, the inspector sits below the left panel (a split at the left)");
  check((await areaCount("left")) === 2, "the left area has two panels");
  await shot("105/side-split", { x: 0, y: 0, width: 640, height: 800 });
  // The left panel's left or right edge: no columns at the side.
  for (const [fx, fy, what] of [[0.04, 0.5, "left"], [0.96, 0.5, "right"]]) {
    const before = (await groups()).length;
    const shownSide = await dragTab("overview", await pointIn("drumgrid", fx, fy), overlay);
    check(shownSide === null, `the left panel's ${what} edge shows no overlay (a side area only stacks)`);
    check((await groups()).length === before && (await placeOf("overview")) === "bottom", `and dropping there changes nothing`);
  }
  // A third panel below: refused.
  const before = (await groups()).length;
  const third = await dragTab("overview", await pointIn("inspector", 0.5, 0.95), overlay);
  check(third === null && (await groups()).length === before, "a third panel can't be stacked in the side area");
  // But a tab in it is fine.
  await dragTab("overview", await pointIn("inspector", 0.5, 0.5));
  check((await groupOf("overview")).panels.includes("inspector"), "a tab in a full side area is fine");
  await page.evaluate(() => window.taktloft.dock.moveTo("overview", "bottom"));
  await settle();
}

// ---- The layout is remembered, with the split -------------------------------------------------

await settle(600);
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await settle(800);
{
  const p = await groupOf("drumgrid");
  const i = await groupOf("inspector");
  check(p.id !== i.id && Math.abs(p.x - i.x) < 3 && i.y > p.y, "after a reload the two panels are still stacked at the left");
}

// ---- Splits at the bottom: two side by side at most --------------------------------------------

await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);
await ensureLeft();
{
  await dragTab("overview", await pointIn("mixer", 0.97, 0.5));
  const m = await groupOf("mixer");
  const o = await groupOf("overview");
  check(m.id !== o.id && Math.abs(m.y - o.y) < 3 && o.x >= m.x + m.w - 3, "the overview dropped on the mixer's right edge sits beside it");
  for (const [fx, fy, what] of [[0.5, 0.05, "top"], [0.5, 0.95, "bottom"]]) {
    const shown = await dragTab("drumgrid", await pointIn("mixer", fx, fy), overlay);
    check(shown === null && (await placeOf("drumgrid")) === "left", `the mixer's ${what} edge takes nothing (the bottom area only sits side by side)`);
  }
  const third = await dragTab("drumgrid", await pointIn("overview", 0.97, 0.5), overlay);
  check(third === null && (await placeOf("drumgrid")) === "left", "a third panel can't go beside them");
  // The top area works the same way.
  await page.evaluate(() => window.taktloft.dock.moveTo("inspector", "top"));
  await settle();
  await dragTab("drumgrid", await pointIn("inspector", 0.97, 0.5));
  const t1 = await groupOf("inspector");
  const t2 = await groupOf("drumgrid");
  check(t1.id !== t2.id && Math.abs(t1.y - t2.y) < 3 && (await placeOf("drumgrid")) === "top", "two panels side by side at the top");
}

// ---- An old saved layout with columns at the side is mended -------------------------------------

await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);
await ensureLeft();
{
  // Built with dockview directly, past the rules: the inspector right of the left panel.
  await page.evaluate(() => {
    const api = window.taktloft.dock.api;
    api.getPanel("inspector").api.moveTo({ group: api.getPanel("drumgrid").group, position: "right" });
  });
  await settle(800);
  await page.reload();
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await settle(800);
  const p = await groupOf("drumgrid");
  check(p.panels.includes("inspector"), "a saved layout with two columns at the left comes back as tabs in one");
}

// ---- Out of the window: a window of its own -----------------------------------------------------

await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);
await ensureLeft();
let popup = null;
{
  const wait = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
  await dragTab("overview", { x: 640, y: 795 }, async () => {
    await page.mouse.move(640, 900, { steps: 6 });
  });
  popup = await wait;
  check(popup !== null, "a tab dragged out of the window opens a window");
  await settle(500);
  check((await placeOf("overview")) === "window", "with the panel in it");
  check((await groupOf("mixer")).type === "grid", "only that panel: the mixer it was tabbed with stays");
}

// ---- Into a window: tabs and splits up to two by two -------------------------------------------

/** Starts a real drag of a tab in the main window and drops it in the pop-out (the drop half
 *  is dispatched in the pop-out: a test browser can't move the mouse between windows). */
async function dropInPopup(id, target, fx, fy) {
  const tab = await tabBox(id);
  await page.mouse.move(tab.x + tab.width / 2, tab.y + tab.height / 2);
  await page.mouse.down();
  await page.mouse.move(tab.x + tab.width / 2 + 15, tab.y + 25, { steps: 4 });
  await page.mouse.move(640, 300, { steps: 6 });
  const shown = await popup.evaluate(
    ({ target, fx, fy }) => {
      const panel = document.querySelector(`.tl-panel[data-panel="${target}"]`);
      const content = panel.closest(".dv-content-container");
      const r = content.getBoundingClientRect();
      const x = r.left + r.width * fx;
      const y = r.top + r.height * fy;
      const dt = new DataTransfer();
      const fire = (type) => {
        const el = document.elementFromPoint(x, y);
        el.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, dataTransfer: dt }));
      };
      fire("dragenter");
      fire("dragover");
      fire("dragover");
      const visible = [...document.querySelectorAll(".dv-drop-target-selection, .dv-drop-target-anchor")].some((e) => e.getBoundingClientRect().width > 0 && getComputedStyle(e).visibility !== "hidden");
      fire("drop");
      return visible;
    },
    { target, fx, fy },
  );
  // Let go in the main window over the score's centre, which takes nothing.
  const s = await pointIn("score", 0.5, 0.5);
  await page.mouse.move(s.x, s.y, { steps: 4 });
  await page.mouse.up();
  await settle(500);
  return shown;
}
const windowGroups = async () => (await groups()).filter((g) => g.type === "popout");

if (popup) {
  await dropInPopup("mixer", "overview", 0.5, 0.5);
  check((await groupOf("mixer")).panels.includes("overview") && (await placeOf("mixer")) === "window", "a panel dropped on a window's panel joins it as a tab");
  await dropInPopup("inspector", "mixer", 0.97, 0.5);
  check((await windowGroups()).length === 2 && (await placeOf("inspector")) === "window", "dropped on a right edge in the window, it splits the window");
  await dropInPopup("drumgrid", "inspector", 0.5, 0.95);
  await page.evaluate(() => window.taktloft.dock.show("automation"));
  await settle();
  await dropInPopup("automation", "mixer", 0.5, 0.95);
  const four = await windowGroups();
  await settle(300);
  await shot("105/window-two-by-two", null, popup);
  check(four.length === 4, `the window splits up to two by two (${four.length} panels)`);
  const fifth = await page.evaluate(() => window.taktloft.dock.show("settings"));
  await settle();
  const refused = await dropInPopup("settings", "inspector", 0.97, 0.5);
  check(!refused && (await windowGroups()).length === 4 && (await placeOf("settings")) !== "window", "a fifth split in the window is refused (no overlay)");
  const refusedRow = await dropInPopup("settings", "drumgrid", 0.5, 0.95);
  check(!refusedRow && (await windowGroups()).length === 4, "and so is a third row");
  void fifth;
  // The View menu moves the panel used last into the window too.
  await page.evaluate(() => window.taktloft.dock.focusPanel("settings"));
  await page.locator("#view-menu-button").click();
  const item = page.locator("[data-move-window]").first();
  check((await item.count()) === 1, "the View menu offers the window as a place");
  await item.click();
  await settle();
  check((await placeOf("settings")) === "window", "choosing it moves the panel into the window");
  // A reload: every panel comes back into the main window.
  await settle(600);
  await page.reload();
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await settle(800);
  const all = (await groups()).flatMap((g) => g.panels);
  check(
    ["drumgrid", "inspector", "mixer", "overview", "automation", "settings"].every((id) => all.includes(id)) &&
      (await windowGroups()).length === 0,
    "after a reload the window's four panels are back in the main window",
  );
}

// ---- Closing a panel with its X: only the score's size changes (#784) ----------------------

for (const [closed, stays] of [["left", "right"], ["right", "left"], ["top", "bottom"], ["bottom", "top"]]) {
  await page.evaluate(() => window.taktloft.dock.reset());
  await settle();
  await page.evaluate(
    ([a, b]) => {
      const { dock } = window.taktloft;
      for (const id of ["inspector", "mixer", "overview", "drumgrid"]) dock.hide(id);
      dock.show("mixer");
      dock.moveTo("mixer", a);
      dock.show("inspector");
      dock.moveTo("inspector", b);
    },
    [closed, stays],
  );
  await settle();
  const size = () =>
    page.evaluate(() => {
      const { width, height } = window.taktloft.dock.api.getPanel("inspector").group.element.getBoundingClientRect();
      return { width, height };
    });
  const was = await size();
  const tab = page.locator(".dv-tab", { hasText: TITLES.mixer });
  await tab.hover();
  await tab.locator(".dv-default-tab-action").click();
  await settle();
  const now = await size();
  const across = closed === "left" || closed === "right" ? "width" : "height";
  check((await page.locator(".dv-tab", { hasText: TITLES.mixer }).count()) === 0, `the X closes the panel at the ${closed}`);
  check(Math.abs(was[across] - now[across]) <= 1, `and the one at the ${stays} keeps its ${across} (${was[across]} → ${now[across]})`);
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
