// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the score marks as probably wrong (#203) in a real browser: a bar that is too short or
// too full has a red bar line, a note the instrument can't play is red; each can be switched
// off in the settings, at once and after a reload, in every song.
//
//   node scripts/checks.mjs [URL]
//
// Needs `tools/devserver`; opens docs/testing/m06/files/notation-checks.tlft.

import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { fileChoosers, launchBrowser } from "./browser.mjs";

const files = join(dirname(fileURLToPath(import.meta.url)), "../../docs/testing/m06/files");
const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1500, height: 950 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
const choosers = fileChoosers(page);

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

/** Notes for every column the view draws whether it has something in the colour of a mark (the
 * items go to the GPU and aren't kept). */
const watch = () =>
  page.evaluate(() => {
    const ERROR = 9;
    const red = (bytes, count, size, at) => {
      for (let i = 0; i < count; i++) if (bytes[i * size + at] === ERROR) return true;
      return false;
    };
    const { renderer } = window.taktloft.view;
    const drawn = (window.drawn = new Map());
    const { setColumn } = renderer;
    renderer.setColumn = function (index, glyphs, glyphCount, quads, quadCount, ...rest) {
      drawn.set(index, { notes: red(glyphs, glyphCount, 16, 14), line: red(quads, quadCount, 24, 20) });
      return setColumn.call(this, index, glyphs, glyphCount, quads, quadCount, ...rest);
    };
  });
/** The bars (from 1) with a red bar line | with red notes. */
const marked = () =>
  page.evaluate(() => {
    const bars = [...window.taktloft.view.columns.keys()].sort((a, b) => a - b);
    const those = (what) => bars.filter((i) => window.drawn.get(i)?.[what]).map((i) => i + 1);
    return `${those("line").join()}|${those("notes").join()}`;
  });
async function shows(name, want) {
  let now;
  for (let i = 0; i < 50; i++) {
    now = await marked();
    if (now === want) break;
    await page.waitForTimeout(100);
  }
  check(name, now === want, now);
}
async function open() {
  await page.goto(url);
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
  await watch();
  const chooser = choosers.next();
  await page.keyboard.press("Control+o");
  await (await chooser).setFiles(join(files, "notation-checks.tlft"));
  await page.waitForFunction(() => window.taktloft.view.system?.tracks.map((t) => t.name).join() === "Guitar,Violin", null, { timeout: 15000 });
}

await open();
await shows("the short bar, the full bar and the notes out of range are red, the pickup isn't", "3,4|5");

// Too full: a fifth quarter note in bar 2.
await page.evaluate(async () => {
  const { view, app } = window.taktloft;
  view.placeCursor(1, view.columns.get(1).beats[0].id);
  app.actions.focusScore();
});
await page.keyboard.press("Insert");
await shows("a beat too many makes its bar red", "2,3,4|5");
await page.keyboard.press("Control+z");
await shows("undone, it isn't", "3,4|5");

await page.keyboard.press("Control+Comma");
await page.waitForSelector(".settings");
await page.click('.settings .style-nav button:has-text("Notation")');
const box = (id) => `#setting-${id}`;
check("both are on", (await page.isChecked(box("checkBars"))) && (await page.isChecked(box("checkNotes"))));
await page.uncheck(box("checkBars"));
await shows("without the check of the bars, only the notes are red", "|5");
await page.uncheck(box("checkNotes"));
await shows("without both, nothing is", "|");
await page.check(box("checkBars"));
await shows("on again, the bars are red again", "3,4|");

await open();
await shows("the choice is kept", "3,4|");

check("no errors", errors.length === 0, errors);
await browser.close();
const failed = results.filter((r) => !r.ok);
console.log(failed.length ? `\n${failed.length} of ${results.length} checks failed` : `\nall ${results.length} checks passed`);
process.exit(failed.length ? 1 : 0);
