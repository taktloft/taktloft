// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The bend editor (issue #107): opened from the inspector and with Shift+B, presets, dragging
// and adding points with the mouse, keys, Apply as one undo step, Cancel, the whammy bar.
// Checks the curve through the inspect API. Needs `tools/devserver` with the demo song.
//
//   node scripts/bend.mjs [URL] [--shots DIR]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 950 }, deviceScaleFactor: shots ? 2 : 1 });
page.on("pageerror", (e) => console.log("page error:", e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const inspect = () => page.evaluate(() => window.taktloft.editorApi.inspect());
const sorted = (x) => (x && typeof x === "object" ? Object.fromEntries(Object.keys(x).sort().map((k) => [k, x[k]])) : x);
const same = (a, b) => JSON.stringify(sorted(a)) === JSON.stringify(sorted(b));
const near = (points, want) =>
  Array.isArray(points) &&
  points.length === want.length &&
  points.every(([o, v], i) => Math.abs(o - want[i][0]) < 0.02 && v === want[i][1]);

// The cursor on the first note of the first guitar.
await page.evaluate(() => {
  const v = window.taktloft.view;
  const target = v.beatsWithNotes()[0];
  v.setCursor(v.cursorOn(v.columns.get(target.column), target.beat, target.note.string));
});
await settle();
check("the note has no bend to start with", (await inspect()).notes.bendPoints === null);

const dialog = page.locator('.curve-editor[data-kind="bend"]');
const notes = page.locator(".note-tab .edit-details");
// The bend and the whammy bar are a folded group of the tab's details.
await page.evaluate(() => (document.querySelector('details[data-section="note.curves"]').open = true));
const button = notes.locator('button[data-action="edit-bend"]');
await button.waitFor({ timeout: 5000 });
await button.click();
await dialog.waitFor({ timeout: 3000 });
check("Edit bend… opens the editor", await dialog.isVisible());
check("with a plain bend to start from (2 points)", (await dialog.locator(".curve-point").count()) === 2);
check("the graph has the focus", await page.evaluate(() => document.activeElement?.classList.contains("curve-graph")));

// A preset, then Apply: one undo step.
await dialog.locator('button[data-preset="bendRelease"]').click();
check("Bend & release has 4 points", (await dialog.locator(".curve-point").count()) === 4);
await dialog.locator('button[data-action="apply"]').click();
await settle();
let info = await inspect();
check("Apply writes the curve", near(info.notes.bendPoints, [[0, 0], [25, 100], [50, 100], [75, 0]]), info.notes.bendPoints);
check("which is the bend-and-release preset", same(info.notes.bendPreset, { kind: "bendRelease", amount: 100 }), info.notes.bendPreset);
check("the dialog closes", (await dialog.count()) === 0);

if (shots) {
  // The editor with a bend & release curve, light and dark.
  await button.click();
  await dialog.waitFor();
  await page.mouse.move(0, 0);
  for (const scheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: scheme });
    await page.evaluate((s) => document.documentElement.setAttribute("data-theme", s), scheme);
    await page.waitForTimeout(300);
    await dialog.screenshot({ path: `${shots}/bend-editor-${scheme}.png` });
  }
  await page.evaluate(() => document.documentElement.removeAttribute("data-theme"));
  await page.emulateMedia({ colorScheme: "light" });
  await dialog.locator('button[data-action="cancel"]').click();
}

// Shift+B opens it on the score; drag a point with the mouse.
await page.locator("canvas").first().focus();
await page.keyboard.press("Shift+B");
await dialog.waitFor({ timeout: 3000 });
check("Shift+B opens the editor with the note's curve", (await dialog.locator(".curve-point").count()) === 4);
const dot = async (i) => (await dialog.locator(`.curve-point[data-point="${i}"] .curve-dot`).boundingBox());
const graph = await dialog.locator(".curve-graph").boundingBox();
const box1 = await dot(1);
const box2 = await dot(2);
// Point 1 up by four quarter tones (the graph has 12 quarter-tone rows over its plot).
const row = (box2.x - box1.x) / 3; // three twelfths apart: one twelfth wide
const plotRows = await page.evaluate(() => {
  const r = document.querySelector(".curve-graph .curve-plot").getBoundingClientRect();
  return r.height / 12;
});
await page.mouse.move(box1.x + box1.width / 2, box1.y + box1.height / 2);
await page.mouse.down();
await page.mouse.move(box1.x + box1.width / 2 + row, box1.y + box1.height / 2 - plotRows * 4, { steps: 6 });
await page.mouse.up();
const label = await dialog.locator('.curve-point[data-point="1"]').getAttribute("aria-label");
check("dragging moves the point a twelfth later and a tone higher", /4\/12/.test(label) && /2/.test(label), label);
check("the graph is inside the dialog", graph.width > 200);

// A click on an empty spot adds a point only while there are fewer than 4.
await page.mouse.click(box1.x + row * 6, box1.y + plotRows * 2);
check("no fifth point", (await dialog.locator(".curve-point").count()) === 4);
// Keys: Page Down to point 3, Delete removes it, Arrow Up raises the selected one.
await dialog.locator(".curve-graph").focus();
await page.keyboard.press("PageDown");
await page.keyboard.press("Delete");
check("Delete removes the selected point", (await dialog.locator(".curve-point").count()) === 3);
await page.keyboard.press("ArrowUp");
await page.keyboard.press("Enter");
await settle();
info = await inspect();
check(
  "Enter applies: up 2 tones, held, then up a quarter more",
  near(info.notes.bendPoints, [[0, 0], [33.33, 200], [75, 25]]),
  info.notes.bendPoints,
);
check("a curve that is no preset reads custom", same(info.notes.bendPreset, { kind: "custom" }), info.notes.bendPreset);

// Undo goes back to the preset in one step.
await page.locator("canvas").first().focus();
await page.keyboard.press("Control+z");
await settle();
info = await inspect();
check("one undo restores the bend & release", same(info.notes.bendPreset, { kind: "bendRelease", amount: 100 }), info.notes.bendPoints);

// Bend, release, bend at 1½ tones with the size select; Cancel and Escape change nothing.
await page.keyboard.press("Shift+B");
await dialog.waitFor();
await dialog.locator('select[data-field="curve-size"]').selectOption("150");
await dialog.locator('button[data-preset="bendReleaseBend"]').click();
await dialog.locator('button[data-action="cancel"]').click();
await settle();
check("Cancel leaves the bend alone", same((await inspect()).notes.bendPreset, { kind: "bendRelease", amount: 100 }));
await page.keyboard.press("Shift+B");
await dialog.waitFor();
await dialog.locator('select[data-field="curve-size"]').selectOption("150");
await dialog.locator('button[data-preset="bendReleaseBend"]').click();
await page.keyboard.press("Escape");
check("Escape closes the editor", (await dialog.count()) === 0);
await page.keyboard.press("Shift+B");
await dialog.waitFor();
await dialog.locator('select[data-field="curve-size"]').selectOption("150");
await dialog.locator('button[data-preset="bendReleaseBend"]').click();
// The point fields: point 4 of 4 to 1¾ tones.
await dialog.locator('select[data-field="curve-pitch"]').selectOption("175");
await dialog.locator('button[data-action="apply"]').click();
await settle();
info = await inspect();
check(
  "bend, release, bend with the last point set from its field",
  near(info.notes.bendPoints, [[0, 0], [25, 150], [50, 0], [75, 175]]),
  info.notes.bendPoints,
);

// The score draws it as three arrows: the playback reads the same points (Rust tests).
// No bend removes it.
await page.keyboard.press("Shift+B");
await dialog.waitFor();
await dialog.locator('button[data-action="clear"]').click();
await settle();
check("No bend removes it", (await inspect()).notes.bendPoints === null);

// The whammy bar of the beat.
// The whammy bar is a folded group of the Note tab's details.
await page.evaluate(() => {
  const fold = document.querySelector('details[data-section="note.curves"]');
  if (fold) fold.open = true;
});
const whammyButton = page.locator('[data-section="note.curves"] button[data-action="edit-whammy"]');
await whammyButton.click();
const whammy = page.locator('.curve-editor[data-kind="whammy"]');
await whammy.waitFor({ timeout: 3000 });
await whammy.locator('button[data-preset="dip"]').click();
await whammy.locator('button[data-action="apply"]').click();
await settle();
info = await inspect();
check("the whammy bar gets a dip", near(info.beats.whammyPoints, [[0, 0], [50, -100], [100, 0]]), info.beats.whammyPoints);
check("which is the dip preset", same(info.beats.whammy, { kind: "dip", amount: 100 }), info.beats.whammy);
await page.locator("canvas").first().focus();
await page.keyboard.press("Control+z");
await settle();
check("undo takes the whammy bar back", (await inspect()).beats.whammyPoints === null);

const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} of ${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
