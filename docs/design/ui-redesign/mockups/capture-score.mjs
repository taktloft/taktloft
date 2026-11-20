// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Renders the demo song's score with each palette (renderer roles from palette.js).
import fs from "node:fs";
import { chromium } from "../../../../ui/node_modules/playwright-core/index.mjs";
import { PRESETS, palette, scoreRoles } from "./palette.js";
const b = await chromium.launch({ executablePath: "/usr/bin/chromium", args: ["--use-angle=swiftshader","--enable-unsafe-swiftshader"] });
fs.mkdirSync("score", { recursive: true });
const jobs = [];
for (const name of Object.keys(PRESETS)) for (const mode of ["dark","light"]) for (const view of ["strip","page","narrow"]) jobs.push({name, mode, view});
for (const { name, mode, view } of jobs) {
  const p = await b.newPage({ viewport: view === "narrow" ? { width: 1040, height: 1300 } : { width: 1500, height: 1000 }, deviceScaleFactor: 2, colorScheme: mode });
  await p.goto("http://127.0.0.1:8317/");
  await p.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 30000 });
  if (await p.evaluate(() => window.taktloft.view.system.title) !== "Demo") throw new Error("demo only");
  const roles = scoreRoles(palette(PRESETS[name], mode), mode);
  await p.evaluate(async ([roles, view]) => {
    const t = window.taktloft;
    for (const id of ["palette","inspector","mixer"]) t.dock.api.getPanel(id)?.api.close();
    if (view !== "strip") document.getElementById("page-view").click();
    await new Promise(r => setTimeout(r, 800));
    const rgba = ([h, a]) => { const n = parseInt(h.slice(1), 16); return [((n>>16)&255)/255, ((n>>8)&255)/255, (n&255)/255, a]; };
    const v = t.view;
    v.renderer.theme = { name: v.renderer.theme.name, background: rgba([roles.background, 1]), roles: roles.roles.map(rgba) };
    const first = v.beatsWithNotes()[0];
    v.setCursor(v.cursorOn(v.columns.get(first.column), first.beat, first.note.string));
    v.setZoom({ strip: 1.05, page: 0.9, narrow: 0.88 }[view]);
    if (view === "strip") v.x = v.offsets[0] - 2;
    v.drawNow();
  }, [roles, view]);
  await p.waitForTimeout(1200);
  await p.evaluate(() => window.taktloft.view.drawNow());
  await p.waitForTimeout(200);
  const clip = await p.evaluate(() => { const r = document.querySelector('.tl-panel[data-panel="score"]').getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; });
  await p.screenshot({ path: `score/${name}-${mode}-${view}.png`, clip });
  console.log(name, mode, view, clip.width, clip.height);
  await p.close();
}
await b.close();
