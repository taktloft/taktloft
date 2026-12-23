// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #726: renders today's Edit panel and the three prototypes in every shape into OUT_DIR.
// Needs a built UI and `tools/devserver`; only the demo song is used.
//
//   node render.mjs [OUT_DIR] [only=name,name]

import fs from "node:fs";
import path from "node:path";
import { launchBrowser } from "../../../../../ui/scripts/browser.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const out = process.argv[2] ?? path.join(here, "..");
const only = process.argv[3]?.replace("only=", "").split(",");
const url = "http://127.0.0.1:8317/?demo";
const read = (f) => fs.readFileSync(path.join(here, f), "utf8");
const VARIANTS = { now: null, a: "a-columns.js", b: "b-scopes.js", c: "c-detail.js" };
// name: window size, where the panel is, interface size, theme
const SHAPES = {
  side: { size: [1440, 900], place: "right" },
  bottom: { size: [1440, 900], place: "bottom" },
  top: { size: [1440, 900], place: "top" },
  window: { size: [1200, 800], place: "window" },
  "window-dark": { size: [1200, 800], place: "window", theme: "dark" },
  "large-200": { size: [960, 640], ui: 200 },
  "small-80": { size: [560, 420], ui: 80 },
  "tiny-320": { size: [320, 256] },
  medium: { size: [1440, 900], place: "float", box: [660, 560] },
  "top-bar": { size: [1440, 900], place: "top", tab: "Bar" },
};
/** An extra picture with something opened in place. */
const OPENED = { b: ["top", '.r-more [data-more="chord"]'], c: ["top", '[data-scope="track"] .item:nth-child(3) .chip'] };

const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

async function open(size, ui, theme) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: 1.5 });
  await context.addInitScript(([percent]) => {
    localStorage.clear();
    if (percent) {
      localStorage.setItem("uiSize", String(percent));
      localStorage.setItem("sizeUnit", "2");
    }
  }, [ui]);
  const page = await context.newPage();
  page.on("pageerror", (e) => console.log("page error:", e.message));
  await page.emulateMedia({ colorScheme: theme ?? "light" });
  await page.goto(url);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
  await page.waitForTimeout(700);
  return { context, page };
}

/** The panel's blocks, taken once from a normal window. */
async function harvest() {
  const { context, page } = await open([1440, 900]);
  await page.addScriptTag({ content: read("harvest.js") });
  const blocks = {};
  for (const tab of ["note", "bar", "track", "song"]) {
    await page.click(`.edit-tabs [data-tab="${tab}"]`);
    await page.waitForTimeout(700);
    Object.assign(blocks, await page.evaluate((t) => window.mkHarvest(t), tab));
  }
  await context.close();
  return blocks;
}

const blocks = await harvest();
for (const [variant, script] of Object.entries(VARIANTS)) {
  for (const [name, shape] of Object.entries(SHAPES)) {
    const id = `${variant}-${name}`;
    if (only && !only.some((o) => id.startsWith(o))) continue;
    // Today's panel: only the four places it is docked or popped out, for comparison.
    if (variant === "now" && !["side", "bottom", "top", "window"].includes(name)) continue;
    if (variant === "c" && shape.tab) continue; // C has no tabs.
    const { context, page } = await open(shape.size, shape.ui, shape.theme);
    let target = page;
    if (shape.place === "window") {
      const popped = context.waitForEvent("page");
      await page.evaluate(() => window.taktloft.dock.popout("inspector"));
      target = await popped;
      await target.setViewportSize({ width: shape.size[0], height: shape.size[1] });
      await target.emulateMedia({ colorScheme: shape.theme ?? "light" });
    } else if (shape.place === "float") {
      await page.evaluate(([w, h]) => {
        window.taktloft.dock.moveTo("inspector", "float");
        window.taktloft.dock.api.getPanel("inspector").group.api.setSize({ width: w, height: h });
      }, shape.box);
    } else if (shape.place) {
      if (shape.place !== "right") await page.evaluate((p) => window.taktloft.dock.moveTo("inspector", p), shape.place);
      await page.evaluate(() => window.taktloft.dock.show("inspector"));
    } else {
      // Compact layout: the panel is a sheet, opened as the user opens it.
      if (!(await page.locator(".inspector").isVisible())) await page.evaluate(() => window.taktloft.dock.show("inspector"));
    }
    await target.waitForTimeout(900);
    if (script) {
      await target.addScriptTag({ content: read("common.js") });
      await target.addScriptTag({ content: read(script) });
      await target.evaluate(([b, css]) => window.mkVariant(structuredClone(b), css), [blocks, read("base.css")]);
      await target.waitForTimeout(700);
    }
    if (shape.tab) {
      await target.locator(".mk-tabs button, .edit-tabs button", { hasText: shape.tab }).first().click();
      await target.waitForTimeout(500);
    }
    const panel = await target.evaluate(() => {
      const r = document.querySelector(".inspector")?.getBoundingClientRect();
      return r ? `${Math.round(r.width)}x${Math.round(r.height)}` : "none";
    });
    console.log(id, panel);
    await target.screenshot({ path: path.join(out, `${id}.png`) });
    const opened = OPENED[variant];
    if (opened && opened[0] === name) {
      await target.locator(opened[1]).click({ timeout: 4000 }).catch((e) => console.log(id, "open:", e.message.split("\n")[0]));
      await target.waitForTimeout(300);
      await target.screenshot({ path: path.join(out, `${id}-open.png`) });
    }
    await context.close();
  }
}
await browser.close();
