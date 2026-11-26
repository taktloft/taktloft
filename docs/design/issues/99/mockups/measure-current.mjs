// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #99: measures the current inspector with the demo song and takes the screenshots
// `current-*.png` (whole window, and the inspector's full length). The window shots are also
// the background the mockups are composed onto. Needs `tools/devserver` with the demo song
// (no file): corpus songs are private and never appear in a screenshot.
//
//   node measure-current.mjs OUT_DIR [URL]

import { chromium } from "../../../../../ui/node_modules/playwright-core/index.mjs";

const out = process.argv[2];
const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const W = 1440;
const H = 900;

async function open(theme) {
  const page = await browser.newPage({ viewport: { width: W, height: H }, deviceScaleFactor: 2, colorScheme: theme });
  await page.goto(url);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  const title = await page.evaluate(() => window.taktloft.view.system.title);
  if (title !== "Demo") throw new Error("screenshots are taken of the demo song only");
  return page;
}

const settle = (page) => page.evaluate(() => window.taktloft.view.settled());

async function cursorOnNote(page) {
  // The third beat of the first bar, lowest string. Set twice: focusing the score and the
  // first inspection can move the cursor while the page is still starting.
  const place = () =>
    page.evaluate(() => {
      const v = window.taktloft.view;
      document.getElementById("score").focus();
      const target = v.beatsWithNotes()[2];
      v.setCursor(v.cursorOn(v.columns.get(target.column), target.beat, target.note.string));
      v.drawNow();
    });
  await place();
  await settle(page);
  await page.waitForSelector('.inspector-section[data-section="selection.notes"] select', { timeout: 5000 });
  await page.waitForTimeout(1000);
  await place();
  await settle(page);
  await page.waitForTimeout(800);
}

/** Sections, controls, scroll lengths and where typical settings sit (px from the top). */
async function measure(page) {
  return page.evaluate(() => {
    const panel = document.querySelector(".inspector");
    const top = panel.getBoundingClientRect().top - panel.scrollTop;
    const CONTROLS = "input, select, button, textarea, [role=slider]";
    const y = (el) => (el ? Math.round(el.getBoundingClientRect().top - top) : null);
    // An exact label first ("Time signature" of the bar, not "Time signature of the new bars").
    const labels = [...panel.querySelectorAll("label, span, p, summary, dt, legend")];
    const label = (text) =>
      labels.find((e) => e.textContent.trim() === text) ?? labels.find((e) => e.textContent.trim().startsWith(text));
    const sections = [...panel.querySelectorAll(".inspector-section")].map((s) => ({
      id: s.dataset.section,
      open: s.open,
      y: y(s),
      height: Math.round(s.getBoundingClientRect().height),
      controls: s.querySelectorAll(CONTROLS).length,
    }));
    // Tab presses from the top of the panel: section headings and controls in document order.
    const focusables = [...panel.querySelectorAll(`summary, ${CONTROLS}`)].filter((e) => !e.disabled && e.offsetParent);
    const tabs = (el) => (el ? focusables.indexOf(el) + 1 : null);
    const tsSelect = label("Time signature")?.closest(".edit-row")?.querySelector("input, select");
    return {
      tabPresses: {
        timeSignature: tabs(tsSelect),
        bend: tabs(panel.querySelector('select[data-field="bend"]')),
        tuning: tabs(panel.querySelector('[data-section="track.tuning"] button')),
        tuplet: tabs(label("Tuplet")?.closest(".edit-row")?.querySelector("select")),
      },
      visibleHeight: panel.clientHeight,
      contentHeight: panel.scrollHeight,
      width: panel.clientWidth,
      sections: sections.length,
      controls: panel.querySelectorAll(CONTROLS).length,
      perSection: sections,
      at: {
        timeSignature: y(label("Time signature")),
        bend: y(panel.querySelector('select[data-field="bend"]')),
        tuning: y(panel.querySelector('[data-section="track.tuning"]')),
        tuplet: y(label("Tuplet")),
        tempo: y(label("Tempo")),
        palmMute: y(label("Palm mute")),
        sound: y(panel.querySelector('[data-section="track.sound"]')),
      },
    };
  });
}

for (const theme of ["light", "dark"]) {
  const page = await open(theme);
  await cursorOnNote(page);
  await page.evaluate(() => window.taktloft.view.drawNow());
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${out}/current-window-${theme}.png` });
  if (theme === "light") {
    console.log(JSON.stringify(await measure(page), null, 1));
    // The inspector's whole length: lift the scroll box and make the window tall enough.
    const full = await page.evaluate(() => document.querySelector(".inspector").scrollHeight);
    const y0 = await page.evaluate(() => document.querySelector(".inspector").getBoundingClientRect().y);
    await page.setViewportSize({ width: W, height: Math.ceil(y0 + full + 40) });
    await page.waitForTimeout(600);
    const box = await page.evaluate(() => {
      const r = document.querySelector(".inspector").getBoundingClientRect();
      return { x: r.x, y: r.y, width: r.width, height: Math.min(r.height, document.querySelector(".inspector").scrollHeight) };
    });
    await page.screenshot({ path: `${out}/current-inspector-full.png`, clip: box });
  }
  await page.close();
}

// A selection over several beats: the same sections, values shown as "mixed".
{
  const page = await open("light");
  await cursorOnNote(page);
  for (let i = 0; i < 3; i++) await page.keyboard.press("Shift+ArrowRight");
  await settle(page);
  await page.waitForTimeout(800);
  const s = await measure(page);
  console.log("selection:", JSON.stringify({ sections: s.sections, controls: s.controls, contentHeight: s.contentHeight }));
  await page.close();
}

await browser.close();
