// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #99: renders the mockups to PNG (1440 × 900 window, twice the pixel density) and
// prints where the settings marked data-target sit in each state (px from the panel's top;
// the panel shows 767 px). Run measure-current.mjs first: the mockups are drawn over its
// window screenshots (../current-window-*.png).
//
//   node render.mjs OUT_DIR [only=prefix,prefix]

import path from "node:path";
import fs from "node:fs";
import { chromium } from "../../../../../ui/node_modules/playwright-core/index.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const out = process.argv[2] ?? path.join(here, "..");
const only = process.argv[3]?.split(",");

// name, page, state, theme[, window height]
const shots = [
  ["current-scroll-map", "current-map", "map", "light", 800],
  ["a-note-light", "a-scopes", "note", "light"],
  ["a-note-dark", "a-scopes", "note", "dark"],
  ["a-bar-light", "a-scopes", "bar", "light"],
  ["a-track-light", "a-scopes", "track", "light"],
  ["b-summary-light", "b-find", "summary", "light"],
  ["b-summary-dark", "b-find", "summary", "dark"],
  ["b-open-light", "b-find", "open", "light"],
  ["b-search-light", "b-find", "search", "light"],
  ["c-grid-light", "c-grid", "grid", "light"],
  ["c-grid-dark", "c-grid", "grid", "dark"],
  ["c-tuning-light", "c-grid", "tuning", "light"],
  // Needs the shots above in OUT_DIR = .. (the default).
  ["compare-light", "compare", "compare", "light", 990],
].filter(([name]) => !only || only.some((o) => name.startsWith(o)));

fs.mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium" });
for (const [name, file, state, theme, height = 900] of shots) {
  const page = await browser.newPage({ viewport: { width: 1440, height }, deviceScaleFactor: 2 });
  page.on("pageerror", (e) => console.log(name, "page error:", e.message));
  await page.goto(`file://${here}/${file}.html?state=${state}&theme=${theme}`);
  await page.waitForLoadState("networkidle");
  await page.evaluate(async () => {
    await document.fonts.load("20px Bravura");
    await document.fonts.ready;
  });
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}/${name}.png` });
  const at = await page.evaluate(() => {
    const top = document.querySelector(".panel")?.getBoundingClientRect().top ?? 0;
    return Object.fromEntries([...document.querySelectorAll("[data-target]")].map((e) => [e.dataset.target, Math.round(e.getBoundingClientRect().top - top)]));
  });
  console.log(name, JSON.stringify(at));
  await page.close();
}
await browser.close();
