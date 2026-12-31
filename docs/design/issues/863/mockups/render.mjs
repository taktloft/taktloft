// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #863: renders the mock-ups of undo that goes to the change, in the real app, into
// docs/design/issues/863/. Needs a built UI and `tools/devserver --demo` on port 8317. Only the
// demo song is used.
//
//   node render.mjs [only=a-score,b-mixer]

import fs from "node:fs";
import path from "node:path";
import { launchBrowser } from "../../../../../ui/scripts/browser.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const js = fs.readFileSync(path.join(here, "overlay.js"), "utf8");
const css = fs.readFileSync(path.join(here, "overlay.css"), "utf8");
const lucide = fs.readFileSync(path.join(here, "../../../../../ui/src/lucide.ts"), "utf8");
const undo = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">${lucide.match(/"undo-2": `([^`]*)`/)[1]}</svg>`;
const only = process.argv.find((a) => a.startsWith("only="))?.slice(5).split(",");

const DESK = { size: [1280, 800] };
/** name → place, window, interface size, theme. */
const SHOTS = {
  score: { place: "score", ...DESK },
  mixer: { place: "mixer", ...DESK },
  header: { place: "header", ...DESK },
  overview: { place: "overview", ...DESK },
  dark: { place: "score", ...DESK, theme: "dark" },
  "large-200": { place: "score", size: [960, 640], ui: 200 },
  "small-80": { place: "mixer", size: [560, 420], ui: 80 },
  "tiny-320": { place: "score", size: [320, 256] },
};
const TEXT = {
  score: { what: "Frets of 3 notes", where: "Bass · bar 14" },
  mixer: { what: "Volume of Vocals", where: "Mixer · Vocals", from: "−6.0 dB", to: "+2.5 dB" },
  header: { what: "Volume of Vocals", where: "Beside the score · Vocals", from: "−6.0 dB", to: "+2.5 dB" },
  overview: { what: "Volume of Bass", where: "Track overview · Bass", from: "−6.0 dB", to: "−3.5 dB" },
};

const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const jobs = ["a", "b", "c"].flatMap((v) => Object.entries(SHOTS).map(([name, shot]) => [v, name, shot])).filter(([v, name]) => !only || only.includes(`${v}-${name}`));

async function render([variant, name, { place, size, ui, theme }]) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: 1.5, colorScheme: theme ?? "light" });
  await context.addInitScript((percent) => {
    localStorage.clear();
    if (percent) {
      localStorage.setItem("uiSize", String(percent));
      localStorage.setItem("sizeUnit", "2");
    }
  }, ui);
  const page = await context.newPage();
  page.on("pageerror", (e) => console.log(variant, name, "page error:", e.message));
  await page.goto("http://127.0.0.1:8317/?demo");
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 12000 });
  if ((await page.evaluate(() => window.taktloft.view.system.title)) !== "Burn the Quiet") throw new Error("the demo song only");
  await page.addStyleTag({ content: css });
  await page.addScriptTag({ content: js });
  const seen = await page.evaluate(
    async ([variant, place, text, undo]) => {
      const at = place === "score" ? await window.mock863.score(13) : await window.mock863.control(place);
      const visible = at.x >= 0 && at.y >= 0 && at.right <= innerWidth && at.bottom <= innerHeight;
      return { visible, ...window.mock863.draw(variant, at, text, { undo }) };
    },
    [variant, place, TEXT[place], undo],
  );
  await page.waitForTimeout(200);
  await page.screenshot({ path: path.join(here, "..", `${variant}-${name}.png`) });
  console.log(`${variant}-${name}`, JSON.stringify(seen));
  await context.close();
}

// Three pages at a time: more of them starve each other in the software renderer.
const again = [];
await Promise.all(
  [0, 1, 2].map(async () => {
    for (let job = jobs.shift(); job; job = jobs.shift()) await render(job).catch(() => again.push(job));
  }),
);
// A page that didn't load in time gets a second try, on its own.
for (const job of again) await render(job);
await browser.close();
