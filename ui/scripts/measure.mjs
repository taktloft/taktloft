// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Measures the UI in Chromium, the engine of WebView2 (spike S2, ADR 0004): first page, the
// time until every column has arrived, and the keystroke benchmark (plan §5.1). Needs
// `tools/devserver` running and a Chromium (CHROMIUM, default /usr/bin/chromium).
//
//   node scripts/measure.mjs [URL] [--keys N] [--screenshots DIR] [--dpr N] [--gpu]
//
// Screenshots only of the demo song: corpus songs are private.

import { chromium } from "playwright-core";

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : fallback;
};
const url = args.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const keys = Number(option("--keys", "1000"));
const screenshots = option("--screenshots", null);
const dpr = Number(option("--dpr", "1"));
// Without a GPU (CI, virtual machines) Chromium draws WebGL with SwiftShader on the CPU.
const launchArgs = args.includes("--gpu") ? [] : ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  headless: !args.includes("--headed"),
  args: launchArgs,
});
const page = await browser.newPage({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: dpr });
page.on("pageerror", (e) => console.error("page error:", e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
await page.waitForFunction(() => window.taktloft.view.allColumnsAt > 0, null, { timeout: 120000 });
const start = await page.evaluate(() => ({
  firstPage: window.taktloft.firstPage,
  marks: window.taktloft.marks,
  allColumns: window.taktloft.view.allColumnsAt,
  columns: window.taktloft.view.columns.size,
}));

if (screenshots) {
  await page.screenshot({ path: `${screenshots}/light.png` });
  await page.click("#theme");
  await page.waitForTimeout(200);
  await page.screenshot({ path: `${screenshots}/dark.png` });
  await page.click("#theme");
}

const bench = keys > 0 ? await page.evaluate((n) => window.taktloft.benchKeys(n), keys) : null;
console.log(JSON.stringify({ url, dpr, start, bench }, null, 2));
await browser.close();

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
