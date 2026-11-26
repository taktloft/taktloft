// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Frame times while scrolling (plan §16: scroll at 120 fps), in Chromium against
// `tools/devserver`: scrolls one staff space per frame for 120 frames, twice, and prints how
// long frames took and how much of it was the UI's own work.
//
//   node scripts/frames.mjs [URL] [--gpu]

import { chromium } from "playwright-core";

const args = process.argv.slice(2);
const url = args.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: args.includes("--gpu") ? [] : ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, {
  timeout: 120000,
});
const result = await page.evaluate(async () => {
  const view = window.taktloft.view;
  const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
  const pass = async () => {
    const frames = [];
    const work = [];
    view.x = 0;
    let last = await frame();
    for (let i = 0; i < 120; i++) {
      const started = performance.now();
      view.x += 1;
      view.drawNow();
      work.push(performance.now() - started);
      const now = await frame();
      frames.push(now - last);
      last = now;
    }
    const at = (values, q) => [...values].sort((a, b) => a - b)[Math.floor(q * (values.length - 1))];
    return {
      frameP50: at(frames, 0.5),
      frameP90: at(frames, 0.9),
      frameMax: at(frames, 1),
      workP50: at(work, 0.5),
      workP90: at(work, 0.9),
    };
  };
  return { first: await pass(), second: await pass() };
});
console.log(JSON.stringify(result, null, 2));
await browser.close();

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
