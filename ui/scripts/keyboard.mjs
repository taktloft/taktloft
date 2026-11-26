// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Keyboard layouts (plan §5.5, complaint 7; ADR 0004): sends the key events that German
// QWERTZ, French AZERTY and Russian layouts produce, through Chromium's input pipeline, and
// checks what the score does. Needs `tools/devserver` with the demo song.
//
//   node scripts/keyboard.mjs [URL]
//
// Key events are what the layout produces: `key` is the character, `code` the physical key
// (named after its US QWERTY position). E.g. the key labelled Z on QWERTZ is `code` KeyY.

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
const cdp = await page.context().newCDPSession(page);

const ALT = 1;
const CTRL = 2;
const SHIFT = 8;

/** One key press as a layout produces it. */
async function press(key, code, modifiers = 0, keyCode = 0) {
  const base = { key, code, modifiers, windowsVirtualKeyCode: keyCode };
  await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", ...base });
  await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  // Let the edit (if any) reach the engine and come back.
  await page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
}

const state = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const found = v.cursorBeat();
    let fret = null;
    if (found) {
      for (let k = 0; k < found.beat.noteCount; k++) {
        const note = found.column.notes[found.beat.firstNote + k];
        if (note.string === v.cursor.string) fret = note.fret;
      }
    }
    return { fret, zoom: v.zoom, canUndo: v.canUndo, voice: v.cursor?.voice ?? null, dirty: v.dirty };
  });

// Click the first note of the first guitar's tab staff.
const target = await page.evaluate(() => {
  const v = window.taktloft.view;
  const system = v.system;
  const tab = system.staves[system.modelStaves[0].tab];
  const column = v.columns.get(0);
  const beat = column.beats.find((b) => b.staff === 0 && b.noteCount > 0);
  const note = column.notes[beat.firstNote];
  const line = tab.lines - 1 - note.string;
  return {
    x: (v.offsets[0] + beat.x - v.x) * v.scale,
    y: (tab.top + line * tab.lineSpacing - v.y) * v.scale,
    fret: note.fret,
  };
});
const box = await page.locator("#score").boundingBox();
await page.mouse.click(box.x + target.x, box.y + target.y);

const results = [];
async function check(name, action, expect) {
  await action();
  const now = await state();
  const ok = Object.entries(expect).every(([k, v]) => (typeof v === "function" ? v(now[k]) : now[k] === v));
  results.push({ name, ok, now });
}

const original = target.fret;
const zoom = (await state()).zoom;
await check("cursor on a note", async () => {}, { fret: original });
await check("digit 7 (top row)", () => press("7", "Digit7", 0, 55), { fret: 7 });
await check("1 then 2 quickly = 12", async () => {
  await press("1", "Digit1", 0, 49);
  await press("2", "Digit2", 0, 50);
}, { fret: 12 });
await check("QWERTZ Ctrl+Z (physical KeyY) undoes 12 → 1", () => press("z", "KeyY", CTRL, 90), { fret: 1 });
await check("QWERTZ Ctrl+Z again → 7", () => press("z", "KeyY", CTRL, 90), { fret: 7 });
await check("QWERTZ Ctrl+Y (physical KeyZ) redoes → 1", () => press("y", "KeyZ", CTRL, 89), { fret: 1 });
await check("QWERTZ Ctrl+Shift+Z redoes → 12", () => press("Z", "KeyY", CTRL | SHIFT, 90), { fret: 12 });
await check("QWERTZ AltGr+Q (@, Ctrl+Alt on Windows) does nothing", () => press("@", "KeyQ", CTRL | ALT, 81), {
  fret: 12,
});
await check("QWERTZ AltGr+7 ({) enters no 7", () => press("{", "Digit7", CTRL | ALT, 55), { fret: 12 });
await check("QWERTZ AltGr+Z is not undo", () => press("z", "KeyY", CTRL | ALT, 90), { fret: 12 });
await check("QWERTZ Shift+7 (/) enters nothing", () => press("/", "Digit7", SHIFT, 55), { fret: 12 });
await check("QWERTZ Ctrl++ (own + key) zooms in", () => press("+", "BracketRight", CTRL, 187), {
  zoom: (z) => z > zoom,
});
await check("QWERTZ Ctrl+- (physical Slash) zooms out", () => press("-", "Slash", CTRL, 189), {
  zoom: (z) => Math.abs(z - zoom) < 1e-6,
});
await check("AZERTY Shift+& gives 1 → digit 1", () => press("1", "Digit1", SHIFT, 49), { fret: 1 });
await check("AZERTY & (no Shift) enters nothing", async () => {
  await page.waitForTimeout(700); // past the two-digit window
  await press("&", "Digit1", 0, 49);
}, { fret: 1 });
await check("AZERTY Ctrl+Z (physical KeyW) undoes → 12", () => press("z", "KeyW", CTRL, 90), { fret: 12 });
await check("Russian Ctrl+Я (physical KeyZ) undoes → 1", () => press("я", "KeyZ", CTRL, 90), { fret: 1 });
await check("Numpad 5 enters 5", async () => {
  await page.waitForTimeout(700);
  await press("5", "Numpad5", 0, 101);
}, { fret: 5 });

// Editing keys (editor core): voices on Ctrl+1..4 by the physical key, rests, dots, ties.
await check("Ctrl+2 edits voice 2", () => press("2", "Digit2", CTRL, 50), { voice: 1 });
await check("AZERTY Ctrl+& (physical Digit1) edits voice 1", () => press("&", "Digit1", CTRL, 49), { voice: 0 });
await check("QWERTZ + (its own key) lengthens without touching the fret", () => press("+", "BracketRight", 0, 187), { fret: 5 });
await check(". dots the beat", () => press(".", "Period", 0, 190), { fret: 5 });
await check("T ties (a note on this string already: toggles the tie)", () => press("t", "KeyT", 0, 84), { fret: 5 });
await check("R makes the beat a rest", () => press("r", "KeyR", 0, 82), { fret: null });
await check("Ctrl+Z brings the note back", () => press("z", "KeyZ", CTRL, 90), { fret: 5 });

// Ctrl+O: the browser's file chooser stands in for the open dialog.
let choosers = 0;
page.on("filechooser", () => choosers++);
async function opens(name, key, code) {
  const before = choosers;
  await press(key, code, CTRL, 79);
  // The chooser opens a moment later, longer on a busy machine.
  for (let k = 0; k < 100 && choosers === before; k++) await page.waitForTimeout(100);
  await page.waitForTimeout(300);
  results.push({ name, ok: choosers === before + 1, now: { choosers } });
}
// The panels reload their data after an edit; give that a moment before the next dialog.
await page.waitForTimeout(1000);
await opens("Ctrl+O shows the open dialog", "o", "KeyO");
await opens("Russian Ctrl+Щ (physical KeyO) shows the open dialog", "щ", "KeyO");

let failed = 0;
for (const r of results) {
  if (!r.ok) failed++;
  console.log(`${r.ok ? "ok  " : "FAIL"} ${r.name}${r.ok ? "" : ` (${JSON.stringify(r.now)})`}`);
}
console.log(`${results.length - failed} of ${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
