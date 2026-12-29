// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The notes of the voices that aren't being written are grey (#792): measured in the pixels of
// the score. Needs `tools/devserver --demo`.
//
//   node scripts/voices.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
let failed = 0;
function check(name, ok, detail) {
  if (!ok) failed++;
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
page.on("pageerror", (e) => check(`page error: ${e.message}`, false));
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));

const BAR = 1;
const settled = () => page.evaluate(() => window.taktloft.view.settled());
const press = async (key) => {
  await page.locator("#score").press(key);
  await settled();
};

/** How much the darkest pixel at the first note of beat `index` of `voice` (from 0) of the first
 * or another staff differs from the page, 0 to 1, on its notation (`"standard"`) or its tab. */
const ink = (voice, index, kind, staff = 0) =>
  page.evaluate(
    ([bar, voice, index, kind, staff]) => {
      const view = window.taktloft.view;
      const column = view.columns.get(bar);
      const beats = column.beats.filter((b) => b.staff === staff && b.voice === voice);
      const beat = beats.sort((a, b) => a.x - b.x)[index];
      const note = column.notes[beat.firstNote];
      const at = kind === "tab" ? note.yTab : note.yStandard;
      const scale = view.scale * devicePixelRatio;
      const px = (x) => Math.round((view.columnX(bar) + x - view.x) * scale);
      const py = (y) => Math.round((view.columnY(bar) + y - view.y) * scale);
      const [x, y] = [px(beat.x - 0.5), py(at - 0.4)];
      const [w, h] = [px(beat.x + 0.5) - x, py(at + 0.4) - y];
      view.drawNow();
      const copy = new OffscreenCanvas(w, h);
      const context = copy.getContext("2d");
      context.drawImage(view.canvas, x, y, w, h, 0, 0, w, h);
      const { data } = context.getImageData(0, 0, w, h);
      const page = view.renderer.theme.background;
      let most = 0;
      for (let i = 0; i < data.length; i += 4) {
        const difference = [0, 1, 2].map((k) => Math.abs(data[i + k] / 255 - page[k]));
        most = Math.max(most, Math.min(...difference));
      }
      return most;
    },
    [BAR, voice, index, kind, staff],
  );
/** Black (as the ink), grey (halfway to the page) or something else. */
const shade = async (...beat) => {
  const value = await ink(...beat);
  return value > 0.75 ? "black" : value > 0.3 && value < 0.6 ? "grey" : value;
};
const both = async (voice, index) => [await shade(voice, index, "standard"), await shade(voice, index, "tab")];
const is = (shades, wanted) => shades.every((s) => s === wanted);

for (const mode of ["horizontal", "page"]) {
  await page.evaluate((m) => window.taktloft.app.actions.setViewMode(m), mode);
  await settled();
  await page.evaluate((bar) => window.taktloft.editorApi.goTo(0, bar), BAR);
  await settled();
  if (mode === "horizontal") {
    // Four notes in voice 2 on the highest string, where voice 1 has none.
    await press("Control+2");
    for (const fret of ["7", "5", "7", "5"]) {
      await press(fret);
      await press("ArrowRight");
    }
  } else await press("Control+2");
  let [first, second] = [await both(0, 3), await both(1, 3)];
  check(`${mode}: writing in voice 2, voice 1 is grey`, is(first, "grey"), first);
  if (mode === "horizontal") check(`${mode}: and voice 2 is black`, is(second, "black"), second);
  const other = await shade(0, 1, "tab", 1);
  check(`${mode}: another track keeps its colour`, other === "black", other);

  await press("Control+1");
  [first, second] = [await both(0, 3), await both(1, 3)];
  check(`${mode}: writing in voice 1, voice 1 is black`, is(first, "black"), first);
  check(`${mode}: and voice 2 is grey`, is(second, "grey"), second);
  if (mode === "horizontal") {
    await page.evaluate(() => window.taktloft.view.setPlayhead(1, 0));
    second = await both(1, 3);
    check("nothing is grey while the song plays", is(second, "black"), second);
    await page.evaluate(() => (window.taktloft.view.playhead = null));
  }
}

await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
