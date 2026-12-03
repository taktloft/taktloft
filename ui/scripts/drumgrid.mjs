// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid (issue #311): the whole song as a timeline, the standard kit's lanes, lanes
// added on demand, the cursor shared with the score both ways, and the track choice: the only
// drum track is picked by itself, with several there is a drop-down that follows the cursor and
// moves the cursor when used. Needs `tools/devserver` with the demo song. The script adds a
// second drum track through the inspector API (and undoes it again). With SHOT=<file> it saves
// a screenshot of the panel.
//
//   node scripts/drumgrid.mjs [URL]

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 950 }, deviceScaleFactor: process.env.SHOT ? 2 : 1 });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const drumTracks = () => page.evaluate(() => window.taktloft.app.state.song.tracks.flatMap((t, i) => (t.instrument === 1 ? [i] : [])));
const goTo = (track, bar = 0) => page.evaluate(([t, b]) => window.taktloft.editorApi.goTo(t, b), [track, bar]);
const cursorTrack = () => page.evaluate(() => window.taktloft.editorApi.cursorAt()?.track);
const picker = page.locator(".drumgrid select.drumgrid-track");

const drums = await drumTracks();
check("the demo song has exactly one drum track", drums.length === 1, drums);

// The cursor on a guitar: the grid still shows the drums, there is no drop-down.
await goTo(0);
await page.keyboard.press("Control+Shift+D");
await page.waitForSelector(".drumgrid-cell", { timeout: 10000 });
check("with one drum track the grid shows it though the cursor is on a guitar", (await cursorTrack()) === 0);
check("no drop-down with one drum track", (await picker.count()) === 0);
check("its name is shown", (await page.locator(".drumgrid-track-name").count()) === 1);

// ---- The whole song, the lanes, the cursor (issue #311) ----
const drum = drums[0];
const bars = await page.evaluate(() => window.taktloft.view.system.masterBars.length);
const laneNames = () => page.locator(".drumgrid-lane-name").allTextContents();
const standard = ["Crash 1", "Crash 2", "Ride", "Ride bell", "Hi-hat", "High tom", "Mid tom", "Floor tom", "Snare", "Kick"];
const names = await laneNames();
check("the standard kit's lanes come first, top to bottom as on a drum set", standard.every((n, k) => names[k] === n), names);
check("no other lanes without hits", names.length === standard.length, names);
// The demo's kicks are in voice 2 (#312): the Kick lane shows them.
{
  const kickLane = await page.locator(".drumgrid-head", { has: page.locator(".drumgrid-lane-name", { hasText: /^Kick$/ }) }).getAttribute("data-lane");
  const kicks = await page.locator(`.drumgrid-cell[data-lane="${kickLane}"][data-bar="0"][aria-pressed="true"]`).count();
  check("the Kick lane shows the demo's kicks from voice 2", kicks > 0, { kickLane, kicks });
  // Its General MIDI number follows its name, in a lighter font (#338, point 6).
  const midi = page.locator(`.drumgrid-head[data-lane="${kickLane}"] .drumgrid-lane-midi`);
  check("the Kick lane shows its General MIDI number", (await midi.textContent()) === "35", await midi.textContent());
  const lighter = await midi.evaluate((e) => getComputedStyle(e).color !== getComputedStyle(e.previousElementSibling).color);
  check("in a lighter colour than the name", lighter);
}
const scroller = page.locator(".drumgrid-scroll");
const barNumbers = () => page.locator(".drumgrid-bar-number").allTextContents();
await scroller.evaluate((e) => (e.scrollLeft = e.scrollWidth));
await page.waitForTimeout(200);
const last = await barNumbers();
check("scrolled to the end, the grid shows the song's last bar", last.includes(String(bars)), { bars, last });
check("only the bars near the view are made", last.length < bars || bars < 12, last.length);

// The score's cursor moves: the grid's cursor line follows and comes into view.
await goTo(drum, bars - 1);
await goTo(drum, 1);
await page.waitForTimeout(300);
const inView = () =>
  page.evaluate(() => {
    const line = document.querySelector(".drumgrid-cursor")?.getBoundingClientRect();
    const box = document.querySelector(".drumgrid-scroll").getBoundingClientRect();
    return line ? line.left >= box.left && line.right <= box.right : false;
  });
check("the grid's cursor follows the score's to bar 2 and is in view", await inView());
const cursorLeft = () => page.evaluate(() => document.querySelector(".drumgrid-cursor").getBoundingClientRect().left);
const barLeft = (n) =>
  page.evaluate((n) => {
    const number = [...document.querySelectorAll(".drumgrid-bar-number")].find((e) => e.textContent === String(n));
    return number?.closest(".drumgrid-bar").getBoundingClientRect().left;
  }, n);
check("it stands at the start of bar 2", Math.abs((await cursorLeft()) - (await barLeft(2))) < 2);
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("ArrowRight");
await page.waitForTimeout(200);
check("an arrow in the score moves it along the bar", (await cursorLeft()) > (await barLeft(2)) + 4);

// A click in the ruler puts the score's cursor there.
await page.locator(".drumgrid-bar", { has: page.locator(".drumgrid-bar-number", { hasText: /^3$/ }) }).locator(".drumgrid-ruler").click({ position: { x: 3, y: 20 } });
await page.waitForTimeout(200);
let at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("a click in the ruler of bar 3 puts the score's cursor on the drums in bar 3", at.track === drum && at.bar === 2, at);

// The first click focuses a tile and moves the score's cursor; a click on the focused tile sets
// the hit. On a sound the demo's small kit lacks, the sound joins the kit.
const kitSize = () => page.evaluate(async (t) => (await window.taktloft.editorApi.inspectTrackBar(t, 0)).track.drumPieces.length, drum);
const before = await kitSize();
const midTom = page.locator('.drumgrid-cell[data-lane="m47"][data-bar="2"][data-step="4"]');
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await midTom.click();
await page.waitForTimeout(300);
check("the first click focuses the tile and sets no hit", (await midTom.evaluate((e) => e === document.activeElement)) && (await midTom.getAttribute("aria-pressed")) === "false" && (await kitSize()) === before);
at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("it puts the score's cursor on the drums there", at.track === drum && at.bar === 2, at);
check("the focused tile has a ring", (await midTom.evaluate((e) => getComputedStyle(e, "::before").boxShadow)) !== "none");
await midTom.click();
await settle();
await page.waitForFunction(() => document.querySelector('.drumgrid-cell[aria-pressed="true"][data-bar="2"][data-step="4"]') !== null, null, { timeout: 5000 });
const after = await kitSize();
check("a hit on the mid tom adds it to the kit", after === before + 1, { before, after });
await page.waitForFunction(() => [...document.querySelectorAll(".drumgrid-head")][6]?.dataset.lane.startsWith("p"), null, { timeout: 5000 }).catch(() => {});
const midLane = await page.evaluate(() => [...document.querySelectorAll(".drumgrid-head")][6].querySelector(".drumgrid-lane-name").textContent.trim());
check("the mid tom keeps its lane", midLane === "Mid tom", midLane);
at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("the score's cursor goes to the hit's bar", at.track === drum && at.bar === 2, at);
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await settle();
await page.waitForTimeout(400);
check("undo takes the hit and the new sound back", (await kitSize()) === before);

// A quick double-click on a tile that hasn't the focus sets its hit, once (#338, point 5).
{
  const tile = page.locator('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]');
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  check("the tile has no hit and no focus", (await tile.getAttribute("aria-pressed")) === "false" && !(await tile.evaluate((e) => e === document.activeElement)));
  await tile.dblclick();
  await settle();
  await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]')?.getAttribute("aria-pressed") === "true", null, { timeout: 5000 }).catch(() => {});
  check("a double-click sets the hit", (await tile.getAttribute("aria-pressed")) === "true");
  // Now focused: a double-click clears it, once (not cleared and set again).
  await tile.dblclick();
  await settle();
  await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]')?.getAttribute("aria-pressed") === "false", null, { timeout: 5000 }).catch(() => {});
  check("a double-click on the focused tile clears it", (await tile.getAttribute("aria-pressed")) === "false");
  await page.evaluate(() => window.taktloft.view.canvas.focus());
  await page.keyboard.press("Control+z");
  await settle();
  await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]')?.getAttribute("aria-pressed") === "true", null, { timeout: 5000 }).catch(() => {});
  check("one undo brings the hit back: the double-click was one change", (await tile.getAttribute("aria-pressed")) === "true");
  await page.keyboard.press("Control+z");
  await settle();
  await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p1"][data-bar="2"][data-step="3"]')?.getAttribute("aria-pressed") === "false", null, { timeout: 5000 }).catch(() => {});
  check("a second undo takes it away", (await tile.getAttribute("aria-pressed")) === "false");
}

const savedLanes = () => page.evaluate(async (t) => {
  const track = (await window.taktloft.editorApi.inspectTrackBar(t, 0)).track;
  return (await window.taktloft.editorApi.drumGrid({ track: track.id, firstBar: 0, bars: 1, step: [1, 16] })).lanes;
}, drum);
check("no lanes saved with the demo's drums", (await savedLanes()) === null);

// Add lane: a sound of the General MIDI kit; it can be hidden again while it has no hits.
const picker2 = page.locator(".drumgrid-picker");
/** The sounds offered, without their General MIDI numbers. */
const picks = () => picker2.locator(".drumgrid-pick").evaluateAll((els) => els.map((e) => e.childNodes[0].textContent));
/** The lanes as "name|number", and the numbers "Add lane" offers. */
const laneLabels = () =>
  page.locator(".drumgrid-head").evaluateAll((hs) => hs.map((h) => `${h.querySelector(".drumgrid-lane-name").textContent}|${h.querySelector(".drumgrid-lane-midi")?.textContent}`));
async function offeredNumbers() {
  await openPicker("");
  const numbers = await picker2.locator(".drumgrid-pick .drumgrid-lane-midi").allTextContents();
  await page.keyboard.press("Escape");
  return numbers;
}
/** #338, point 2: no two lanes show the same name and number; "Add lane" offers no note that
 * has a lane, and each note once (a note sounds the same whichever piece it is written with). */
async function laneRules(where) {
  const labels = await laneLabels();
  check(`${where}: no two lanes show the same name and number`, new Set(labels).size === labels.length, labels);
  const numbers = await offeredNumbers();
  const shown = new Set(labels.map((l) => l.split("|")[1]));
  check(`${where}: Add lane offers no note that has a lane`, numbers.length > 0 && !numbers.some((n) => shown.has(n)), { numbers, shown: [...shown] });
  check(`${where}: Add lane offers each note once`, new Set(numbers).size === numbers.length, numbers);
}
async function openPicker(query) {
  if (!(await picker2.isVisible())) await page.locator(".drumgrid button.drumgrid-add").click();
  await picker2.locator(".drumgrid-search").fill(query);
  await page.waitForTimeout(100);
}
// Search: "tom" lists only toms; Enter adds the first and the list stays open for more.
await openPicker("tom");
const toms = await picks();
check("searching tom lists only toms", toms.length > 0 && toms.every((t) => /tom/i.test(t)), toms);
const lanesBefore = (await laneNames()).length;
await page.keyboard.press("ArrowDown");
await page.keyboard.press("Enter");
await page.waitForFunction((n) => document.querySelectorAll(".drumgrid-lane-name").length === n + 1, lanesBefore, { timeout: 5000 }).catch(() => {});
check("Enter adds the chosen tom's lane", (await laneNames()).length === lanesBefore + 1, await laneNames());
check("the picker stays open, without that tom", (await picker2.isVisible()) && (await picks()).length === toms.length - 1, await picks());
await openPicker("zzz");
check("no match says so", (await picker2.locator(".drumgrid-picks-none").count()) === 1);
await page.keyboard.press("Escape");
check("Escape closes it", !(await picker2.isVisible()));
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForFunction((n) => document.querySelectorAll(".drumgrid-lane-name").length === n, lanesBefore, { timeout: 5000 }).catch(() => {});
check("undo takes the added lane away", (await laneNames()).length === lanesBefore);
await openPicker("cowbell low");
check("Add lane shows the sound's General MIDI number", (await picker2.locator(".drumgrid-pick .drumgrid-lane-midi").first().textContent()) === "56");
await openPicker("56");
check("Add lane finds a sound by its number", (await picks()).includes("Cowbell low"), await picks());
await picker2.locator(".drumgrid-pick", { hasText: /^Cowbell low\d*$/ }).click();
await page.waitForTimeout(200);
check("Add lane shows the cowbell, without \"(hit)\"", (await laneNames()).includes("Cowbell low"), await laneNames());
check("the picker no longer offers it", !(await picks()).includes("Cowbell low"), await picks());
await page.keyboard.press("Escape");
await page.locator(".drumgrid-head", { hasText: "Cowbell low" }).hover();
await page.locator(".drumgrid-head", { hasText: "Cowbell low" }).locator(".drumgrid-hide").click();
await page.waitForFunction(() => ![...document.querySelectorAll(".drumgrid-lane-name")].some((e) => e.textContent === "Cowbell low"), null, { timeout: 5000 }).catch(() => {});
check("its x hides it again", !(await laneNames()).includes("Cowbell low"));
// The grid shows the saved lanes once the song answers: wait until it has settled.
await settle();
await page.waitForTimeout(300);

// Reordering: drag Kick above Snare; it is saved in the song (one undo step).
const head = (name) => page.locator(".drumgrid-head", { has: page.locator(".drumgrid-lane-name", { hasText: new RegExp(`^${name}$`) }) });
await head("Snare").waitFor({ state: "visible", timeout: 5000 });
const kick = await head("Kick").boundingBox();
const snare = await head("Snare").boundingBox();
const lastTwo = () => page.evaluate(() => [...document.querySelectorAll(".drumgrid-lane-name")].slice(-2).map((e) => e.textContent).join());
await page.mouse.move(kick.x + 40, kick.y + kick.height / 2);
await page.mouse.down();
await page.mouse.move(kick.x + 40, snare.y + 4, { steps: 5 });
check("while dragging, a line shows where it goes", (await page.locator(".drumgrid-head.drop-before").count()) === 1);
await page.mouse.up();
await page.waitForFunction(() => [...document.querySelectorAll(".drumgrid-lane-name")].slice(-2).map((e) => e.textContent).join() === "Kick,Snare", null, { timeout: 5000 }).catch(() => {});
check("dragging Kick above Snare reorders the lanes", (await lastTwo()) === "Kick,Snare", await laneNames());
const saved = await savedLanes();
check("the order is saved with the track", Array.isArray(saved) && saved.length === 10, saved);
// Alt+Down moves the focused lane name down.
await head("Kick").locator(".drumgrid-lane-name").focus();
await page.keyboard.press("Alt+ArrowDown");
await page.waitForFunction(() => [...document.querySelectorAll(".drumgrid-lane-name")].slice(-2).map((e) => e.textContent).join() === "Snare,Kick", null, { timeout: 5000 }).catch(() => {});
check("Alt+Down moves it back down", (await lastTwo()) === "Snare,Kick", await laneNames());
// Any lane without hits can be hidden now; Undo brings it back.
await head("Ride bell").hover();
await head("Ride bell").locator(".drumgrid-hide").click();
await page.waitForFunction(() => ![...document.querySelectorAll(".drumgrid-lane-name")].some((e) => e.textContent === "Ride bell"), null, { timeout: 5000 });
check("a standard lane without hits can be hidden", true);
check("a lane with hits has no x", (await head("Hi-hat").locator(".drumgrid-hide").count()) === 0);
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForFunction(() => [...document.querySelectorAll(".drumgrid-lane-name")].some((e) => e.textContent === "Ride bell"), null, { timeout: 5000 });
check("undo shows it again", true);
// Standard lanes: back to the default, nothing saved.
await openPicker("standard");
await picker2.locator(".drumgrid-pick", { hasText: "Standard lanes" }).click();
await page.waitForTimeout(400);
check("Standard lanes takes the saved order away", (await savedLanes()) === null && (await laneNames()).join() === standard.join(), await laneNames());

// The wheel as in the score: sideways; with Shift up and down.
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
const middle = await scroller.boundingBox();
await page.mouse.move(middle.x + middle.width / 2, middle.y + middle.height / 2);
await page.mouse.wheel(0, 300);
await page.waitForTimeout(150);
const sideways = await scroller.evaluate((e) => [e.scrollLeft, e.scrollTop]);
check("the wheel scrolls through the song", sideways[0] > 100 && sideways[1] === 0, sideways);
await page.evaluate(() => {
  const e = document.querySelector(".drumgrid-scroll");
  e.dispatchEvent(new WheelEvent("wheel", { deltaY: 300, shiftKey: true, bubbles: true, cancelable: true }));
});
await page.waitForTimeout(150);
const down = await scroller.evaluate((e) => [e.scrollLeft, e.scrollTop, e.scrollHeight - e.clientHeight]);
check("Shift+wheel scrolls up and down", down[0] === sideways[0] && (down[1] > 0 || down[2] <= 0), down);

// ---- Selection, copy and paste ----
const hitsOf = () => page.evaluate(async (t) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  return (await api.drumGrid({ track: track.id, firstBar: 0, bars: 1e6, step: [1, 16] })).hits.map((h) => `${h.bar}:${h.step}:${h.piece}`);
}, drum);
const inBar = (hits, bar, pieces) => hits.filter((h) => h.startsWith(`${bar}:`) && pieces.includes(Number(h.split(":")[2]))).map((h) => h.slice(h.indexOf(":") + 1)).sort().join();
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
await page.waitForTimeout(150);
const cellLoc = (lane, bar, stepIndex) => page.locator(`.drumgrid-cell[data-lane="${lane}"][data-bar="${bar}"][data-step="${stepIndex}"]`);
async function dragCells(from, to) {
  const a = await from.boundingBox();
  const b = await to.boundingBox();
  await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 8 });
  await page.mouse.up();
  await page.waitForTimeout(100);
}
// Click, then Shift+click: everything between is selected; no hit changes.
const beforeShift = await hitsOf();
await cellLoc("p2", 0, 2).click();
await cellLoc("p1", 0, 9).click({ modifiers: ["Shift"] });
await page.waitForTimeout(150);
const selBox = await page.locator(".drumgrid-selection").boundingBox();
const c1 = await cellLoc("p2", 0, 2).boundingBox();
const c2 = await cellLoc("p1", 0, 9).boundingBox();
check("Shift+click selects from the focused tile to the clicked one", selBox && Math.abs(selBox.x - c1.x) < 4 && Math.abs(selBox.x + selBox.width - (c2.x + c2.width)) < 4 && Math.abs(selBox.y + selBox.height - (c2.y + c2.height)) < 4, { selBox, c1, c2 });
check("and sets no hit", (await hitsOf()).join() === beforeShift.join());
await page.keyboard.press("Escape");

// Hi-hat (p2) and snare (p1) of bar 1 into bar 2 (both in view).
const start = await hitsOf();
await dragCells(cellLoc("p2", 0, 0), cellLoc("p1", 0, 15));
check("dragging across cells shows a selection", (await page.locator(".drumgrid-selection").count()) === 1);
check("a drag sets no hit", (await hitsOf()).join() === start.join());
await page.keyboard.press("Control+c");
// The "copied" message can move the panel a little: wait until it is shown.
await page.waitForTimeout(400);
// Clear bar 2 the same way, then paste there.
await dragCells(cellLoc("p2", 1, 0), cellLoc("p1", 1, 15));
await page.keyboard.press("Delete");
await page.waitForTimeout(400);
check("Delete clears the selected hits", inBar(await hitsOf(), 1, [1, 2]) === "", inBar(await hitsOf(), 1, [1, 2]));
await page.keyboard.press("Control+v");
await page.waitForTimeout(500);
const pasted = await hitsOf();
check("Ctrl+V pastes bar 1's hi-hat and snare into bar 2", inBar(pasted, 1, [1, 2]) === inBar(pasted, 0, [1, 2]) && inBar(pasted, 0, [1, 2]) !== "", [inBar(pasted, 0, [1, 2]), inBar(pasted, 1, [1, 2])]);
check("the pasted area is selected", (await page.locator(".drumgrid-selection").count()) === 1);
check("the other lanes stay as they were", inBar(pasted, 1, [0, 3]) === inBar(start, 1, [0, 3]));
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForTimeout(400);
check("one undo takes the whole paste back", inBar(await hitsOf(), 1, [1, 2]) === "");
await page.keyboard.press("Control+z");
await page.waitForTimeout(400);
check("and one more the Delete", inBar(await hitsOf(), 1, [1, 2]) === inBar(start, 1, [1, 2]));
// One lane copied goes onto the lane pasted on: bar 1's hi-hat onto the ride (a new sound).
await cellLoc("p2", 0, 0).focus();
for (let k = 0; k < 15; k++) await page.keyboard.press("Shift+ArrowRight");
await page.keyboard.press("Control+c");
const kitBefore = await kitSize();
await page.keyboard.press("Escape");
check("Escape drops the selection first", (await page.locator(".drumgrid-selection").count()) === 0);
check("and the grid keeps the focus", await page.evaluate(() => document.activeElement?.classList.contains("drumgrid-cell")));
await cellLoc("m51", 1, 0).focus();
await page.keyboard.press("Control+v");
await page.waitForTimeout(500);
const rideHits = (await hitsOf()).filter((h) => h.startsWith("1:") && h.endsWith(`:${kitBefore}`)).length;
const hatHits = (await hitsOf()).filter((h) => h.startsWith("0:") && h.endsWith(":2")).length;
check("one lane pastes onto the lane pasted on, adding the ride to the kit", (await kitSize()) === kitBefore + 1 && rideHits === hatHits && hatHits > 0, { rideHits, hatHits });
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForTimeout(400);
check("undo takes the ride back", (await kitSize()) === kitBefore);

// Shift+Enter on the focused tile: an accented hit (then undone).
await cellLoc("p2", 0, 1).focus();
await page.keyboard.press("Shift+Enter");
await page.waitForFunction(() => document.querySelector('.drumgrid-cell[data-lane="p2"][data-bar="0"][data-step="1"]')?.dataset.accent === "true", null, { timeout: 5000 }).catch(() => {});
check("Shift+Enter sets an accented hit", (await cellLoc("p2", 0, 1).getAttribute("data-accent")) === "true");
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await page.waitForTimeout(300);

// The arrows move in the grid, across bar lines too.
await page.locator('.drumgrid-cell[data-lane="p1"][data-bar="1"]').last().focus();
await page.keyboard.press("ArrowRight");
await page.waitForTimeout(150);
const focused = await page.evaluate(() => {
  const e = document.activeElement;
  return e?.classList.contains("drumgrid-cell") ? [e.dataset.bar, e.dataset.step] : null;
});
check("Right from a bar's last step goes to the next bar's first", focused?.[0] === "2" && focused?.[1] === "0", focused);
await page.keyboard.press("Escape");

// A second drum track.
await page.evaluate(() => window.taktloft.editorApi.set({ addTrack: { preset: "drums", name: "Percussion" } }));
await settle();
const both = await drumTracks();
check("a second drum track exists", both.length === 2, both);
await picker.waitFor({ timeout: 5000 });
const options = await picker.locator("option").allTextContents();
check("the drop-down lists both by name", options.length === 2 && options[1] === "Percussion", options);
check("with the cursor on a guitar it shows the first drum track", (await picker.inputValue()) === String(both[0]));

// Choosing the second moves the cursor there, in the same bar.
await goTo(0, 2);
await picker.selectOption(String(both[1]));
await page.waitForFunction((t) => window.taktloft.editorApi.cursorAt()?.track === t, both[1], { timeout: 5000 });
at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
check("choosing a track moves the cursor to it in the current bar", at.track === both[1] && at.bar === 2, at);
await page.waitForFunction(() => document.querySelectorAll(".drumgrid-cell").length > 0);
check("the grid shows it", (await picker.inputValue()) === String(both[1]) && (await page.locator(".drumgrid-cell").count()) > 0);

// A full kit has two kick pieces (notes 35 and 36): the Kick lane takes the one with hits.
await page.evaluate(async (t) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  const kick35 = track.drumPieces.findIndex((p) => p.midi === 35);
  const g = await api.drumGrid({ track: track.id, firstBar: 0, bars: 1, step: [1, 16] });
  await api.setDrumHit({ track: track.id, bar: g.bars[0].id, step: [1, 16], index: 0, piece: kick35, hit: { dynamic: "mf", accent: false } });
}, both[1]);
await settle();
await scroller.evaluate((e) => (e.scrollLeft = 0));
await page.waitForFunction(() => document.querySelector('.drumgrid-cell[aria-pressed="true"]') !== null, null, { timeout: 5000 });
const kickLanes = await page.locator(".drumgrid-head").evaluateAll((hs) => hs.filter((h) => /kick/i.test(h.textContent)).map((h) => [h.textContent, h.dataset.lane]));
const kick35 = await page.evaluate(async (t) => (await window.taktloft.editorApi.inspectTrackBar(t, 0)).track.drumPieces.findIndex((p) => p.midi === 35), both[1]);
check("the Kick lane is the kick piece with hits, no second kick lane", kickLanes.length === 1 && kickLanes[0][1] === `p${kick35}`, kickLanes);
check("the Kick lane shows its note, 35", kickLanes[0]?.[0].includes("35"), kickLanes);
await laneRules("a full kit");
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await settle();

// The drop-down follows the cursor.
await goTo(both[0], 1);
await page.waitForFunction((v) => document.querySelector(".drumgrid select.drumgrid-track")?.value === v, String(both[0]), { timeout: 5000 });
check("moving the cursor to another drum track changes the drop-down", true);
await goTo(0, 1);
await page.waitForTimeout(300);
check("a guitar track leaves the choice as it was", (await picker.inputValue()) === String(both[0]));

// Back to one.
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Control+z");
await settle();
await page.waitForFunction(() => window.taktloft.app.state.song.tracks.filter((t) => t.instrument === 1).length === 1, null, { timeout: 5000 }).catch(() => {});
const left = await drumTracks();
check("undo removes the extra track and the drop-down goes", left.length === 1 && (await picker.count()) === 0, left);

// A kit with duplicate pieces (#338, point 2): Guitar Pro kits can have two pieces with one note
// and different names (a crash's hit and its choke, say), and two kicks (35 and 36). The grid's
// answer is changed to such a kit. Each piece with hits keeps its own lane; no two lanes show the
// same name and number, and "Add lane" offers no note that has a lane.
{
  await page.route("**/api/drums", async (route) => {
    const response = await route.fetch();
    const g = await response.json();
    const add = (piece, changes, step) => {
      const index = g.pieces.length;
      g.pieces.push({ ...piece, index, ...changes });
      if (step !== undefined) g.hits.push({ bar: 0, step, piece: index, voice: 0, dynamic: "mf", accent: false, note: "0:0" });
    };
    const crash = g.pieces.find((p) => p.midi === 49);
    const snare = g.pieces.find((p) => p.midi === 38);
    const kick = g.pieces.find((p) => p.midi === 35 || p.midi === 36);
    // The same note, another name, with a hit: a lane of its own.
    if (crash) add(crash, { name: "Crash medium (choke)" }, 6);
    // Twice the same note and the same name, with hits: the names would be the same.
    if (crash) add(crash, {}, 10);
    if (crash) add(crash, {}, 12);
    // The same note as the Snare lane, without hits: not offered.
    if (snare) add(snare, { name: "Snare (rim)" });
    // The other kick, with a hit, under the same name.
    if (kick) add(kick, { midi: kick.midi === 35 ? 36 : 35 }, 2);
    await route.fulfill({ response, json: g });
  });
  const steps = page.locator(".drumgrid-toolbar select:not(.drumgrid-track), .drumgrid select:not(.drumgrid-track)").first();
  await steps.selectOption("8");
  await steps.selectOption("16");
  await scroller.evaluate((e) => (e.scrollLeft = 0));
  await page.waitForTimeout(500);
  const labels = await laneLabels();
  const crashes = labels.filter((l) => l.endsWith("|49"));
  check("each crash piece with hits has a lane, under its own name", crashes.length === 4 && new Set(crashes).size === 4, crashes);
  const kicks = labels.filter((l) => /\|3[56]$/.test(l)).map((l) => l.split("|")[1]).sort();
  check("the two kicks have a lane each, told apart by their numbers", kicks.join() === "35,36", labels);
  await laneRules("a kit with duplicate pieces");
  await page.unroute("**/api/drums");
}

if (process.env.SHOT) {
  await goTo(drums[0], 1);
  await page.waitForTimeout(500);
  await page.locator('.tl-panel[data-panel="drumgrid"]').screenshot({ path: process.env.SHOT });
}

check("no page errors", errors.length === 0, errors);
await browser.close();
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed}/${results.length} passed`);
process.exit(failed ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
