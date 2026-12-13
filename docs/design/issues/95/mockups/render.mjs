// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Renders the mockups of issue 95 to ../option-N[-page][-scrolled][-dark].png at twice the pixel
// density, and copies the unmarked screenshots to ../current*.png. The raw screenshots in ../raw
// are of the demo song only (made with a devserver without a file).
//   node render.mjs
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { chromium } from "../../../../../ui/node_modules/playwright-core/index.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const root = path.join(here, "..");
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png" };
const server = http.createServer((req, res) => {
  const file = path.join(root, decodeURIComponent(new URL(req.url, "http://x").pathname));
  const resolved = path.resolve(file);
  if (!resolved.startsWith(root) || !fs.existsSync(resolved) || fs.statSync(resolved).isDirectory()) return res.writeHead(404).end();
  res.writeHead(200, { "content-type": types[path.extname(resolved)] ?? "application/octet-stream" }).end(fs.readFileSync(resolved));
});
await new Promise((r) => server.listen(8431, r));
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium" });
// REUSE-IgnoreStart
const license = "SPDX-FileCopyrightText: 2026 Andreas Strasser\nSPDX-License-Identifier: GPL-3.0-or-later\n";
// REUSE-IgnoreEnd
for (const opt of [1, 2, 3]) {
  for (const mode of ["screen", "page"]) {
    for (const state of ["top", "scrolled"]) {
      for (const theme of ["light", "dark"]) {
        const page = await browser.newPage({ viewport: { width: 1280, height: 721 }, deviceScaleFactor: 2 });
        await page.goto(`http://127.0.0.1:8431/mockups/option-${opt}.html?mode=${mode}&state=${state}&theme=${theme}`);
        await page.waitForFunction(() => document.querySelector("#stage > img")?.complete, null, { timeout: 10000 });
        await page.waitForTimeout(300);
        const name = `option-${opt}${mode === "page" ? "-page" : ""}${state === "scrolled" ? "-scrolled" : ""}${theme === "dark" ? "-dark" : ""}.png`;
        await page.locator("#stage").screenshot({ path: path.join(root, name) });
        fs.writeFileSync(path.join(root, name + ".license"), license);
        await page.close();
      }
    }
  }
}
for (const mode of ["screen", "page"]) {
  for (const state of ["top", "scrolled"]) {
    for (const theme of ["light", "dark"]) {
      const name = `current${mode === "page" ? "-page" : ""}${state === "scrolled" ? "-scrolled" : ""}${theme === "dark" ? "-dark" : ""}.png`;
      fs.copyFileSync(path.join(root, "raw", `${mode}-${state}-${theme}.png`), path.join(root, name));
      fs.writeFileSync(path.join(root, name + ".license"), license);
    }
  }
}
await browser.close();
server.close();
