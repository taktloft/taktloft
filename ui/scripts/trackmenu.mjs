// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The track overview's ways to change the track list (#575): the "+ Add track" button, the
// context menu of a track's name (add below, add above, move up, move down, change instrument,
// remove), the same actions in the search (Ctrl+K), and the tooltip with a bar's number. Uses
// the demo song's four tracks and checks the order of the tracks after each action, the dimmed
// entries at the ends, that the cursor follows a moved track, and that one Undo takes each
// change back. Needs `tools/devserver` with the demo song; start a fresh one for it (one that
// has served a session restores that song).
//
//   node scripts/trackmenu.mjs [URL]
//
// Not part of `build.sh uitest`; run it after touching the overview (`npm run test:trackmenu`).

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const dialog = page.locator("dialog.add-track");
const menu = page.locator(".ov-menu");
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const focusScore = () => page.evaluate(() => document.getElementById("score").focus());
const names = () => page.evaluate(() => window.taktloft.app.state.song.tracks.map((t) => t.name));
const cursorTrack = () => page.evaluate(() => window.taktloft.editorApi.cursorAt()?.track);
const nameButton = (track) => page.locator(".ov-track .ov-name").nth(track);
/** Waits until the overview lists `count` tracks (it reads the engine again after an edit). */
const overviewRows = (count) => poll(async () => (await page.locator(".ov-track").count()) === count, { timeout: 10000 });
const undo = async () => {
  await focusScore();
  await page.keyboard.press("Control+z");
  await settle();
};
/** Right-clicks a track's name and returns the menu's entries: [action, label, disabled]. */
async function openMenu(track) {
  await nameButton(track).click({ button: "right" });
  await menu.waitFor({ timeout: 5000 });
  return menu.locator("button").evaluateAll((all) => all.map((b) => [b.dataset.action, b.textContent, b.disabled]));
}
/** Chooses an entry of the open menu. */
const choose = (action) => menu.locator(`[data-action="${action}"]`).click();
/** Enter in the open Add track dialog adds the track it starts on. */
async function addInDialog() {
  await dialog.waitFor({ timeout: 5000 });
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => !document.querySelector("dialog.add-track"), null, { timeout: 20000 });
  await settle();
}

const start = await names();
check(start.length >= 3, `the demo has tracks (${start.length})`, start);
const last = start.length - 1;
await overviewRows(start.length);

// ---- The bars say their number ------------------------------------------------------------------

const titles = await page.locator(".ov-track").first().locator(".ov-cell").evaluateAll((cells) => cells.slice(0, 12).map((c) => c.title));
check(titles[0] === "Bar 1" && titles[4] === "Bar 5" && titles[11] === "Bar 12", "a bar's tooltip is its number", titles);
const lastRowTitle = await page.locator(".ov-track").nth(last).locator(".ov-cell").nth(2).getAttribute("title");
check(lastRowTitle === "Bar 3", "on every track's row", lastRowTitle);

// ---- The button in the corner ---------------------------------------------------------------------

const button = page.locator(".ov-corner .ov-add-track");
check((await button.textContent()) === "+ Add track", "the corner has the + Add track button");
await button.click();
await dialog.waitFor({ timeout: 5000 });
check((await page.locator("#add-track-title").textContent()) === "Add track", "it opens the Add track dialog");
await page.keyboard.press("Escape");
await dialog.waitFor({ state: "detached", timeout: 5000 });
check(JSON.stringify(await names()) === JSON.stringify(start), "closing the dialog changes nothing");

await button.click();
await addInDialog();
let now = await names();
check(now.length === start.length + 1 && JSON.stringify(now.slice(0, start.length)) === JSON.stringify(start), "the button adds a track at the end", now);
await overviewRows(start.length + 1);
await undo();
check(JSON.stringify(await names()) === JSON.stringify(start), "Undo takes it away");
await overviewRows(start.length);

// ---- The menu of a track's name -----------------------------------------------------------------------

let entries = await openMenu(1);
check(
  JSON.stringify(entries.map((e) => e.slice(0, 2))) ===
    JSON.stringify([
      ["addBelow", "Add track below this track"],
      ["addAbove", "Add track above this track"],
      ["moveUp", "Move track up"],
      ["moveDown", "Move track down"],
      ["changeInstrument", "Change instrument…"],
      ["remove", "Remove track"],
    ]),
  "a right-click on a name opens the six entries",
  entries,
);
check(entries.every((e) => e[2] === false), "none is dimmed on a track in the middle", entries);
await page.keyboard.press("Escape");
await menu.waitFor({ state: "detached", timeout: 5000 });
check(JSON.stringify(await names()) === JSON.stringify(start), "Esc closes it and changes nothing");

entries = await openMenu(0);
check(entries.find((e) => e[0] === "moveUp")[2] === true && entries.find((e) => e[0] === "moveDown")[2] === false, "the first track can't move up", entries);
await page.keyboard.press("Escape");
entries = await openMenu(last);
check(entries.find((e) => e[0] === "moveDown")[2] === true && entries.find((e) => e[0] === "moveUp")[2] === false, "the last track can't move down", entries);
await page.keyboard.press("Escape");
await menu.waitFor({ state: "detached", timeout: 5000 });

// The keyboard: the context-menu key and Shift+F10 make the browser send a "contextmenu" event
// without a pointer position (a script's key presses don't, so the event is sent by hand); the
// arrows choose, Escape closes.
await nameButton(1).focus();
await nameButton(1).evaluate((el) => el.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true })));
await menu.waitFor({ timeout: 5000 });
const box = await menu.boundingBox();
const nameBox = await nameButton(1).boundingBox();
check(Math.abs(box.x - nameBox.x) < 8 && box.y >= nameBox.y + nameBox.height - 2, "from the keyboard it opens under the name", [box, nameBox]);
check((await page.evaluate(() => document.activeElement?.dataset.action)) === "addBelow", "with the first entry focused");
await page.keyboard.press("ArrowUp");
check((await page.evaluate(() => document.activeElement?.dataset.action)) === "remove", "the arrows wrap around");
await page.keyboard.press("Escape");
await menu.waitFor({ state: "detached", timeout: 5000 });

// Add track below track 1: the new one is the third.
await openMenu(1);
await choose("addBelow");
await addInDialog();
now = await names();
check(now.length === start.length + 1 && now[0] === start[0] && now[1] === start[1] && now[3] === start[2], "Add track below puts the new track right under the second", now);
check((await cursorTrack()) === 2, "the cursor is on the new track", await cursorTrack());
await undo();
check(JSON.stringify(await names()) === JSON.stringify(start), "Undo takes it away");

// Add track above track 0: the new one is the first.
await overviewRows(start.length);
await openMenu(0);
await choose("addAbove");
await addInDialog();
now = await names();
check(now.length === start.length + 1 && JSON.stringify(now.slice(1)) === JSON.stringify(start), "Add track above the first puts the new track first", now);
check((await cursorTrack()) === 0, "the cursor is on the new track", await cursorTrack());
await undo();
check(JSON.stringify(await names()) === JSON.stringify(start), "Undo takes it away");

// Move down and up.
await overviewRows(start.length);
await openMenu(0);
await choose("moveDown");
await poll(async () => (await names())[0] === start[1], { timeout: 10000 }).catch(() => undefined);
now = await names();
check(now[0] === start[1] && now[1] === start[0] && now[2] === start[2], "Move track down swaps it with the next", now);
check((await cursorTrack()) === 1, "the cursor stays on the moved track", await cursorTrack());
await openMenu(1);
await choose("moveUp");
await poll(async () => (await names())[0] === start[0], { timeout: 10000 }).catch(() => undefined);
check(JSON.stringify(await names()) === JSON.stringify(start), "Move track up puts it back", await names());
await undo();
now = await names();
check(now[0] === start[1] && now[1] === start[0], "one Undo takes back the move", now);
await undo();
check(JSON.stringify(await names()) === JSON.stringify(start), "and one more takes back the first", await names());

// Remove.
await overviewRows(start.length);
await openMenu(1);
await choose("remove");
await poll(async () => (await names()).length === start.length - 1, { timeout: 10000 }).catch(() => undefined);
now = await names();
check(now.length === start.length - 1 && !now.includes(start[1]), "Remove track takes the track out", now);
await overviewRows(start.length - 1);
await undo();
check(JSON.stringify(await names()) === JSON.stringify(start), "Undo brings it back", await names());

// Change instrument opens its dialog on the right-clicked track.
await overviewRows(start.length);
await openMenu(1);
await choose("changeInstrument");
await dialog.waitFor({ timeout: 5000 });
check((await page.locator("#add-track-title").textContent()) === "Change instrument", "Change instrument opens the dialog");
check((await page.locator("#add-track-name").inputValue()) === start[1], "on the track that was clicked", await page.locator("#add-track-name").inputValue());
await page.keyboard.press("Escape");
await dialog.waitFor({ state: "detached", timeout: 5000 });

// ---- The search finds them -------------------------------------------------------------------------------

const results = page.locator(".search-result");
async function search(text) {
  await focusScore();
  await page.keyboard.press("Control+k");
  await page.locator("#search-input").waitFor({ timeout: 5000 });
  await page.keyboard.type(text);
  await poll(async () => (await results.count()) > 0, { timeout: 5000 });
  return results.evaluateAll((all) => all.map((r) => r.querySelector(".search-result-label")?.textContent ?? ""));
}
for (const [text, word] of [
  ["add track below", "below"],
  ["add track above", "above"],
  ["move track up", "up"],
  ["move track down", "down"],
  ["remove track", "Remove"],
  ["change instrument", "instrument"],
]) {
  const found = await search(text);
  check(found.some((label) => label.toLowerCase().includes(word.toLowerCase())), `Ctrl+K "${text}" finds it`, found);
  await page.keyboard.press("Escape");
}

// The commands act on the track at the cursor.
await page.evaluate(() => window.taktloft.editorApi.goTo(1, 0));
await search("move track down");
await page.keyboard.press("Enter");
await poll(async () => (await names())[1] === start[2], { timeout: 10000 }).catch(() => undefined);
now = await names();
check(now[1] === start[2] && now[2] === start[1], "Ctrl+K, Move track down moves the track at the cursor", now);
await undo();
await page.evaluate(() => window.taktloft.editorApi.goTo(1, 0));
await search("remove track");
await page.keyboard.press("Enter");
await poll(async () => (await names()).length === start.length - 1, { timeout: 10000 }).catch(() => undefined);
now = await names();
check(now.length === start.length - 1 && !now.includes(start[1]), "Ctrl+K, Remove track removes the track at the cursor", now);
await undo();
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await search("add track above");
await page.keyboard.press("Enter");
await addInDialog();
now = await names();
check(now.length === start.length + 1 && JSON.stringify(now.slice(1)) === JSON.stringify(start), "Ctrl+K, Add track above adds above the track at the cursor", now);
await undo();

// ---- A track keeps its mixer settings when tracks change places (#579) --------------------------------

const get = async (path) => (await fetch(new URL(path, url))).json();
const volumes = async () => (await get("api/mixer")).tracks.map((t) => t.volume);
const uiVolumes = () => page.evaluate(() => window.taktloft.app.state.mixer.tracks.map((t) => t.volume));
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const becomes = async (want, read = volumes) => {
  await poll(async () => same(await read(), want), { timeout: 10000 }).catch(() => undefined);
  return read();
};
await page.evaluate(() => {
  window.taktloft.app.actions.setMix(0, { volume: -12 });
  window.taktloft.app.actions.setMix(2, { volume: -6 });
});
const base = start.map((_, i) => (i === 0 ? -12 : i === 2 ? -6 : 0));
check(same(await becomes(base), base), "the first track is at -12 dB and the third at -6 dB", await volumes());

await overviewRows(start.length);
await openMenu(0);
await choose("moveDown");
const moved = [base[1], base[0], ...base.slice(2)];
check(same(await becomes(moved), moved), "Move track down: the volume goes with the track", await volumes());
check(same(await becomes(moved, uiVolumes), moved), "and the mixer strips show it", await uiVolumes());
await undo();
check(same(await becomes(base), base), "Undo gives each track its volume back", await volumes());

await openMenu(1);
await choose("addAbove");
await addInDialog();
// The new track is track 1: the first keeps its volume, the ones that were below move down.
const above = [base[0], 0, ...base.slice(1)];
check(same(await becomes(above), above), "Add track above the second: the tracks keep their volumes", await volumes());
await undo();
check(same(await becomes(base), base), "Undo takes the new track away and leaves the others as they were", await volumes());

await overviewRows(start.length);
await openMenu(0);
await choose("remove");
const without = base.slice(1);
check(same(await becomes(without), without), "Remove track from the front: the others keep theirs", await volumes());
await undo();
check(same(await becomes(base), base), "Undo brings the track back with its volume", await volumes());

// With the SoundFont the demo's tracks have amps (crunch, crunch, bass) and sounds: they go with
// their tracks too.
const loaded = (await get("api/sounds/presets").catch(() => ({ presets: [] }))).presets ?? [];
if (loaded.length === 0) {
  console.log("skip the amps: needs `tools/devserver --soundfont <MuseScore_General.sf3>`");
} else {
  const amps = async () => (await get("api/inserts")).tracks.map((t) => t.map((i) => i.amp?.preset ?? i.name).join());
  const sounds = async () => (await get("api/sounds")).tracks.map((t) => t.choice);
  await overviewRows(start.length);
  const ampsBefore = await amps();
  const soundsBefore = await sounds();
  const bass = ampsBefore.indexOf("bass");
  check(bass > 0, "a track has the bass amp", ampsBefore);
  await openMenu(bass);
  await choose("moveUp");
  const swapped = [...ampsBefore];
  [swapped[bass - 1], swapped[bass]] = [swapped[bass], swapped[bass - 1]];
  check(same(await becomes(swapped, amps), swapped), "Move track up: the amp goes with the track", await amps());
  check(same(await sounds(), soundsBefore), "the sounds stay the ones the tracks had", await sounds());
  await undo();
  check(same(await becomes(ampsBefore, amps), ampsBefore), "Undo gives the amps back", await amps());
}

check(errors.length === 0, "no script errors", errors);
await browser.close();
if (failed > 0) {
  console.log(`${failed} check(s) failed`);
  process.exit(1);
}
console.log("trackmenu.mjs: all checks passed");
