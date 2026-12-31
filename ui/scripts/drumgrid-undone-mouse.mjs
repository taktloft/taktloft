// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid's mouse edits right after an undo go by the hits the song has (#901).
//   node scripts/drumgrid-undone-mouse.mjs [URL]

import { at, compare, drag, g, middle, tile } from "./drumgrid-undone.mjs";

const { page, box } = g;
const bar = (what) => page.locator(".drumgrid-selection-bar").locator(what);
const click = (step, modifiers = []) => async () => (await tile(step)).click({ modifiers, noWaitAfter: true });
await compare({
  "Alt+wheel": { pause: 450, run: async () => { await page.mouse.move(...await at(4)); await page.keyboard.down("Alt"); await page.mouse.wheel(0, -100); await page.keyboard.up("Alt"); } },
  "Fill every 2nd": { run: async () => bar('[data-fill="2"]').click() },
  "the shape ramp": { hit: true, run: async () => bar('[data-shape="up"]').click() },
  "the shape beats": { hit: true, run: async () => bar('[data-shape="beats"]').click() },
  "repeating by the edge": { hit: true, run: async () => {
    const edge = middle(await box(page.locator(".drumgrid-selection-edge")));
    await drag(edge, [(await at(15))[0], edge[1]]);
  } },
  "a click": { run: click(1) },
  "Shift+click": { run: click(1, ["Shift"]) },
  "Alt+click": { run: click(1, ["Alt"]) },
  "a drag": { hit: true, run: async () => drag(await at(0), await at(2)) },
  "a Ctrl+drag": { hit: true, run: async () => drag(await at(0), await at(8), ["Control"]) },
  "an Alt+drag": { hit: true, run: async () => { const [x, y] = await at(6); await drag([x, y], [x, y - 30], ["Alt"]); } },
  "a painted stroke": { mode: "p", run: async () => drag(await at(8), await at(0)) },
  "a stroke that starts on a hit undone": { mode: "p", run: async () => drag(await at(1), await at(5)) },
  "the velocity lane": { run: async () => {
    const lane = await box(page.locator(".drumgrid-velocity-area"));
    const [[a], [b]] = [await at(0), await at(7)];
    await drag([a, lane.y + lane.height * 0.1], [b, lane.y + lane.height * 0.4]);
  } },
});
