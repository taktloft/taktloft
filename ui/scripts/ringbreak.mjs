// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A ring break (#697): Shift+I on a beat toggles it, the inspector reads it, and undo takes it
// back. Needs `tools/devserver` with the demo song.
//
//   node scripts/ringbreak.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 950 } });
page.on("pageerror", (e) => console.log("page error:", e.message));
const demo = new URL(url);
demo.searchParams.set("demo", "");
await page.goto(demo.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const ringBreak = async () => (await page.evaluate(() => window.taktloft.editorApi.inspect())).beats.ringBreak;
const key = async (combo) => {
  await page.keyboard.press(combo);
  await settle();
};

// The cursor on the second beat with notes.
await page.evaluate(() => {
  const v = window.taktloft.view;
  const target = v.beatsWithNotes()[1];
  v.setCursor(v.cursorOn(v.columns.get(target.column), target.beat, target.note.string));
});
check("a beat starts without a ring break", (await ringBreak()) === false);
await key("Shift+I");
check("Shift+I sets it", (await ringBreak()) === true);
check("the Note tab names the tile", await page.waitForFunction(() => /Ring break/.test(document.querySelector('.palette-group[data-group="effects"] [data-hint]')?.getAttribute("aria-label")), null, { timeout: 4000 }).then(() => true, () => false));
await key("Shift+I");
check("Shift+I again removes it", (await ringBreak()) === false);
await key("Shift+I");
await key("Control+z");
check("undo takes it back in one step", (await ringBreak()) === false);
await key("Control+Shift+z");
check("redo brings it back", (await ringBreak()) === true);
// Plain I is still let ring, on the note, not the beat.
await key("i");
check("I toggles let ring and leaves the break alone", (await ringBreak()) === true);

const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} of ${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);
