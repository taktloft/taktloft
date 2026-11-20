// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Serves the mockups (icons inlined) and screenshots them.
//   node render.mjs OUT_DIR  [only=a,b]
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { chromium } from "../../../../ui/node_modules/playwright-core/index.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
// Lucide icons (ISC): `npm pack lucide-static@0.460.0`, unpack, and point LUCIDE at package/icons.
const icons = process.env.LUCIDE ?? path.join(here, "lucide/package/icons");
const custom = {
  metronome:
    '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 3h6l4 18H5z"/><path d="M12 16l5-9"/><path d="M7.5 16h9"/></svg>',
};
function icon(name) {
  if (custom[name]) return custom[name];
  return fs.readFileSync(path.join(icons, name + ".svg"), "utf8").replace(/<!--.*?-->\s*/s, "").replace(/\n\s*/g, " ");
}
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".otf": "font/otf" };
const server = http.createServer((req, res) => {
  const name = decodeURIComponent(new URL(req.url, "http://x").pathname);
  const file = name === "/Bravura.otf" ? path.join(here, "../../../../crates/layout/fonts/Bravura.otf") : name.startsWith("/screenshots/") ? path.join(here, "..", name) : path.join(here, name);
  if (!fs.existsSync(file) || fs.statSync(file).isDirectory()) return res.writeHead(404).end();
  let body = fs.readFileSync(file);
  if (file.endsWith(".html")) body = body.toString().replace(/<i data-i="([\w-]+)"><\/i>/g, (_, n) => `<i class="ic">${icon(n)}</i>`);
  res.writeHead(200, { "content-type": types[path.extname(file)] ?? "application/octet-stream" }).end(body);
});
await new Promise((r) => server.listen(8420, r));
if (process.argv[2] === "serve") {
  console.log("http://127.0.0.1:8420/");
} else {
  const out = process.argv[2];
  const only = process.argv[3]?.split(",");
  fs.mkdirSync(out, { recursive: true });
  const shots = JSON.parse(fs.readFileSync(path.join(here, "shots.json"), "utf8")).filter((s) => !only || only.some((o) => s.name.startsWith(o)));
  const browser = await chromium.launch({ executablePath: "/usr/bin/chromium" });
  for (const s of shots) {
    const page = await browser.newPage({ viewport: { width: s.width ?? 1440, height: s.height ?? 900 }, deviceScaleFactor: 2 });
    page.on("pageerror", (e) => console.error(s.name, e.message));
    await page.goto(`http://127.0.0.1:8420/${s.page}?${new URLSearchParams(s.query ?? {})}`);
    await page.waitForFunction(() => document.body.dataset.ready === "1");
    await page.waitForTimeout(150);
    await page.screenshot({ path: path.join(out, s.name + ".png") });
    console.log("wrote", s.name);
    await page.close();
  }
  await browser.close();
  server.close();
}
