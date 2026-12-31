// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Free text (#138), free time and the feel's mark (#139), and strum length and position (#367): the
// field on the score, the Note tab's and the Bar tab's rows. Needs `tools/devserver --demo`.
//
//   node scripts/notation.mjs [URL] [--shots DIR]

import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shots = process.argv.includes("--shots") ? process.argv[process.argv.indexOf("--shots") + 1] : null;
if (shots) mkdirSync(shots, { recursive: true });
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const results = [];
function check(name, ok, detail) {
  results.push(ok);
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
page.on("pageerror", (e) => check(`page error: ${e.message}`, false));
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
const shot = async (name) => shots && (await page.waitForTimeout(250), await page.screenshot({ path: join(shots, `${name}.png`) }));

const FIELD = "#text-entry-input";
const settled = () => page.evaluate(() => window.taktloft.view.settled());
/** The texts of the first `n` bars as they are on the score: bar, beat of its voice, position. */
const texts = async () => {
  await settled();
  return page.evaluate(() => {
    const { view } = window.taktloft;
    return [0, 1, 2].flatMap((c) =>
      view.columns.get(c).texts.map((t) => {
        const beats = view.columns.get(c).beats.filter((b) => b.staff === t.staff && b.voice === 0);
        return [c, beats.findIndex((b) => b.id.join?.() === t.beat.join?.() && JSON.stringify(b.id, big) === JSON.stringify(t.beat, big))];
        function big(_, v) {
          return typeof v === "bigint" ? String(v) : v;
        }
      }),
    );
  });
};
const inspected = () => page.evaluate(() => window.taktloft.editorApi.inspect(true));
const isOpen = () => page.locator(".text-entry").isVisible();
const waitClosed = () => page.waitForSelector(".text-entry", { state: "hidden", timeout: 5000 });
const type = async (text) => {
  await page.waitForFunction((f) => document.activeElement === document.querySelector(f), FIELD);
  await page.waitForTimeout(100);
  await page.locator(FIELD).fill(text);
};

// ---- Typing on the score ---------------------------------------------------------------------------
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 1));
await page.locator("#score").focus();
await page.keyboard.press("Shift+X");
await type("with distortion");
await page.keyboard.press("Enter");
await waitClosed();
check("Enter keeps the text and leaves the field", JSON.stringify(await texts()) === "[[1,0]]", await texts());
check("the score has the keys again", await page.evaluate(() => document.activeElement?.id === "score"));

await page.keyboard.press("Shift+X");
await page.waitForFunction((f) => document.querySelector(f)?.value === "with distortion", FIELD);
await page.keyboard.press("Tab");
await page.waitForFunction((f) => document.querySelector(f)?.value === "", FIELD);
await type("with di");
const offers = page.locator('.text-entry [role="option"]');
check("a text of the song is offered, with how often it is used", (await offers.allInnerTexts()).join().replace(/\s+/g, " ") === "with distortion used 1×", await offers.allInnerTexts());
await shot("typing");
await page.keyboard.press("ArrowDown");
check("the arrow key puts it into the field", (await page.locator(FIELD).inputValue()) === "with distortion");
await page.keyboard.press("ArrowDown");
check("and once more brings back what was typed", (await page.locator(FIELD).inputValue()) === "with di");
await page.keyboard.press("Escape");
await waitClosed();
check("Escape writes nothing", (await texts()).length === 1, await texts());
check("Tab went to the next beat", (await inspected()).beats.text === "");

// The place: over the beat, not over the notes.
await page.keyboard.press("Shift+X");
await type("clean");
await page.keyboard.press("Shift+Tab");
await page.waitForFunction((f) => document.querySelector(f)?.value === "with distortion", FIELD);
await page.keyboard.press("Escape");
await waitClosed();
check("Shift+Tab keeps the text too and goes back", (await texts()).length === 2, await texts());
await shot("score");

const point = (n) =>
  page.evaluate((k) => {
    const { view } = window.taktloft;
    const text = view.columns.get(1).texts[k];
    const box = view.canvas.getBoundingClientRect();
    return [box.left + (view.offsets[1] + (text.x0 + text.x1) / 2 - view.x) * view.scale, box.top + (text.y - 0.4 - view.y) * view.scale];
  }, n);
await page.mouse.move(...(await point(1)));
check("the pointer shows that a text can be edited", (await page.evaluate(() => window.taktloft.view.canvas.style.cursor)) === "text");
// One click does nothing: the field stays closed, the cursor and the selection stay (#794).
await page.evaluate(() => window.taktloft.editorApi.selectBars(2, 2));
await settled();
const where = () => page.evaluate(() => [window.taktloft.view.cursor.column, window.taktloft.view.cursor.beat?.join(), window.taktloft.view.selection !== null]);
const stood = await where();
await page.mouse.click(...(await point(1)));
await page.waitForTimeout(500);
check("a click on a text doesn't open it", !(await isOpen()));
check("and moves nothing", JSON.stringify(await where()) === JSON.stringify(stood) && stood[2], [stood, await where()]);
await page.mouse.dblclick(...(await point(1)));
await page.waitForFunction((f) => document.querySelector(f)?.value === "clean", FIELD);
check("a double-click opens it", await isOpen());
const near = await page.evaluate((f) => {
  const { view } = window.taktloft;
  const text = view.columns.get(1).texts[1];
  const box = view.canvas.getBoundingClientRect();
  const field = document.querySelector(f).getBoundingClientRect();
  const x = box.left + (view.offsets[1] + text.x0 - view.x) * view.scale;
  const y = box.top + (text.y - view.y) * view.scale;
  return [field.left - x, field.top < y && field.bottom > y];
}, FIELD);
check("the field lies on the text", Math.abs(near[0]) < 12 && near[1], near);
await page.locator(FIELD).fill("");
await page.keyboard.press("Enter");
await waitClosed();
check("an empty field removes the text", (await texts()).length === 1, await texts());
await page.keyboard.press("Control+z");
await settled();
check("one undo brings it back", (await texts()).length === 2, await texts());

// In the page view too: the pointer finds the text, and the field lies on it.
await page.keyboard.press("v");
await page.waitForFunction(() => window.taktloft.view.isPage && window.taktloft.view.columns.get(1)?.texts.length === 2);
await page.keyboard.press("Shift+X");
await page.waitForFunction((f) => document.querySelector(f)?.value === "clean", FIELD);
const found = await page.evaluate((f) => {
  const { view } = window.taktloft;
  const box = view.canvas.getBoundingClientRect();
  const field = document.querySelector(f).getBoundingClientRect();
  const cursor = view.textAt(field.left + 14 - box.left, field.top + field.height / 2 - box.top);
  return cursor && [cursor.column, cursor.beat?.join()];
}, FIELD);
check("the page view has the field on the text", JSON.stringify(found) === JSON.stringify(await page.evaluate(() => [1, window.taktloft.view.cursor.beat?.join()])), found);
await page.keyboard.press("Escape");
await page.keyboard.press("v");
await page.waitForFunction(() => !window.taktloft.view.isPage && window.taktloft.view.columns.get(2));
await settled();

// A click elsewhere keeps what was typed, and the cursor goes where the click was.
await page.keyboard.press("Shift+X");
await type("dry");
const [, second] = [await point(0), await page.evaluate(() => {
  const { view } = window.taktloft;
  const beat = view.columns.get(2).beats.find((b) => b.staff === 0);
  const staff = view.system.staves[view.system.modelStaves[0].tab];
  const box = view.canvas.getBoundingClientRect();
  return [box.left + (view.offsets[2] + beat.x - view.x) * view.scale, box.top + (staff.top + 1 - view.y) * view.scale];
})];
await page.mouse.click(...second);
await waitClosed();
await settled();
const kept = await page.evaluate(async () => (await window.taktloft.view.transport.texts()).map((t) => t.text).sort());
check("a click elsewhere keeps the text", kept.includes("dry"), kept);
check("and the cursor is where the click was", (await page.evaluate(() => window.taktloft.view.cursor.column)) === 2);

// ---- The Note tab -------------------------------------------------------------------------------------
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 1));
await page.click('.edit-tabs [data-tab="note"]');
const fold = page.locator('[data-section="note.text"]');
await fold.waitFor();
check("the folded line shows the text", (await fold.locator(".edit-fold-value").innerText()).length > 0);
await fold.locator("summary").click();
await fold.locator(".beat-text").fill("swell");
await fold.locator(".beat-text").press("Enter");
check("the row writes the text", await poll(async () => (await inspected()).beats.text === "swell"));
await settled();
await poll(async () => (await fold.locator(".beat-text").inputValue()) === "swell");
// The page is never idle, as with a large song: the row must not wait for that.
const lag = await page.evaluate(async () => {
  let busy = true;
  const hog = () => {
    for (const end = performance.now() + 25; performance.now() < end; );
    if (busy) requestAnimationFrame(hog);
  };
  requestAnimationFrame(hog);
  await new Promise((resolve) => setTimeout(resolve, 400));
  const input = document.querySelector('[data-section="note.text"] .beat-text');
  const start = performance.now();
  window.taktloft.editorApi.goTo(0, 2);
  while (input.value === "swell" && performance.now() - start < 3000) await new Promise((resolve) => setTimeout(resolve, 5));
  busy = false;
  return performance.now() - start;
});
check("the row follows the cursor at once, also while the page is busy", lag < 400, lag);
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 1));
await settled();

const length = page.locator('[data-field="strum-length"]');
await page.locator('[data-section="note.strum"] > summary').click();
check("no strum, nothing to drag", await length.isDisabled());
await page.evaluate(() => window.taktloft.editorApi.selectBars(2, 2));
// A selection of whole bars brings the Bar tab.
await page.waitForSelector('.edit-tabs [data-tab="bar"][aria-selected="true"]');
await page.click('.edit-tabs [data-tab="note"]');
await page.evaluate(() => window.taktloft.editorApi.set({ beatEffects: { stroke: "brushDown" } }));
await poll(() => length.isEnabled());
const words = (field) => page.locator(`[data-field="${field}-value"]`).innerText();
check("a new strum starts on the beat", (await words("strum-early")) === "on the beat", await words("strum-early"));
check("a new strum is natural", (await words("strum-length")) === "natural", await words("strum-length"));
const strum = async () => (await page.evaluate(() => window.taktloft.editorApi.inspect())).beats.strum;
/** Drags a slider to a share of its width in several steps. */
async function drag(slider, to) {
  await slider.scrollIntoViewIfNeeded();
  const box = await slider.boundingBox();
  const now = await slider.evaluate((e) => (e.value - e.min) / (e.max - e.min));
  await page.mouse.move(box.x + 8 + now * (box.width - 16), box.y + box.height / 2);
  await page.mouse.down();
  for (const k of [0.3, 0.6, 1]) await page.mouse.move(box.x + 8 + (now + (to - now) * k) * (box.width - 16), box.y + box.height / 2);
}
const early = page.locator('[data-field="strum-early"]');
const apart = async () => (await early.boundingBox()).y - (await length.boundingBox()).y;
const apartNatural = await apart();
await drag(length, 1.1);
check("the value follows the drag", (await words("strum-length")).startsWith("1/4 ·"), await words("strum-length"));
check("which changes nothing yet", (await strum()).length === null, await strum());
await page.mouse.up();
check("letting go sets the length of all selected strums", await poll(async () => (await strum()).length === 960), await strum());
await drag(early, -0.1);
// The panel hears of the first slider's change while the second one is held.
await page.evaluate(() => window.taktloft.editorApi.set({ beatEffects: { strumLength: 480 } }));
await poll(async () => (await words("strum-length")).startsWith("1/8 ·"));
check("a slider stays in the hand while the panel is refreshed", (await words("strum-early")).startsWith("100"), await words("strum-early"));
check("and the button for a natural length doesn't push it away", Math.abs((await apart()) - apartNatural) < 1, [apartNatural, await apart()]);
await page.mouse.up();
check("to the left the strum is earlier, until the last string sounds on the beat", await poll(async () => (await strum()).early === 1000), await strum());
await shot("strum");
await page.locator("#score").focus();
await page.keyboard.press("Control+z");
await settled();
check("a drag is one step to undo", JSON.stringify(await strum()) === '{"length":480,"early":0}', await strum());
await page.locator('[data-field="strum-natural"]').click();
check("the length can be natural again", await poll(async () => (await strum()).length === null), await strum());
// The panel shows an undo a moment later.
await poll(async () => (await words("strum-early")) === "on the beat");
await early.focus();
await page.keyboard.press("ArrowLeft");
check("the left arrow key makes it earlier", await poll(async () => (await strum()).early === 10), await strum());

// A double-click resets its own slider, as one step (#796).
await page.evaluate(() => window.taktloft.editorApi.set({ beatEffects: { strumLength: 480, strumEarly: 500 } }));
await poll(async () => (await strum()).early === 500 && (await words("strum-early")).startsWith("50"));
/** The middle of a slider's thumb, or a place beside it. */
const thumb = async (slider, beside = 0) => {
  await slider.scrollIntoViewIfNeeded();
  const box = await slider.boundingBox();
  const now = await slider.evaluate((e) => (e.value - e.min) / (e.max - e.min));
  return [box.x + 8 + (now + beside) * (box.width - 16), box.y + box.height / 2];
};
await page.mouse.dblclick(...(await thumb(early, -0.2)));
check("a double-click puts the strum on the beat", await poll(async () => JSON.stringify(await strum()) === '{"length":480,"early":0}'), await strum());
await page.waitForTimeout(500);
check("and it stays there", (await strum()).early === 0 && (await words("strum-early")) === "on the beat", await strum());
await page.locator("#score").focus();
await page.keyboard.press("Control+z");
await settled();
check("one undo takes it back", JSON.stringify(await strum()) === '{"length":480,"early":500}', await strum());
await page.mouse.dblclick(...(await thumb(length)));
check("a double-click makes the length natural", await poll(async () => JSON.stringify(await strum()) === '{"length":null,"early":500}'), await strum());
await page.waitForSelector('[data-field="strum-natural"]:disabled');
// One click still sets a value, also when the cursor goes on at once.
await page.mouse.click(...(await thumb(early, 0.3)));
const [x, y] = await page.evaluate(() => {
  const box = window.taktloft.view.canvas.getBoundingClientRect();
  return [box.left + box.width - 30, box.top + box.height - 30];
});
await page.mouse.click(x, y);
await settled();
await page.evaluate(() => window.taktloft.editorApi.selectBars(2, 2));
const once = (await strum()).early;
check("a click sets the value of the strums that were selected", once > 100 && once < 300, once);

// ---- The Bar tab ---------------------------------------------------------------------------------------
// The Note tab comes by itself when the cursor leaves the selected bars.
await page.waitForSelector('.edit-tabs [data-tab="bar"][aria-selected="true"]');
await page.click('.edit-tabs [data-tab="song"]');
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 1));
await page.waitForSelector('.edit-tabs [data-tab="note"][aria-selected="true"]');
await page.click('.edit-tabs [data-tab="bar"]');
await page.click('.staff-tile[data-field="time"]');
const beats = page.locator(".edit-time input");
await beats.waitFor();
const cut = await beats.evaluate((e) => e.clientWidth - 40);
check("the time signature's number has room", cut >= 0, cut);
await page.getByLabel("Free time (no meter)").check();
await page.keyboard.press("Escape");
await page.getByLabel("Triplet feel").selectOption("triplet8th");
await page.locator('[data-field="feel-mark"]').waitFor();
const both = async () => ((b) => b.freeTime && b.tripletFeel === "triplet8th")((await inspected()).bar);
check("free time and the feel are set", await poll(both), (await inspected()).bar);
await page.locator('[data-section="bar.text"] > summary').click();
const field = page.getByLabel("Text on beat 1");
check("the text on beat 1 is there", (await field.inputValue()) === "swell");
await field.fill("rubato");
await field.press("Enter");
check("and can be written", await poll(async () => (await inspected()).bar.text === "rubato"));
await page.locator('[data-field="feel-mark"]').scrollIntoViewIfNeeded();
await shot("bar");

const failed = results.filter((ok) => !ok).length;
console.log(`${results.length - failed} of ${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);
