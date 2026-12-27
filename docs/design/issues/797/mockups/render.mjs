// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #797: renders the mock-ups of grace notes into docs/design/issues/797/. Shares the layers
// of ../../729/mockups/ and ../../746/mockups/. Needs a built UI and three `tools/devserver
// --demo`, whose fourth bar gets its grace notes here: none on port 8317, one on 8318, two in a
// row on 8319 (start them afresh for every full run). Only the demo song is used.
//
//   node render.mjs [write] [only=a-add,c-dark]

import fs from "node:fs";
import path from "node:path";
import { launchBrowser } from "../../../../../ui/scripts/browser.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const sources = [
  ["../../729/mockups/common.js", "../../746/mockups/shared.js", "grace.js"],
  ["../../729/mockups/base.css"],
].map((list) => list.map((f) => fs.readFileSync(path.join(here, f), "utf8")));
const only = process.argv.find((a) => a.startsWith("only="))?.slice(5).split(",");

const DESK = { size: [1440, 900] };
/** Every mock-up is shown in these: name → window, interface size, theme. */
const EDGES = {
  dark: { size: [1440, 900], theme: "dark" },
  small: { size: [800, 600] },
  "large-200": { size: [960, 640], ui: 200 },
  "small-80": { size: [560, 420], ui: 80 },
  "tiny-320": { size: [320, 256] },
};
/** Per mock-up: state → the song it needs; the first one is shown in every edge case. */
const VARIANTS = {
  a: { edit: 8318, add: 8317 },
  b: { open: 8318, chain: 8319 },
  c: { typing: 8318, chain: 8319 },
};
/** The grace notes before the second chord of bar 4: fret, on the D string. */
const GRACES = { 8318: [0], 8319: [2, 4] };

const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

/** The page with the chord's note on the D string clicked. */
async function open(port, { size, ui, theme }) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: 1.5, colorScheme: theme ?? "light" });
  await context.addInitScript((percent) => {
    localStorage.clear();
    if (percent) {
      localStorage.setItem("uiSize", String(percent));
      localStorage.setItem("sizeUnit", "2");
    }
  }, ui);
  const page = await context.newPage();
  page.on("pageerror", (e) => console.log("page error:", e.message));
  await page.goto(`http://127.0.0.1:${port}/?demo`);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.system, null, { timeout: 60000 });
  await page.evaluate(() => {
    const t = window.taktloft;
    t.app.actions.showTracks(null);
    t.dock.hide("overview");
    t.dock.hide("mixer");
    // The server remembers how the song was looked at.
    t.view.setZoom(1);
    t.view.x = 0;
    t.view.y = 0;
    t.view.requestDraw();
  });
  await page.waitForTimeout(500);
  const click = async () => {
    const at = await page.evaluate(() => {
      const v = window.taktloft.view;
      const c = v.columns.get(3);
      const r = v.canvas.getBoundingClientRect();
      const k = r.width / v.canvas.clientWidth;
      return [r.x + (v.columnX(3) + c.beats[1].x - v.x) * v.scale * k, r.y + (c.notes[c.beats[1].firstNote + 2].yTab - v.y) * v.scale * k];
    });
    await page.mouse.click(...at);
    await page.waitForTimeout(400);
  };
  if (size[0] > 1000) await click();
  else {
    // Bar 4 is out of sight: with the keys.
    await page.evaluate(() => window.taktloft.editorApi.goTo(0, 3));
    for (const key of ["ArrowRight", "ArrowDown", "ArrowDown", "ArrowDown"]) {
      await page.waitForTimeout(150);
      await page.keyboard.press(key);
    }
  }
  return { context, page, click };
}

if (process.argv.includes("write")) {
  for (const [port, frets] of Object.entries(GRACES)) {
    const { context, page, click } = await open(port, DESK);
    for (const fret of frets) {
      await page.keyboard.press("Insert");
      await page.waitForTimeout(300);
      await page.keyboard.press(String(fret));
      await page.waitForTimeout(300);
      await page.evaluate(() => window.taktloft.editorApi.set({ beatEffects: { grace: "before" } }));
      await page.waitForTimeout(300);
      await click();
    }
    await context.close();
  }
}

async function shoot([variant, name, port, shape, state]) {
  const { context, page } = await open(port, shape);
  for (const content of sources[0]) await page.addScriptTag({ content });
  await page.evaluate((css) => window.mk.style(css), sources[1][0]);
  await page.waitForTimeout(700);
  await page.evaluate(([v, s]) => window.mkShow(v, s), [variant, state]);
  await page.waitForTimeout(300);
  await page.screenshot({ path: path.join(here, "..", `${variant}-${name}.png`) });
  console.log(`${variant}-${name}`);
  await context.close();
}

const shots = Object.entries(VARIANTS)
  .flatMap(([variant, states]) => {
    const list = Object.entries(states).map(([state, port]) => [variant, state, port, DESK, state]);
    const [first, port] = Object.entries(states)[0];
    return [...list, ...Object.entries(EDGES).map(([name, shape]) => [variant, name, port, shape, first])];
  })
  .filter(([variant, name]) => !only || only.some((o) => `${variant}-${name}`.startsWith(o)));
// Three at a time.
await Promise.all([0, 1, 2].map(async () => { while (shots.length) await shoot(shots.shift()); }));
await browser.close();
