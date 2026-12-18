// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track overview's head column (#529): the track's name is readable, every row has a pan
// knob beside the volume, and the column's right edge can be dragged (or keyed) to change its
// width, which is remembered. The grid, the cursor and the selection stay on their bars.
// Needs `tools/devserver` with the demo song and a fresh page (the width is in localStorage).
//
//   node scripts/overviewhead.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 900 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const withDemo = new URL(url);
withDemo.searchParams.set("demo", "");
async function open() {
  await page.goto(withDemo.href);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  await page.waitForSelector(".overview .ov-track");
  await page.waitForFunction(() => document.querySelectorAll(".ov-track .ov-cell").length > 0);
}
await page.goto(withDemo.href);
await page.evaluate(() => localStorage.removeItem("overviewHeadWidth"));
await open();

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
/** CSS px: the interface is zoomed, so screen pixels differ. */
const headWidth = () => page.evaluate(() => document.querySelector(".ov-track .ov-head").offsetWidth);
const pan = (track) => page.evaluate((t) => window.taktloft.app.state.mixer.tracks[t].pan, track);
const handle = () => page.locator(".ov-resize");
/** The element's box once it stays put for a frame (a raw mouse drag doesn't wait for that). */
async function steadyBox(locator) {
  let last = await locator.boundingBox();
  for (let i = 0; i < 50; i++) {
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
    const now = await locator.boundingBox();
    if (now && last && now.x === last.x && now.y === last.y && now.width === last.width && now.height === last.height) return now;
    last = now;
  }
  throw new Error("the element kept moving");
}
/** Drags the handle so the width changes by dx CSS px (more than allowed: to the limit). */
async function drag(dx) {
  // dx in CSS px of the width: the pointer moves in screen px.
  dx *= await page.evaluate(() => document.querySelector(".ov-track .ov-head").getBoundingClientRect().width / document.querySelector(".ov-track .ov-head").offsetWidth);
  const b = await handle().boundingBox();
  const x = b.x + b.width / 2;
  const y = b.y + 12;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx / 2, y, { steps: 4 });
  await page.mouse.move(x + dx, y, { steps: 4 });
  await page.mouse.up();
}
/** The cursor's marker against its cell, and the grid's first cell against the head's edge. */
const aligned = () =>
  page.evaluate(() => {
    const marker = document.querySelector(".ov-cursor")?.getBoundingClientRect();
    const at = window.taktloft.editorApi.cursorAt();
    if (!marker || !at) return null;
    const cell = document.querySelectorAll(`.ov-track[data-track="${at.track}"] .ov-cell`)[at.bar].getBoundingClientRect();
    const head = document.querySelector(".ov-track .ov-head").getBoundingClientRect();
    const first = document.querySelector(".ov-track .ov-cell").getBoundingClientRect();
    return { markerLeft: cell.left - marker.left, gridGap: first.left - head.right };
  });

// ---- The tiles -----------------------------------------------------------------------------
const tile = () => page.evaluate(() => document.querySelector(".ov-track .ov-cell").offsetWidth);
const tileWide = await tile();
check("a bar is a fixed 20 px wide", tileWide === 20, tileWide);
await page.setViewportSize({ width: 900, height: 900 });
await page.waitForTimeout(300);
check("... and stays so in a narrower window", (await tile()) === 20, await tile());
await page.setViewportSize({ width: 1500, height: 900 });
await page.waitForTimeout(300);

// ---- The name ------------------------------------------------------------------------------
const names = await page.evaluate(() =>
  [...document.querySelectorAll(".ov-track .ov-name span")].map((s) => ({ text: s.textContent, cut: s.scrollWidth > s.clientWidth, width: s.clientWidth })),
);
check("every track name of the demo song is shown in full", names.length > 0 && names.every((n) => !n.cut && n.width > 0), names);
const start = await headWidth();
check("the head is wider than the old 268 px", start >= 340, start);

// ---- The pan knob --------------------------------------------------------------------------
check("every row has a pan knob", (await page.locator(".ov-track .ov-head .knob").count()) === names.length);
const knob = page.locator('.ov-track[data-track="1"] .knob');
const box = await knob.boundingBox();
const volume = await page.locator('.ov-track[data-track="1"] .track-volume').boundingBox();
check("the knob sits beside the volume slider, inside the head", box.x >= volume.x + volume.width - 1 && box.width >= 20, { box, volume });
await knob.dblclick(); // (a devserver keeps the mixer between runs)
check("it starts at the centre", (await pan(1)) === 0, await pan(1));
await knob.focus();
await page.keyboard.press("ArrowRight");
await page.keyboard.press("ArrowRight");
check("the arrow keys pan the track", Math.abs((await pan(1)) - 0.1) < 0.001, await pan(1));
check("the knob says it in words", (await knob.getAttribute("aria-valuetext")) === "10 right", await knob.getAttribute("aria-valuetext"));
await knob.dblclick();
check("a double-click centres it", (await pan(1)) === 0, await pan(1));
// Where the knob is now, not where it was when `box` was read: the dock may still have been
// laying out after the window size changed, and a drag that starts beside the knob turns nothing.
const knobBox = await steadyBox(knob);
await page.mouse.move(knobBox.x + knobBox.width / 2, knobBox.y + knobBox.height / 2);
await page.mouse.down();
await page.mouse.move(knobBox.x + knobBox.width / 2, knobBox.y + knobBox.height / 2 - 30, { steps: 5 });
await page.mouse.up();
check("dragging the knob up pans to the right", (await pan(1)) > 0.2, await pan(1));
await page.locator('.dv-tab', { hasText: "Mixer" }).click();
const strip = page.locator(".track-strip").nth(1).locator(".pan-row .knob");
check("the mixer's knob follows", (await strip.getAttribute("aria-valuenow")) === String(Math.round((await pan(1)) * 100)));
await page.locator(".dv-tab", { hasText: "Track overview" }).click();
await page.waitForSelector(".overview .ov-track");

// ---- Typing an exact value (right-click) ---------------------------------------------------
const level = (track) => page.evaluate((t) => window.taktloft.app.state.mixer.tracks[t].volume, track);
const editor = page.locator(".value-editor");
const field = editor.locator("input");
async function typeValue(text) {
  await field.fill(text);
  await field.press("Enter");
}
const slider = page.locator('.ov-track[data-track="1"] .track-volume');
await slider.click({ button: "right" });
check("a right-click on the volume slider opens a small window", await editor.isVisible());
check("... with the volume in dB, selected", (await field.inputValue()) === String(await level(1)) && (await field.evaluate((e) => document.activeElement === e)));
check("... and the track in its title", (await editor.getAttribute("aria-label")).includes("Guitar 2"), await editor.getAttribute("aria-label"));
await typeValue("-6,5");
check("Enter applies it (a comma is fine)", (await level(1)) === -6.5 && !(await editor.count()), await level(1));
check("the slider shows it", Math.abs(Number(await slider.inputValue()) + 6.5) < 0.01, await slider.inputValue());
await slider.click({ button: "right" });
check("it opens again on the new value", (await field.inputValue()) === "-6.5", await field.inputValue());
await typeValue("+2 dB");
check("a unit and a plus sign are fine", (await level(1)) === 2, await level(1));
await slider.click({ button: "right" });
await typeValue("40");
check("a value over the range is brought to the top", (await level(1)) === 10, await level(1));
await slider.click({ button: "right" });
await typeValue("-inf");
check("-inf is silence", (await level(1)) === -100, await level(1));
await slider.click({ button: "right" });
await typeValue("hello");
check("a text that isn't a value is flagged and the window stays", (await field.getAttribute("aria-invalid")) === "true" && (await editor.isVisible()) && (await level(1)) === -100);
await field.press("Escape");
check("Escape closes it unchanged", !(await editor.count()) && (await level(1)) === -100);
await slider.click({ button: "right" });
await field.fill("-3");
await page.mouse.click(5, 5);
check("a click elsewhere closes it unchanged", !(await editor.count()) && (await level(1)) === -100);
await slider.click({ button: "right" });
await field.fill("0");
await field.press("Enter");
await knob.dblclick();
await knob.click({ button: "right" });
check("a right-click on the pan knob opens it, and doesn't turn the knob", (await editor.isVisible()) && (await pan(1)) === 0 && (await field.inputValue()) === "0");
await typeValue("30 L");
check("30 L pans 30 % left", Math.abs((await pan(1)) + 0.3) < 0.001, await pan(1));
await knob.click({ button: "right" });
check("it shows the pan as typed", (await field.inputValue()) === "30 L", await field.inputValue());
await typeValue("R45");
check("R45 pans 45 % right", Math.abs((await pan(1)) - 0.45) < 0.001, await pan(1));
await knob.click({ button: "right" });
await typeValue("-20");
check("-20 is 20 left", Math.abs((await pan(1)) + 0.2) < 0.001, await pan(1));
await knob.click({ button: "right" });
await typeValue("centre");
check("centre is 0", (await pan(1)) === 0, await pan(1));
await knob.click({ button: "right" });
await typeValue("250 right");
check("past the end is the end", (await pan(1)) === 1, await pan(1));
await knob.click({ button: "right" });
await typeValue("left");
check("a word without a number is flagged", (await field.getAttribute("aria-invalid")) === "true" && (await pan(1)) === 1);
await field.press("Escape");
await knob.dblclick();
await page.locator('.ov-track[data-track="1"] .track-volume').fill("0");

// ---- Double-click resets, and the same window in the mixer and the Edit panel --------------
await slider.fill("-12");
check("(the slider was moved)", (await level(1)) === -12, await level(1));
await slider.dblclick();
check("a double-click on the overview's volume slider sets 0 dB", (await level(1)) === 0, await level(1));
await knob.click({ button: "right" });
await typeValue("20 R");
await knob.dblclick();
check("... and on its pan knob centres it", (await pan(1)) === 0, await pan(1));

/** Right-click `control`, type `text`: the value it applied; and a double-click back to 0. */
async function viaWindow(where, control, text, read, want) {
  await control.click({ button: "right" });
  if(where.startsWith("mixer")||where.startsWith("master")){
    const menu=page.locator("dialog.route-menu");
    await menu.getByRole("button",{name:where.endsWith("knob")?"Pan":"Volume fader",exact:true}).click();
    const edited=page.locator(".console .db-input,.console .pan-input");
    await edited.fill(text);
    await edited.press("Enter");
  }else{
    await field.waitFor();
    await typeValue(text);
  }
  check(`${where}: the window applies ${text}`, Math.abs((await read()) - want) < 0.001, await read());
  await control.dblclick();
  check(`${where}: a double-click resets to 0`, (await read()) === 0, await read());
}
await page.locator(".dv-tab", { hasText: "Mixer" }).click();
const strip1 = page.locator(".track-strip").nth(1);
await viaWindow("mixer fader", strip1.locator(".fader-input"), "-9", () => level(1), -9);
await viaWindow("mixer knob", strip1.locator(".pan-row .knob"), "35 L", () => pan(1), -0.35);
const master = () => page.evaluate(() => window.taktloft.app.state.mixer.master);
await viaWindow("master fader", page.locator(".master-strip .fader-input"), "-4", master, -4);
await page.locator(".dv-tab", { hasText: "Track overview" }).click();
await page.waitForSelector(".overview .ov-track");

await page.locator('.ov-track[data-track="1"] .ov-name').click();
await page.waitForSelector(".compact-mix .fader-input");
await viaWindow("Edit panel fader", page.locator(".compact-mix .fader-input"), "-7,5", () => level(1), -7.5);
await viaWindow("Edit panel knob", page.locator(".compact-mix .knob"), "R60", () => pan(1), 0.6);

// ---- Resizing ------------------------------------------------------------------------------
await page.locator('.ov-track[data-track="2"] .ov-cell').nth(5).click();
await page.waitForTimeout(300);
let a = await aligned();
check("before: the cursor marker is on its bar", a && Math.abs(a.markerLeft - 2) < 1, a);
await drag(120);
const wider = await headWidth();
check("dragging the edge right widens the head by as much", Math.abs(wider - (start + 120)) <= 2, { start, wider });
a = await aligned();
check("the grid starts at the head's edge and the cursor stays on its bar", a && Math.abs(a.markerLeft - 2) < 1 && a.gridGap >= 0 && a.gridGap < 8, a);
await page.locator('.ov-track[data-track="0"] .ov-cell').nth(10).click();
await page.waitForTimeout(300);
const at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("a click on a bar still finds its bar", at?.track === 0 && at?.bar === 10, at);
await drag(-2000);
check("the head never gets narrower than its minimum", (await headWidth()) === 200, await headWidth());
await drag(5000);
check("... or wider than its maximum", (await headWidth()) === 720, await headWidth());
await handle().dblclick();
check("a double-click on the edge brings back the default width", Math.abs((await headWidth()) - start) <= 1, await headWidth());

await handle().focus();
await page.keyboard.press("ArrowLeft");
await page.keyboard.press("ArrowLeft");
check("the arrow keys resize it (16 px each)", Math.abs((await headWidth()) - (start - 32)) <= 1, await headWidth());
await page.keyboard.press("Shift+ArrowRight");
check("Shift makes the step finer", Math.abs((await headWidth()) - (start - 28)) <= 1, await headWidth());
check("the separator tells its width", (await handle().getAttribute("aria-valuenow")) === String(start - 28), await handle().getAttribute("aria-valuenow"));

await drag(60);
const chosen = await headWidth();
await open();
check("the width is remembered", Math.abs((await headWidth()) - chosen) <= 1, { chosen, now: await headWidth() });
await handle().dblclick();
check("no page errors", errors.length === 0, errors);

await browser.close();
const failed = results.filter((r) => !r.ok);
console.log(`${results.length - failed.length}/${results.length} checks passed`);
process.exit(failed.length > 0 ? 1 : 0);
