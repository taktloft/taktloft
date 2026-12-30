// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Screenshots of the demo song for documentation (ADR 0004), at twice the pixel density.
// Needs `tools/devserver` running with the demo song (no file): corpus songs are private
// and must never appear in a screenshot that is committed or shared.
//
//   node scripts/screenshots.mjs OUTPUT_DIRECTORY [URL]

import { launchBrowser } from "./browser.mjs";

const out = process.argv[2];
const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

async function shot(name, { theme, column, zoom, width, height, panel }) {
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 2, colorScheme: theme });
  await page.goto(demoUrl(url));
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, {
    timeout: 30000,
  });
  const title = await page.evaluate(() => window.taktloft.view.system.title);
  if (title !== "Burn the Quiet") throw new Error("screenshots are taken of the demo song only");
  await page.evaluate(
    ([column, zoom]) => {
      const view = window.taktloft.view;
      view.setZoom(zoom);
      view.x = view.offsets[column] - 2;
      view.drawNow();
    },
    [column, zoom],
  );
  await page.waitForTimeout(300);
  // `panel`: only that panel (its group), e.g. the mixer at the bottom.
  const clip = panel
    ? await page.evaluate((id) => {
        const r = window.taktloft.dock.api.getPanel(id).group.element.getBoundingClientRect();
        return { x: r.x, y: r.y, width: r.width, height: r.height };
      }, panel)
    : undefined;
  await page.screenshot({ path: `${out}/${name}.png`, clip });
  await page.close();
}

await shot("demo-light", { theme: "light", column: 0, zoom: 1, width: 1280, height: 760 });
await shot("demo-dark", { theme: "dark", column: 0, zoom: 1.6, width: 1280, height: 520 });
// The bridge: guitar 2 plays 7/8 against everybody else's 4/4 (a meter region).
await shot("meter-region", { theme: "light", column: 52, zoom: 1, width: 1280, height: 520 });
// The default panel layout.
await shot("layout-light", { theme: "light", column: 0, zoom: 1, width: 1280, height: 800 });
await shot("layout-dark", { theme: "dark", column: 0, zoom: 1, width: 1280, height: 800 });
await shot("mixer-light", { theme: "light", column: 0, zoom: 1, width: 1280, height: 800, panel: "mixer" });
await shot("mixer-dark", { theme: "dark", column: 0, zoom: 1, width: 1280, height: 800, panel: "mixer" });
// The pictures in the repository's README (docs/images/): a wide window, the default layout.
await shot("readme-light", { theme: "light", column: 0, zoom: 1, width: 1600, height: 900 });
await shot("readme-dark", { theme: "dark", column: 0, zoom: 1, width: 1600, height: 900 });
await editBox();
await browser.close();

/** The picture of the Edit panel's Note tab in the handbook: with the box of all techniques. */
async function editBox() {
  const page = await browser.newPage({ viewport: { width: 1280, height: 940 }, deviceScaleFactor: 2, colorScheme: "light" });
  await page.goto(demoUrl(url));
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 30000 });
  const area = (selector) => page.locator(selector).boundingBox();
  await page.evaluate(() => {
    window.taktloft.dock.hide("overview");
    window.taktloft.dock.hide("mixer");
    window.taktloft.editorApi.goTo(0, 1);
  });
  await page.locator('.palette-group[data-group="effects"] [aria-haspopup]').click();
  await page.waitForTimeout(500);
  const [panel, box] = [await area(".inspector"), await area(".edit-popover")];
  const y = panel.y - 25;
  const lowest = await area('.note-tab details[data-section="note.lyrics"]');
  const bottom = Math.max(box.y + box.height, lowest.y + lowest.height) + 8;
  await page.screenshot({ path: `${out}/edit-note.png`, clip: { x: panel.x, y, width: box.x + box.width + 12 - panel.x, height: bottom - y } });
  await page.close();
}

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
