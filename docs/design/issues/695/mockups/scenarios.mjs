// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The owner's questions of 2026-12-28 on #695, as screenshots in the real app (devserver with
// the demo song on port 8317, built from #680's branch):
//   auto-compact     a panel too small for the full strips shows the compact ones by itself;
//   column-closed    the compact view with its channel column closed;
//   column-sheet     a narrow panel: the column opens over the strips;
//   crowded-header   more tabs than room: the buttons drop their words, dockview's menu lists
//                    the tabs that don't fit.
//
//   node scenarios.mjs OUTPUT_DIRECTORY

import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { full, compact, drawFlow, headerActions } from "./variants.mjs";
import { channels } from "./data.mjs";

const { chromium } = createRequire(import.meta.url)("playwright");
const out = process.argv[2];
const css = readFileSync(new URL("./mixer.css", import.meta.url), "utf8");
const sel = channels.find((c) => c.selected).name;

// [name, width, height, interface size, maximise, user's choice, column, Edit panel in the
//  bottom group, show the button's tooltip, open dockview's tab menu]
const only = process.argv.slice(3);
const scenarios = [
  ["auto-compact", 1280, 800, 100, false, "full", "open", false, true, false],
  ["auto-compact-maximised", 1280, 800, 100, true, "full", "open", false, false, false],
  ["column-closed", 1280, 800, 100, false, "compact", "closed", false, false, false],
  ["column-sheet", 560, 420, 80, true, "compact", "sheet", false, false, false],
  ["crowded-header", 340, 640, 100, true, "compact", "closed", true, false, false],
  ["crowded-header-menu", 340, 640, 100, true, "compact", "closed", true, false, true],
];

const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
for (const [name, width, height, size, maximise, choice, column, crowd, tip, menu] of scenarios.filter((s) => !only.length || only.includes(s[0]))) {
  const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2 });
  await context.addInitScript((size) => {
    localStorage.setItem("uiSize", String(size));
    localStorage.setItem("theme", "dark");
  }, size);
  const page = await context.newPage();
  // A window this narrow has no room for #680's toolbar (#647's compact layout is on main).
  if (width < 500) await context.addInitScript(() => addEventListener("DOMContentLoaded", () => {
    const s = document.createElement("style");
    s.textContent = "#toolbar { display: none !important; }";
    document.head.append(s);
  }));
  await page.goto("http://127.0.0.1:8317/?demo");
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  if ((await page.evaluate(() => window.taktloft.view.system.title)) !== "Demo") throw new Error("demo song only");
  await page.evaluate(
    ([maximise, crowd]) => {
      const api = window.taktloft.dock.api;
      const mixer = api.getPanel("mixer");
      // The Edit panel joins the bottom group, so the header has three tabs.
      if (crowd) api.getPanel("inspector").api.moveTo({ group: mixer.group });
      mixer.api.setActive();
      if (maximise) mixer.api.maximize();
    },
    [maximise, crowd],
  );
  await page.waitForTimeout(600);
  const auto = await page.evaluate(
    ([fullHtml, css]) => {
      const style = document.createElement("style");
      style.textContent = css;
      document.head.append(style);
      const box = document.createElement("div");
      box.innerHTML = fullHtml;
      document.querySelector(".console").replaceWith(box.firstElementChild);
      // The rule: full strips only when every strip's blocks fit without scrolling.
      return [...document.querySelectorAll(".sF-sections")].some((s) => s.scrollHeight > s.clientHeight + 1);
    },
    [full(), css],
  );
  const showFull = choice === "full" && !auto;
  await page.evaluate(
    ([html, actions, flow]) => {
      const box = document.createElement("div");
      box.innerHTML = html;
      document.querySelector(".mx").replaceWith(box.firstElementChild);
      new Function(`return (${flow})`)()();
      const group = window.taktloft.dock.api.getPanel("mixer").group.element;
      const slot = group.querySelector(".dv-right-actions-container");
      slot.querySelector(".mx-head")?.remove();
      slot.insertAdjacentHTML("beforeend", actions);
      // Words or icons: words while the tabs and the buttons both fit (in the app: a
      // ResizeObserver on the header).
      const head = slot.querySelector(".mx-head");
      const header = group.querySelector(".dv-tabs-and-actions-container");
      const tabs = group.querySelector(".dv-tabs-container");
      const others = [...slot.children].filter((e) => e !== head).reduce((w, e) => w + e.getBoundingClientRect().width, 0);
      const fits = tabs.scrollWidth + others + head.scrollWidth <= header.getBoundingClientRect().width / (parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1) - 8;
      head.classList.toggle("narrow", !fits);
    },
    [showFull ? full() : compact({ column }), headerActions(showFull, sel, { auto: choice === "full" && auto, column: column !== "closed" }), drawFlow.toString()],
  );
  await page.waitForTimeout(400);
  if (tip) {
    await page.evaluate(() => {
      const b = document.querySelector(".mx-head .view-toggle").getBoundingClientRect();
      const t = document.createElement("div");
      t.className = "mx-tip";
      t.textContent = document.querySelector(".mx-head .view-toggle").title;
      document.body.append(t);
      t.style.top = b.bottom + 6 + "px";
      t.style.left = Math.min(b.left, innerWidth - t.getBoundingClientRect().width - 8) + "px";
    });
  }
  if (menu) {
    const drop = page.locator(".dv-tabs-overflow-dropdown-default").first();
    if (await drop.count()) await drop.click();
    await page.waitForTimeout(300);
  }
  await page.screenshot({ path: `${out}/q-${name}.png` });
  console.log(name, { auto, showFull });
  await context.close();
}
await browser.close();
