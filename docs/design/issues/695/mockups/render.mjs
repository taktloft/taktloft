// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Renders the mock-ups of #695 into the real app: needs `tools/devserver --demo` (the demo song
// only, never a corpus song) on port 8317, built from #680's branch.
//
//   node render.mjs OUTPUT_DIRECTORY [full compact now]

import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { variants, drawFlow, headerActions } from "./variants.mjs";
import { channels } from "./data.mjs";

const { chromium } = createRequire(import.meta.url)("playwright");
const out = process.argv[2];
const only = process.argv.slice(3);
const css = readFileSync(new URL("./mixer.css", import.meta.url), "utf8");
const names = { full: "chosen-full", compact: "chosen-compact", now: "now" };

// [name, window width, height, interface size, theme, maximise the mixer]
const cases = [
  ["normal", 1280, 800, 100, "dark", false],
  ["light", 1280, 800, 100, "light", false],
  ["maximised", 1280, 800, 100, "dark", true],
  ["large", 960, 640, 200, "dark", true],
  ["small", 560, 420, 80, "dark", true],
  ["tiny", 320, 256, 100, "dark", true],
];

const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
for (const v of only.length ? only : ["full", "compact"]) {
  for (const [label, width, height, size, theme, maximise] of cases) {
    if (v === "now" && label !== "normal" && label !== "light") continue;
    const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2 });
    await context.addInitScript(
      ([size, theme]) => {
        localStorage.setItem("uiSize", String(size));
        localStorage.setItem("theme", theme);
      },
      [size, theme],
    );
    const page = await context.newPage();
    await page.goto("http://127.0.0.1:8317/?demo");
    await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
    if ((await page.evaluate(() => window.taktloft.view.system.title)) !== "Demo") throw new Error("demo song only");
    // 320×256: #680's branch has no compact layout yet (#647 is on main), so its toolbar fills
    // the window; hide it to judge the panel, as #655 did.
    if (width < 400) await page.addStyleTag({ content: "#toolbar, #titlebar, .titlebar { display: none !important; }" });
    await page.evaluate((maximise) => {
      const panel = window.taktloft.dock.api.getPanel("mixer");
      panel.api.setActive();
      if (maximise) panel.api.maximize();
    }, maximise);
    await page.waitForTimeout(600);
    if (v !== "now") {
      await page.evaluate(
        ([html, css]) => {
          const style = document.createElement("style");
          style.textContent = css;
          document.head.append(style);
          const console = document.querySelector(".console");
          const box = document.createElement("div");
          box.innerHTML = html;
          console.replaceWith(box.firstElementChild);
        },
        [variants[v](), css],
      );
      // The buttons go into the mixer's panel header, right of the tabs; below 520 px of panel
      // width they show their icons only (in the app: a ResizeObserver on the panel).
      await page.evaluate(
        (actions) => {
          const group = window.taktloft.dock.api.getPanel("mixer").group.element;
          const slot = group.querySelector(".dv-right-actions-container");
          slot.innerHTML = actions;
          const narrow = group.querySelector(".mx").getBoundingClientRect().width / (parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1) < 520;
          slot.firstElementChild.classList.toggle("narrow", narrow);
        },
        headerActions(v === "full", channels.find((c) => c.selected)?.name),
      );
    }
    await page.waitForTimeout(300);
    if (v === "compact") await page.evaluate(`(${drawFlow})()`);
    await page.screenshot({ path: `${out}/${names[v]}-${label}.png` });
    await context.close();
  }
}
await browser.close();
