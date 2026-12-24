// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #746: renders the mock-ups of M06's five UI sets into docs/design/issues/746/<set>/.
// Shares the layers and styles of M05's mock-ups (../../729/mockups/). Needs a built UI and two
// `tools/devserver`: one on port 8317 (the demo song), one without a song on port 8318 (the
// start page). Only the demo song is used.
//
//   node render.mjs [only=settings/a,tuner/c-dark]

import fs from "node:fs";
import path from "node:path";
import { launchBrowser } from "../../../../../ui/scripts/browser.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const shared = path.join(here, "../../729/mockups");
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
/** What needs another page than the demo song at the desk. */
const SHAPES = {
  start: { size: [1100, 760], start: true },
  "menu-small": EDGES.small, "menu-200": EDGES["large-200"], "menu-80": EDGES["small-80"], "menu-320": EDGES["tiny-320"],
};
// Set → per mock-up what is opened; the first state is also shown in every edge case.
const SETS = {
  settings: { a: ["audio", "checks", "shortcuts", "docked", "start"], b: ["audio", "checks", "shortcuts", "docked", "start"], c: ["open", "typed", "shortcuts", "start"] },
  notation: { a: ["note", "bar"], b: ["note", "bar", "tuplet"], c: ["note", "bar"], d: ["note", "menu", "bar", "menu-small", "menu-200", "menu-80", "menu-320"] },
  practice: { a: ["open", "playing", "focus"], b: ["open", "playing", "focus"], c: ["open", "playing", "focus"] },
  instruments: { a: ["fretboard", "keyboard", "drums", "left"], b: ["fretboard", "keyboard", "drums"], c: ["fretboard", "drums"] },
  tuner: { a: ["play", "input"], b: ["play", "one"], c: ["play", "bass"] },
};

const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

async function open({ size, ui, theme, start }) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: 1.5 });
  await context.addInitScript((percent) => {
    localStorage.clear();
    if (percent) {
      localStorage.setItem("uiSize", String(percent));
      localStorage.setItem("sizeUnit", "2");
    }
  }, ui);
  const page = await context.newPage();
  page.on("pageerror", (e) => console.log("page error:", e.message));
  await page.emulateMedia({ colorScheme: theme ?? "light" });
  await page.goto(start ? "http://127.0.0.1:8318/" : "http://127.0.0.1:8317/?demo");
  if (start) {
    await page.waitForFunction(() => document.body.dataset.landing === "true", null, { timeout: 60000 });
  } else {
    await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.system, null, { timeout: 60000 });
    await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
    if ((await page.evaluate(() => window.taktloft.view.mode)) !== "horizontal") await page.keyboard.press("v");
  }
  await page.waitForTimeout(700);
  return { context, page };
}

for (const [set, variants] of Object.entries(SETS)) {
  for (const [variant, states] of Object.entries(variants)) {
    const shots = states.map((state) => [state, SHAPES[state] ?? DESK, state]);
    for (const [name, shape] of Object.entries(EDGES)) shots.push([name, shape, states[0]]);
    for (const [name, shape, state] of shots) {
      const id = `${set}/${variant}-${name}`;
      if (only && !only.some((o) => id.startsWith(o))) continue;
      const { context, page } = await open(shape);
      await page.addScriptTag({ content: fs.readFileSync(path.join(shared, "common.js"), "utf8") });
      for (const f of ["shared.js", `${set}.js`]) await page.addScriptTag({ content: fs.readFileSync(path.join(here, f), "utf8") });
      await page.evaluate((css) => window.mk.style(css), fs.readFileSync(path.join(shared, "base.css"), "utf8"));
      await page.evaluate(([v, s]) => window.mkShow(v, s), [variant, state]);
      await page.waitForTimeout(500);
      fs.mkdirSync(path.join(here, "..", set), { recursive: true });
      await page.screenshot({ path: path.join(here, "..", `${id}.png`) });
      console.log(id);
      await context.close();
    }
  }
}
await browser.close();
