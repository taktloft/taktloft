// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Keyboard layouts (plan §5.5, complaint 7; ADR 0004): sends the key events that German
// QWERTZ, French AZERTY and Russian layouts produce, through Chromium's input pipeline, and
// checks what the score does. Needs `tools/devserver` with the demo song. Also: + and - for
// the note value (#114), the Alt keys that move and transpose notes, never from AltGr (#115),
// the browser keys and context menu the app blocks (#101), typing on the clicked string
// of an empty bar in a new song (#306), the ghost rest at the end slot that Enter adds (#333),
// Ctrl+Shift+↑/↓ moving a note between the staves of a grand staff (#142), and Ctrl+←/→ and
// Ctrl+Shift+←/→ by bar: the first beat of the bar first, bar-wise selecting (#466).
//
//   node scripts/keyboard.mjs [URL]
//
// Key events are what the layout produces: `key` is the character, `code` the physical key
// (named after its US QWERTY position). E.g. the key labelled Z on QWERTZ is `code` KeyY.

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
const cdp = await page.context().newCDPSession(page);
// #333: a song in front always has a cursor, so the Note tab has a beat to show.
const startCursor = await page.evaluate(() => window.taktloft.view.cursor !== null);

const ALT = 1;
const CTRL = 2;
const SHIFT = 8;

/** One key press as a layout produces it. `at` (seconds since the epoch) is the key event's
 * time stamp; without it the browser stamps the event when it gets it. */
async function press(key, code, modifiers = 0, keyCode = 0, at = undefined) {
  const base = { key, code, modifiers, windowsVirtualKeyCode: keyCode };
  if (at !== undefined) base.timestamp = at;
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
    return { fret, zoom: v.zoom, canUndo: v.canUndo, voice: v.cursor?.voice ?? null, dirty: v.dirty, string: v.cursor?.string ?? null };
  }).then(async (now) => ({
    ...now,
    value: (await page.evaluate(() => window.taktloft.editorApi.inspect(true)))?.beats?.duration?.value ?? null,
  }));

const VALUES = ["long", "doubleWhole", "whole", "half", "quarter", "eighth", "sixteenth", "thirtySecond", "sixtyFourth"];
const rank = (value) => VALUES.indexOf(value);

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
results.push({ name: "the song in front has a cursor before any click", ok: startCursor, now: { startCursor } });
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
// Two digits make one fret when their key events are less than DIGIT_WINDOW_MS (600 ms) apart.
// The events carry their own time stamps, 50 ms apart: each press waits for the engine, so on
// a busy machine the real gap between two sends can be longer than the window (#429).
await check("1 then 2 quickly = 12", async () => {
  const at = Date.now() / 1000;
  await press("1", "Digit1", 0, 49, at);
  await press("2", "Digit2", 0, 50, at + 0.05);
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
// #114: + makes the note value shorter and - longer, as in Guitar Pro, on every + and - key.
const value = (await state()).value;
await check("QWERTZ + (its own key) shortens without touching the fret", () => press("+", "BracketRight", 0, 187), {
  fret: 5,
  value: (v) => rank(v) === rank(value) + 1,
});
await check("QWERTZ - (physical Slash) lengthens again", () => press("-", "Slash", 0, 189), { fret: 5, value });
await check("Numpad + shortens", () => press("+", "NumpadAdd", 0, 107), { value: (v) => rank(v) === rank(value) + 1 });
await check("Numpad - lengthens", () => press("-", "NumpadSubtract", 0, 109), { value });
await check("US Shift+= (+) shortens", () => press("+", "Equal", SHIFT, 187), { value: (v) => rank(v) === rank(value) + 1 });
await check("US - lengthens", () => press("-", "Minus", 0, 189), { fret: 5, value });
await check(". dots the beat", () => press(".", "Period", 0, 190), { fret: 5 });
await check("T ties (a note on this string already: toggles the tie)", () => press("t", "KeyT", 0, 84), { fret: 5 });
await check("R makes the beat a rest", () => press("r", "KeyR", 0, 82), { fret: null });
await check("Ctrl+Z brings the note back", () => press("z", "KeyZ", CTRL, 90), { fret: 5 });

// #115: Alt+↑/↓ move the note to the next string at the same pitch, Alt+Shift+↑/↓ transpose by
// a semitone, Alt+Shift+Page Up/Down by an octave. The cursor's note is fret 5 on the low E,
// with notes on the A and D strings above it in the same beat.
const ARROW_UP = ["ArrowUp", "ArrowUp", 38];
const ARROW_DOWN = ["ArrowDown", "ArrowDown", 40];
const PAGE_UP = ["PageUp", "PageUp", 33];
const PAGE_DOWN = ["PageDown", "PageDown", 34];
const withKeys = (key, modifiers) => () => press(key[0], key[1], modifiers, key[2]);
await check("Alt+Shift+↑ transposes a semitone up", withKeys(ARROW_UP, ALT | SHIFT), { fret: 6, string: 0 });
await check("Alt+Shift+Page Up transposes an octave up", withKeys(PAGE_UP, ALT | SHIFT), { fret: 18, string: 0 });
await check("Alt+Shift+Page Down transposes an octave down", withKeys(PAGE_DOWN, ALT | SHIFT), { fret: 6, string: 0 });
await check("Alt+Shift+↓ transposes a semitone down", withKeys(ARROW_DOWN, ALT | SHIFT), { fret: 5, string: 0 });
await check("Alt+↑ onto the taken A string is refused", withKeys(ARROW_UP, ALT), { fret: 5, string: 0 });
await check("Alt+↓ below the lowest string is refused", withKeys(ARROW_DOWN, ALT), { fret: 5, string: 0 });
await check("AltGr+↑ (Ctrl+Alt on Windows) does nothing", withKeys(ARROW_UP, CTRL | ALT), { fret: 5, string: 0 });
await check("AltGr+Shift+Page Up does nothing", withKeys(PAGE_UP, CTRL | ALT | SHIFT), { fret: 5, string: 0 });
await check("↑ goes to the A string's note", withKeys(ARROW_UP, 0), { fret: 2, string: 1 });
await check("Delete frees the A string", () => press("Delete", "Delete", 0, 46), { fret: null, string: 1 });
await check("↓ back to the low E", withKeys(ARROW_DOWN, 0), { fret: 5, string: 0 });
await check("Alt+↑ moves it to the open A string, the cursor along", withKeys(ARROW_UP, ALT), { fret: 0, string: 1 });
await check("Alt+↓ moves it back to fret 5", withKeys(ARROW_DOWN, ALT), { fret: 5, string: 0 });
await check("Ctrl+Z undoes the move, the cursor on the note", () => press("z", "KeyZ", CTRL, 90), { fret: 0, string: 1 });
await check("Ctrl+Z undoes the other move", () => press("z", "KeyZ", CTRL, 90), { fret: 5, string: 0 });

// #101: the browser keys and the page's context menu are blocked (preventDefault in a capture
// listener), the app's own shortcuts are not, and text fields keep their menu.
const blocked = await page.evaluate(() => {
  const key = (init) => {
    const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
    document.body.dispatchEvent(event);
    return event.defaultPrevented;
  };
  const menu = (target) => {
    const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2 });
    target.dispatchEvent(event);
    return event.defaultPrevented;
  };
  const input = document.createElement("input");
  document.body.append(input);
  const inField = menu(input);
  input.remove();
  return {
    f5: key({ key: "F5", code: "F5" }),
    ctrlR: key({ key: "r", code: "KeyR", ctrlKey: true }),
    ctrlShiftR: key({ key: "R", code: "KeyR", ctrlKey: true, shiftKey: true }),
    ctrlP: key({ key: "p", code: "KeyP", ctrlKey: true }),
    ctrlF: key({ key: "f", code: "KeyF", ctrlKey: true }),
    ctrlU: key({ key: "u", code: "KeyU", ctrlKey: true }),
    altLeft: key({ key: "ArrowLeft", code: "ArrowLeft", altKey: true }),
    altGrF: key({ key: "f", code: "KeyF", ctrlKey: true, altKey: true }),
    plainR: key({ key: "r", code: "KeyR" }),
    altUp: key({ key: "ArrowUp", code: "ArrowUp", altKey: true }),
    score: menu(document.getElementById("score")),
    inField,
  };
});
results.push({
  name: "browser keys blocked (F5, Ctrl+R, Ctrl+Shift+R, Ctrl+P, Ctrl+F, Ctrl+U, Alt+←)",
  ok: blocked.f5 && blocked.ctrlR && blocked.ctrlShiftR && blocked.ctrlP && blocked.ctrlF && blocked.ctrlU && blocked.altLeft,
  now: blocked,
});
// Ctrl+P is Taktloft's own print window instead (#151).
const printing = page.locator("dialog.export-window");
const printOpens = await printing.waitFor({ state: "visible", timeout: 5000 }).then(() => true, () => false);
results.push({ name: "Ctrl+P opens Print and export instead", ok: printOpens });
await page.keyboard.press("Escape");
await printing.waitFor({ state: "detached", timeout: 5000 }).catch(() => undefined);
results.push({ name: "AltGr+F (types a character) is not blocked", ok: !blocked.altGrF, now: blocked });
results.push({ name: "the score has no browser context menu", ok: blocked.score, now: blocked });
results.push({ name: "a text field keeps its context menu", ok: !blocked.inField, now: blocked });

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

// #466: Ctrl+←/→ by bar (first beat of the bar first), Ctrl+Shift+←/→ select bar-wise.
const LEFT = [37, "ArrowLeft"];
const RIGHT = [39, "ArrowRight"];
const barKey = (arrow, modifiers) => press(arrow[1], arrow[1], modifiers, arrow[0]);
/** Puts the cursor (no selection) on beat `index` of `voice` (0-based) of `staff` in bar `column`; null: its end slot. */
const putCursor = (staff, column, index, voice = 0) =>
  page.evaluate(
    async ([staff, column, index, voice]) => {
      const v = window.taktloft.view;
      await v.ensureColumn(column);
      const bar = v.columns.get(column).bars.find((b) => b.staff === staff).id;
      const beat = index === null ? null : v.beatsOf(v.columns.get(column), staff, bar, voice)[index].id;
      v.clearSelection();
      v.setCursor({ staff, column, bar, voice, beat, string: v.cursor?.string ?? 255 });
    },
    [staff, column, index, voice],
  );
/** Where the cursor, the selection's anchor and its focus are: bar and beat number (or "end"). */
const barState = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const where = (pos) => {
      if (!pos) return null;
      const beats = v.beatsOf(v.columns.get(pos.column), v.cursor.staff, pos.bar, v.cursor.voice);
      return { column: pos.column, beat: pos.beat ? beats.findIndex((b) => b.id.join(",") === pos.beat.join(",")) : "end" };
    };
    return { cursor: where(v.cursor), anchor: where(v.selection?.anchor), focus: where(v.selection?.focus) };
  });
const is = (a, column, beat) => a !== null && a.column === column && a.beat === beat;
async function bars(name, staff, column, index, keys, expect) {
  await putCursor(staff, column, index);
  for (const [arrow, modifiers] of keys) await barKey(arrow, modifiers);
  const now = await barState();
  results.push({ name, ok: expect(now), now });
}
await page.evaluate(() => document.getElementById("score").focus());
// The demo guitar: bars 3 to 5 (columns 2 to 4) have eight beats each, bar 4 has five.
await bars("Ctrl+← in the middle of a bar: its first beat", 0, 2, 3, [[LEFT, CTRL]], (n) => is(n.cursor, 2, 0));
await bars("Ctrl+← twice: the previous bar", 0, 2, 3, [[LEFT, CTRL], [LEFT, CTRL]], (n) => is(n.cursor, 1, 0));
await bars("Ctrl+← on the first beat: the previous bar", 0, 2, 0, [[LEFT, CTRL]], (n) => is(n.cursor, 1, 0));
await bars("Ctrl+← at the end slot: the first beat of its bar", 0, 3, null, [[LEFT, CTRL]], (n) => is(n.cursor, 3, 0));
await bars("Ctrl+← on the first beat of the song stays", 0, 0, 0, [[LEFT, CTRL]], (n) => is(n.cursor, 0, 0));
await bars("Ctrl+→ in the middle of a bar: the next bar", 0, 2, 3, [[RIGHT, CTRL]], (n) => is(n.cursor, 3, 0));
await bars("Ctrl+→ then Ctrl+← (no Shift) make no selection", 0, 2, 3, [[RIGHT, CTRL], [LEFT, CTRL]], (n) => is(n.cursor, 2, 0) && n.anchor === null);

await bars("Ctrl+Shift+→ in the middle of a bar: selects to its last beat, no further", 0, 2, 3, [[RIGHT, CTRL | SHIFT]], (n) => is(n.anchor, 2, 3) && is(n.focus, 2, 7) && is(n.cursor, 2, 7));
await bars("Ctrl+Shift+→ on the first beat: the whole bar", 0, 2, 0, [[RIGHT, CTRL | SHIFT]], (n) => is(n.anchor, 2, 0) && is(n.focus, 2, 7));
await bars("Ctrl+Shift+→ on the last beat: the next bar too, to its last beat", 0, 2, 7, [[RIGHT, CTRL | SHIFT]], (n) => is(n.anchor, 2, 7) && is(n.focus, 3, 4));
await bars("each further Ctrl+Shift+→ adds a bar", 0, 2, 3, [[RIGHT, CTRL | SHIFT], [RIGHT, CTRL | SHIFT], [RIGHT, CTRL | SHIFT]], (n) => is(n.anchor, 2, 3) && is(n.focus, 4, 7));
await bars("Ctrl+Shift+← in the middle of a bar: selects back to its first beat", 0, 2, 3, [[LEFT, CTRL | SHIFT]], (n) => is(n.anchor, 2, 3) && is(n.focus, 2, 0) && is(n.cursor, 2, 0));
await bars("Ctrl+Shift+← on the first beat: the previous bar too", 0, 2, 0, [[LEFT, CTRL | SHIFT]], (n) => is(n.anchor, 2, 0) && is(n.focus, 1, 0));
await bars("each further Ctrl+Shift+← adds a bar", 0, 2, 3, [[LEFT, CTRL | SHIFT], [LEFT, CTRL | SHIFT], [LEFT, CTRL | SHIFT]], (n) => is(n.anchor, 2, 3) && is(n.focus, 0, 0));
await bars("Ctrl+Shift+→ then Ctrl+Shift+←: the selection shrinks again", 0, 2, 3, [[RIGHT, CTRL | SHIFT], [LEFT, CTRL | SHIFT]], (n) => is(n.anchor, 2, 3) && is(n.focus, 2, 0));
await bars("Shift+→ still adds one beat", 0, 2, 3, [[RIGHT, SHIFT]], (n) => is(n.anchor, 2, 3) && is(n.focus, 2, 4));

// An empty bar's only place is its end slot, which counts as its first beat: voice 2 of the demo
// guitar has no beats in these bars.
const emptyBars = [];
await putCursor(0, 3, null, 1);
await barKey(LEFT, CTRL);
emptyBars.push(await barState());
await barKey(RIGHT, CTRL);
emptyBars.push(await barState());
results.push({
  name: "in empty bars Ctrl+←/→ go from bar to bar (the end slot is the first beat)",
  ok: is(emptyBars[0].cursor, 2, "end") && is(emptyBars[1].cursor, 3, "end"),
  now: emptyBars,
});
await putCursor(0, 3, null, 1);
await barKey(RIGHT, CTRL | SHIFT);
const emptySelect = await barState();
results.push({ name: "Ctrl+Shift+→ in an empty bar selects the next bar", ok: is(emptySelect.anchor, 3, "end") && is(emptySelect.focus, 4, "end"), now: emptySelect });

// A selection is the cursor on all of its notes at once (#614): a digit sets every selected
// note, two digits typedAll in a row make one number for all of them, and a plain move clears it.
const selectedFrets = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const column = v.columns.get(2);
    const bar = column.bars.find((b) => b.staff === 0).id;
    return v.beatsOf(column, 0, bar, 0).slice(0, 3).flatMap((beat) => column.notes.slice(beat.firstNote, beat.firstNote + beat.noteCount).map((n) => n.fret));
  });
await putCursor(0, 2, 0);
await barKey(RIGHT, SHIFT);
await barKey(RIGHT, SHIFT);
const beforeType = await selectedFrets();
await press("7", "Digit7", 0, 55);
const typedAll = await selectedFrets();
results.push({
  name: "a digit with a selection sets every selected note",
  ok: beforeType.length >= 3 && typedAll.length === beforeType.length && typedAll.every((f) => f === 7),
  now: { beforeType, typedAll },
});
await press("1", "Digit1", 0, 49);
await press("2", "Digit2", 0, 50);
const twoDigits = await selectedFrets();
results.push({ name: "two digits in a row make one fret for the whole selection", ok: twoDigits.every((f) => f === 12), now: twoDigits });
const stillSelected = await page.evaluate(() => window.taktloft.view.selection !== null);
await barKey(RIGHT, 0);
const afterMove = await page.evaluate(() => window.taktloft.view.selection === null);
results.push({ name: "the selection stays while typing, a plain move clears it", ok: stillSelected && afterMove, now: { stillSelected, afterMove } });
for (let k = 0; k < 3; k++) await press("z", "KeyZ", CTRL, 90);
const restored = await selectedFrets();
results.push({ name: "undo takes the typed frets back", ok: restored.join() === beforeType.join(), now: { restored, beforeType } });

// #334, as in Guitar Pro 8: Insert and Ctrl+Insert put a rest and an empty bar before the
// cursor, Alt+Insert and Ctrl+Alt+Insert after it; Ctrl+↑/↓ go to the previous and next track.
const INSERT = [45, "Insert"];
const UP = [38, "ArrowUp"];
const DOWN = [40, "ArrowDown"];
const rests = (column) =>
  page.evaluate((column) => {
    const c = window.taktloft.view.columns.get(column);
    return c.beats.filter((b) => b.staff === 0 && b.voice === 0).sort((a, b) => a.x - b.x).map((b) => b.rest);
  }, column);
const barCount = () => page.evaluate(() => window.taktloft.view.system.masterBars.length);
const undo = () => press("z", "KeyZ", CTRL, 90);
await page.evaluate(() => document.getElementById("score").focus());
/** Measures until `ok` holds (the edit has come back and its columns are loaded), then returns
 * that measurement; if it never does, the last one, for the failure message. */
async function settled(measure, ok) {
  const read = () => measure().catch((error) => ({ error: String(error) }));
  const hit = await poll(async () => {
    const now = await read();
    return ok(now) ? now : null;
  }, { timeout: 5000, every: 50 });
  return hit ?? (await read());
}
const beatsBefore = await rests(2);
const barsBefore334 = await barCount();
const restMeasure = () => rests(2).then(async (list) => ({ rests: list, at: (await barState()).cursor }));
async function restTest(name, index, modifiers, expectIndex) {
  await putCursor(0, 2, index);
  await barKey(INSERT, modifiers);
  const now = await settled(restMeasure, (n) => n.rests?.length === beatsBefore.length + 1 && n.at);
  results.push({
    name,
    ok: now.rests?.length === beatsBefore.length + 1 && now.rests[expectIndex] === true && is(now.at, 2, expectIndex) && (index === 3 && modifiers === ALT ? now.rests[3] === beatsBefore[3] : true),
    now,
  });
  await undo();
  await settled(() => rests(2), (list) => list.length === beatsBefore.length);
}
await restTest("Insert puts a rest before the cursor's beat, the cursor on it", 3, 0, 3);
await restTest("Alt+Insert puts a rest after the cursor's beat, the cursor on it", 3, ALT, 4);
await restTest("Alt+Insert on the last beat of a bar adds the rest at its end", 7, ALT, 8);

const barMeasure = async () => ({ bars: await barCount(), at: (await barState()).cursor, here: (await rests(2)).length, next: (await rests(3)).length });
async function barTest(name, modifiers, expectColumn, expectHere, expectNext) {
  await putCursor(0, 2, 3);
  await barKey(INSERT, modifiers);
  const now = await settled(barMeasure, (n) => n.bars === barsBefore334 + 1 && n.here === expectHere && n.next === expectNext);
  results.push({ name, ok: now.bars === barsBefore334 + 1 && is(now.at, expectColumn, "end") && now.here === expectHere && now.next === expectNext, now });
  await undo();
  await settled(barCount, (count) => count === barsBefore334);
}
await barTest("Ctrl+Insert puts an empty bar before the cursor's bar", CTRL, 2, 0, beatsBefore.length);
await barTest("Ctrl+Alt+Insert puts an empty bar after the cursor's bar", CTRL | ALT, 3, beatsBefore.length, 0);

const trackNow = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    return { track: v.system.modelStaves[v.cursor.staff].track, column: v.cursor.column, selected: v.selection !== null };
  });
const tracks = await page.evaluate(() => new Set(window.taktloft.view.system.modelStaves.map((s) => s.track)).size);
await putCursor(0, 2, 3);
const walk = [await trackNow()];
await barKey(UP, CTRL);
walk.push(await trackNow());
await barKey(DOWN, CTRL);
walk.push(await trackNow());
await barKey(DOWN, CTRL);
walk.push(await trackNow());
await barKey(UP, CTRL);
walk.push(await trackNow());
results.push({
  name: "Ctrl+↑ at the first track stays; Ctrl+↓ goes to the next track and Ctrl+↑ back, in the same bar",
  ok: tracks > 1 && walk.map((w) => w.track).join() === "0,0,1,2,1" && walk.every((w) => w.column === 2 && !w.selected),
  now: { tracks, walk },
});
// Not on the last track either, and a selection goes away like with the other cursor keys.
await page.evaluate((last) => window.taktloft.editorApi.goTo(last, 2), tracks - 1);
await barKey(DOWN, CTRL);
const lastTrack = await trackNow();
results.push({ name: "Ctrl+↓ at the last track stays", ok: lastTrack.track === tracks - 1 && lastTrack.column === 2, now: lastTrack });

// A new song: a click on a string of an empty bar puts the cursor on that string, and a fret
// typed there lands on it (#306; it used to be refused as outside the instrument's range).
await page.locator("#new-song").click();
await page.waitForFunction(() => window.taktloft.view.system?.modelStaves.length === 1 && window.taktloft.view.columns.get(0));
async function clickString(column, string) {
  const point = await page.evaluate(
    ([column, string]) => {
      const v = window.taktloft.view;
      const tab = v.system.staves[v.system.modelStaves[0].tab];
      const line = tab.lines - 1 - string;
      return {
        x: (v.offsets[column] + 30 - v.x) * v.scale,
        y: (tab.top + line * tab.lineSpacing - v.y) * v.scale,
      };
    },
    [column, string],
  );
  const score = await page.locator("#score").boundingBox();
  await page.mouse.click(score.x + point.x, score.y + point.y);
}
const typedOn = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const found = v.cursorBeat();
    const notes = found ? Array.from({ length: found.beat.noteCount }, (_, k) => found.column.notes[found.beat.firstNote + k]) : [];
    return { string: v.cursor?.string ?? null, notes: notes.map((n) => [n.string, n.fret]) };
  });
// #560: the cursor of the empty first bar is right of the clef and time signature, where the
// first note appears once it is typed.
const emptyCursor = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const column = v.columns.get(0);
    return { x: v.cursorX(column, v.cursor), beat: v.cursor.beat, start: column.bars[0].start };
  });
const emptyAt = await emptyCursor();
results.push({ name: "new song: the cursor of the empty first bar is after the clef and time signature", ok: emptyAt.beat === null && emptyAt.x === emptyAt.start && emptyAt.x > 4, now: emptyAt });
await page.evaluate(() => document.getElementById("score").focus());
await press("0", "Digit0", 0, 48);
const firstNoteX = await page.evaluate(() => window.taktloft.view.cursorBeat()?.beat.x ?? null);
results.push({ name: "new song: the first note appears where the cursor of the empty first bar was", ok: firstNoteX !== null && Math.abs(firstNoteX - emptyAt.x) < 0.01, now: { emptyAt, firstNoteX } });
await press("z", "KeyZ", CTRL, 90);
await clickString(0, 0);
results.push({ name: "new song: a click on the lowest string of an empty bar is on that string", ok: (await typedOn()).string === 0, now: await typedOn() });
await press("0", "Digit0", 0, 48);
let typed = await typedOn();
results.push({ name: "new song: 0 typed on the lowest string of an empty bar", ok: JSON.stringify(typed.notes) === "[[0,0]]", now: typed });
await clickString(1, 3);
await press("5", "Digit5", 0, 53);
typed = await typedOn();
results.push({ name: "new song: 5 typed on the fourth string of an empty bar", ok: typed.string === 3 && JSON.stringify(typed.notes) === "[[3,5]]", now: typed });

// #333: at the end slot a ghost rest of the next beat's note value is drawn, the Note tab
// shows it, Enter adds it as a rest and the cursor goes on to the next end slot.
await clickString(2, 2);
await page.waitForFunction(() => window.taktloft.view.ghostRest !== null);
const ghostNow = () =>
  page.evaluate(async () => {
    const v = window.taktloft.view;
    const info = await window.taktloft.editorApi.inspect(true);
    const column = v.columns.get(v.cursor.column);
    const beats = column.beats.filter((b) => b.staff === v.cursor.staff && b.voice === v.cursor.voice);
    return {
      ghost: v.ghostRest,
      tab: info?.beats?.ghost === true && info.beats.rest === true,
      beat: v.cursor.beat,
      rests: beats.filter((b) => b.rest).length,
      beats: beats.length,
    };
  });
let ghost = await ghostNow();
results.push({ name: "end slot: a ghost rest is drawn and the Note tab shows it", ok: ghost.ghost !== null && ghost.tab && ghost.beats === 0, now: ghost });
await press("Enter", "Enter", 0, 13);
await page.waitForFunction(() => window.taktloft.view.ghostRest !== null);
ghost = await ghostNow();
results.push({ name: "Enter adds the ghost rest; the cursor is at the next end slot", ok: ghost.rests === 1 && ghost.beats === 1 && ghost.beat === null && ghost.ghost !== null, now: ghost });
await press("7", "Digit7", 0, 55);
typed = await typedOn();
results.push({ name: "a fret typed at the ghost rest becomes a note", ok: JSON.stringify(typed.notes) === "[[2,7]]", now: typed });
ghost = await ghostNow();
results.push({ name: "no ghost on a beat", ok: ghost.ghost === null && ghost.beat !== null, now: ghost });
await press("Enter", "Enter", 0, 13);
ghost = await ghostNow();
results.push({ name: "Enter on a beat adds nothing", ok: ghost.beats === 2, now: ghost });

// #142: Ctrl+Shift+↑/↓ move a note between the staves of a piano's grand staff.
// Since #553 a piano has strings on both staves: the note keeps its pitch on the other strings.
const trackCount = await page.evaluate(() => window.taktloft.app.state.song.tracks.length);
await page.evaluate(() => window.taktloft.editorApi.set({ addTrack: { preset: "piano", name: "Keys" } }));
await page.waitForFunction((n) => window.taktloft.app.state.song.tracks.length > n, trackCount, { timeout: 4000 }).catch(() => undefined);
const piano = await page.evaluate(() => window.taktloft.app.state.song.tracks.length - 1);
await page.evaluate((t) => window.taktloft.editorApi.goTo(t, 0), piano);
await page.evaluate(() => document.getElementById("score").focus());
await page.evaluate(() => window.taktloft.editor.edit("SetFret", { a: 5 }));
await page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
if (await page.evaluate(() => window.taktloft.view.cursor.beat === null)) await press("ArrowLeft", "ArrowLeft", 0, 37);
const grandState = () =>
  page.evaluate((track) => {
    const v = window.taktloft.view;
    const staves = v.system.modelStaves.map((s, k) => (s.track === track ? k : -1)).filter((k) => k >= 0);
    const notes = staves.map((k) => v.columns.get(0).beats.filter((b) => b.staff === k).reduce((n, b) => n + b.noteCount, 0));
    return { staves: staves.length, cursor: staves.indexOf(v.cursor.staff), notes: JSON.stringify(notes) };
  }, piano);
const before142 = await grandState();
results.push({ name: "a piano note on the upper staff of its grand staff", ok: before142.staves === 2 && before142.cursor === 0 && before142.notes === "[1,0]", now: before142 });
await press("ArrowDown", "ArrowDown", CTRL | SHIFT, 40);
const down142 = await grandState();
results.push({ name: "Ctrl+Shift+↓ moves it to the lower staff, the cursor along", ok: down142.cursor === 1 && down142.notes === "[0,1]", now: down142 });
await press("ArrowDown", "ArrowDown", CTRL | SHIFT, 40);
const refused142 = await grandState();
results.push({ name: "Ctrl+Shift+↓ on the lower staff changes nothing", ok: refused142.cursor === 1 && refused142.notes === "[0,1]", now: refused142 });
await press("ArrowUp", "ArrowUp", CTRL | SHIFT, 38);
const up142 = await grandState();
results.push({ name: "Ctrl+Shift+↑ moves it back up", ok: up142.cursor === 0 && up142.notes === "[1,0]", now: up142 });
await press("z", "KeyZ", CTRL, 90);
await press("z", "KeyZ", CTRL, 90);
const undone142 = await grandState();
results.push({ name: "undo takes both moves back", ok: undone142.notes === "[1,0]", now: undone142 });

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
