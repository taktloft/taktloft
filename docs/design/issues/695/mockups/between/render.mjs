// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Renders the second round of mock-ups for #695 into the real app: needs `tools/devserver
// --demo --port 8317` (the demo song only, never a corpus song).
//
//   node render.mjs OUTPUT_DIRECTORY [d e f]
//
// A panel that is tall enough shows full strips, otherwise the compact ones, as in the app.

import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { stage, strips } from "./parts.mjs";

const { chromium } = createRequire(import.meta.url)("playwright");
const out = process.argv[2];
const only = process.argv.length > 3 ? process.argv.slice(3) : ["d", "e", "f"];
const names = { d: "between-desk", e: "between-lanes", f: "between-stage" };
const css = readFileSync(new URL("./between.css", import.meta.url), "utf8");
// [name, window width, height, interface size, theme, maximise the mixer]
const cases = [
  ["normal", 1280, 800, 100, "dark", false],
  ["maximised", 1280, 800, 100, "dark", true],
  ["light", 1280, 800, 100, "light", true],
  ["large", 960, 640, 200, "dark", true],
  ["small", 560, 420, 80, "dark", true],
  ["tiny", 320, 256, 100, "dark", true],
];
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
async function shot(v, [label, width, height, size, theme, maximise]) {
  const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2 });
  await context.addInitScript(([size, theme]) => {
    localStorage.setItem("uiSize", String(size));
    localStorage.setItem("theme", theme);
  }, [size, theme]);
  const page = await context.newPage();
  await page.goto("http://127.0.0.1:8317/?demo");
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
  if ((await page.evaluate(() => window.taktloft.view.system.title)) !== "Demo") throw new Error("demo song only");
  // A small window has the compact layout: the panel opens in a sheet from the bar below.
  const compact = await page.evaluate(() => "compact" in document.body.dataset);
  if (compact) {
    await page.locator("#rail button, nav button").filter({ hasText: "Mixer" }).first().click();
    await page.waitForSelector(".sheet-body .console.mixer");
  } else await page.evaluate((maximise) => {
    const panel = window.taktloft.dock.api.getPanel("mixer");
    panel.api.setActive();
    if (maximise) panel.api.maximize();
  }, maximise);
  await page.waitForTimeout(900);
  const html = v === "f" ? [stage(true), stage(false)] : [strips(v, true, false), strips(v, false, true), strips(v, false, false)];
  const chosen = await page.evaluate(([html, css, isStage]) => {
    const style = document.createElement("style");
    style.textContent = css;
    document.head.append(style);
    let el = document.querySelector(".console.mixer");
    const show = (markup) => {
      const box = document.createElement("div");
      box.innerHTML = markup;
      el.replaceWith(box.firstElementChild);
      el = document.querySelector(".mx2");
    };
    const wide = el.clientWidth >= 620;
    if (isStage) show(html[wide ? 0 : 1]);
    else {
      show(html[0]);
      const list = el.querySelector(".strips");
      if (list.scrollHeight > list.clientHeight + 1) show(html[wide ? 1 : 2]);
    }
    return el.className + " " + el.clientWidth + "x" + el.clientHeight;
  }, [html, css, v === "f"]);
  await page.waitForTimeout(300);
  // The app's own buttons in the panel's header, as they stand in this view.
  await page.evaluate((isStage) => {
    const isFull = document.querySelector(".mx2").classList.contains("full");
    const toggle = document.querySelector(".mixer-head .view-toggle");
    if (!toggle) return;
    toggle.removeAttribute("aria-disabled");
    toggle.setAttribute("aria-pressed", String(isFull || isStage));
    if (isStage) for (const words of document.querySelectorAll(".mixer-head span")) {
      if (words.textContent === "Full strips") words.textContent = "Stage";
    }
    if (isFull) document.querySelector(".mixer-head .channel-toggle")?.remove();
  }, v === "f");
  await page.screenshot({ path: `${out}/${names[v]}-${label}.png` });
  console.log(v, label, chosen);
  await context.close();
}
for (const c of cases) await Promise.all(only.map((v) => shot(v, c)));
await browser.close();
