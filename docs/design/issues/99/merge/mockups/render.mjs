// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Issues #99 and #106: renders the merge mockups to PNG (1440 × 900 window, twice the pixel
// density). Run backgrounds.mjs first: the mockups are drawn over its screenshots (../bg/).
//
//   node render.mjs [OUT_DIR] [only=prefix,prefix]

import path from "node:path";
import fs from "node:fs";
import { chromium } from "../../../../../../ui/node_modules/playwright-core/index.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const out = process.argv[2] ?? path.join(here, "..");
const only = process.argv[3]?.split(",");

// name, page, state, theme
const shots = [
  ["m1-note-light", "m1-one-panel", "note", "light"],
  ["m1-note-dark", "m1-one-panel", "note", "dark"],
  ["m1-more-light", "m1-one-panel", "more", "light"],
  ["m1-mixed-light", "m1-one-panel", "mixed", "light"],
  ["m1-bar-light", "m1-one-panel", "bar", "light"],
  ["m2-two-panels-light", "m2-two-panels", "note", "light"],
  ["m3-context-bar-light", "m3-context-bar", "note", "light"],
  ["search-mixed-light", "m1-one-panel", "search", "light"],
  ["search-prefix-dark", "m1-one-panel", "prefix", "dark"],
  ["search-empty-de-light", "m1-one-panel", "empty", "light"],
].filter(([name]) => !only || only.some((o) => name.startsWith(o)));

fs.mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium" });
for (const [name, file, state, theme] of shots) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
  page.on("pageerror", (e) => console.log(name, "page error:", e.message));
  await page.goto(`file://${here}/${file}.html?state=${state}&theme=${theme}`);
  await page.waitForLoadState("networkidle");
  await page.evaluate(async () => {
    await document.fonts.load("20px Bravura");
    await document.fonts.ready;
  });
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}/${name}.png` });
  // Panels must not overflow: report content that runs past the bottom of a panel.
  const overflow = await page.evaluate(() =>
    [...document.querySelectorAll(".panel, .lpanel")].map((p) => p.scrollHeight - p.clientHeight).filter((d) => d > 0),
  );
  console.log(name, overflow.length ? `overflow ${overflow.join(", ")} px` : "ok");
  await page.close();
}
await browser.close();
