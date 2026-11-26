// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Issues #99 and #106: takes the window screenshots (demo song only) that the merge mockups
// are drawn over: bg-studio-* (today's default layout), bg-nopalette-* (the edit palette
// closed, so the score is wider) and bg-select-light (palette closed, six beats selected).
// Needs tools/devserver started without a file.
//
//   node backgrounds.mjs OUT_DIR URL      (URL e.g. http://127.0.0.1:8317/)

import { chromium } from "../../../../../../ui/node_modules/playwright-core/index.mjs";

const out = process.argv[2];
const base = process.argv[3] ?? "http://127.0.0.1:8317/";
const url = base.includes("?") ? base : `${base.replace(/\/?$/, "/")}?demo`;
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

async function open(theme) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, colorScheme: theme });
  await page.addInitScript(() => localStorage.clear());
  await page.goto(url);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  const title = await page.evaluate(() => window.taktloft.view.system.title);
  if (title !== "Demo") throw new Error("screenshots are taken of the demo song only");
  return page;
}

const settle = async (page) => {
  await page.evaluate(() => window.taktloft.view.settled());
  await page.waitForTimeout(900);
};

/** The cursor on the `beat`-th beat with notes (lowest string); `extend` beats more selected. */
async function cursor(page, beat, extend = 0) {
  await page.evaluate((b) => {
    const v = window.taktloft.view;
    document.getElementById("score").focus();
    const t = v.beatsWithNotes()[b];
    v.setCursor(v.cursorOn(v.columns.get(t.column), t.beat, t.note.string));
    v.drawNow();
  }, beat);
  await settle(page);
  for (let k = 0; k < extend; k++) await page.keyboard.press("Shift+ArrowRight");
  if (extend) await settle(page);
}

for (const theme of ["light", "dark"]) {
  const page = await open(theme);
  await cursor(page, 2);
  await cursor(page, 2);
  await page.screenshot({ path: `${out}/bg-studio-${theme}.png` });
  await page.evaluate(() => window.taktloft.dock.hide("palette"));
  await settle(page);
  await cursor(page, 2);
  await page.screenshot({ path: `${out}/bg-nopalette-${theme}.png` });
  if (theme === "light") {
    await cursor(page, 2, 5);
    await page.screenshot({ path: `${out}/bg-select-light.png` });
  }
  await page.close();
}
await browser.close();
