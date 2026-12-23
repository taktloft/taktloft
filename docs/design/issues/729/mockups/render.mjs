// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #729: renders the mock-ups of M05's four UI sets (#138, #144, #146, #152) into
// docs/design/issues/<issue>/. Needs a built UI and `tools/devserver` on port 8317; only the
// demo song is used.
//
//   node render.mjs [OUT_DIR] [only=138/a,144/c-dark]

import fs from "node:fs";
import path from "node:path";
import { launchBrowser } from "../../../../../ui/scripts/browser.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const issues = process.argv[2] && !process.argv[2].startsWith("only=") ? process.argv[2] : path.join(here, "../..");
const only = process.argv.find((a) => a.startsWith("only="))?.slice(5).split(",");
const url = "http://127.0.0.1:8317/?demo";
const read = (f) => fs.readFileSync(path.join(here, f), "utf8");

/** Every mock-up is shown in these: name → window, interface size, theme. */
const EDGES = {
  dark: { size: [1440, 900], theme: "dark" },
  small: { size: [800, 600] },
  "large-200": { size: [960, 640], ui: 200 },
  "small-80": { size: [560, 420], ui: 80 },
  "tiny-320": { size: [320, 256] },
};
const DESK = { size: [1440, 900] };
// issue → script, and per picture what is opened (`state`, the set's script knows it).
const SETS = {
  138: { script: "notation.js", main: { a: ["note", "bar"], b: ["note", "bar"], c: ["text", "strum", "bar"] } },
  144: { script: "view.js", main: { r: ["vertical", "horizontal", "grid"], a: ["menu"], b: ["menu"], c: ["menu", "zoomed"] } },
  146: { script: "style.js", main: { a: ["page", "notation", "chords", "search"], b: ["page", "notation"], c: ["tempo", "header", "margins"] } },
  152: { script: "output.js", main: { a: ["pdf", "print", "audio", "gp"], b: ["menu", "pdf"], c: ["pack", "again"], i: ["drop", "opened"] } },
};

const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

async function open(size, { ui, theme, scale = 1.5, page: paged = false, headers = true } = {}) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: scale });
  await context.addInitScript(([percent, names]) => {
    localStorage.clear();
    if (!names) localStorage.setItem("trackHeaders", "false");
    if (percent) {
      localStorage.setItem("uiSize", String(percent));
      localStorage.setItem("sizeUnit", "2");
    }
  }, [ui, headers]);
  const page = await context.newPage();
  page.on("pageerror", (e) => console.log("page error:", e.message));
  await page.emulateMedia({ colorScheme: theme ?? "light" });
  await page.goto(url);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.system, null, { timeout: 60000 });
  await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
  if ((await page.evaluate(() => window.taktloft.view.mode)) !== (paged ? "page" : "horizontal")) {
    await page.evaluate(() => document.querySelector("#page-view").click());
  }
  await page.waitForTimeout(700);
  return { context, page };
}

/** Pictures of the demo's real score, for the paper pages: all tracks, and one part. */
async function harvest() {
  const scores = {};
  for (const [kind, width, tracks] of [["full", 1220, null], ["part", 1010, [0]]]) {
    for (const theme of ["light", "dark"]) {
      const { context, page } = await open([width, 6900], { theme, page: true, headers: false, scale: 1 });
      await page.evaluate((t) => {
        for (const id of ["inspector", "overview", "mixer"]) window.taktloft.dock.hide(id);
        return window.taktloft.app.actions.showTracks(t);
      }, tracks);
      // A resize makes the view lay the systems out for the room it has now.
      await page.waitForTimeout(600);
      await page.setViewportSize({ width: width + 40, height: 6900 });
      await page.waitForTimeout(1800);
      const at = await page.evaluate(() => {
        const v = window.taktloft.view;
        // No cursor on paper.
        v.cursor = null;
        v.selection = null;
        v.requestDraw();
        const r = v.canvas.getBoundingClientRect();
        const px = v.canvas.clientWidth / v.canvas.width;
        return { x: r.x, y: r.y, w: r.width, h: r.height, pitch: v.pitch * v.scale, count: v.systems.length, px, zoom: v.zoom };
      });
      await page.waitForTimeout(500);
      const clip = { x: at.x + 8, y: at.y, width: at.w - 20, height: Math.min(at.h, at.count * at.pitch + 20) };
      const img = await page.screenshot({ clip });
      scores[`${kind}${theme === "dark" ? "-dark" : ""}`] = {
        img: `data:image/png;base64,${img.toString("base64")}`,
        width: clip.width, full: clip.width, pitch: at.pitch, top: 0, count: at.count,
      };
      console.log("score", kind, theme, JSON.stringify(at));
      await context.close();
    }
  }
  return scores;
}

let scores = null;
for (const [issue, set] of Object.entries(SETS)) {
  for (const [variant, states] of Object.entries(set.main)) {
    const shots = states.map((state) => [state, DESK, state]);
    if (variant !== "r" && variant !== "i") for (const [name, shape] of Object.entries(EDGES)) shots.push([name, shape, states[0]]);
    if (variant === "r" || variant === "i") shots.push([`${states[0]}-dark`, EDGES.dark, states[0]]);
    for (const [name, shape, state] of shots) {
      const id = `${issue}/${variant}-${name}`;
      if (only && !only.some((o) => id.startsWith(o))) continue;
      if (issue !== "138") scores ??= await harvest();
      const { context, page } = await open(shape.size, shape);
      await page.evaluate((s) => (window.mkScores = s), scores);
      await page.addScriptTag({ content: read("common.js") });
      await page.addScriptTag({ content: read(set.script) });
      await page.evaluate((css) => window.mk.style(css), read("base.css"));
      const done = await page.evaluate(([v, s, dark]) => window.mkShow(v, s, dark), [variant, state, shape.theme === "dark"]);
      await page.waitForTimeout(500);
      await page.screenshot({ path: path.join(issues, `${id}.png`) });
      console.log(id, done ?? "");
      await context.close();
    }
  }
}
await browser.close();
