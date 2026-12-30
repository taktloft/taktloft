// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Several songs in one window, one per tab: New song, switching (each song keeps its view,
// its edits and its mixer), copying from one song into another, moving and closing tabs (with
// the unsaved-changes prompt), and all tabs coming back after a restart. Starts its own
// `tools/devserver` with a session folder.
//
//   node scripts/tabs.mjs [PORT]
//
// Environment: DEVSERVER (default: the newer of target/release and target/debug), CHROMIUM.

import { spawn } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { devserverBinary, fileChoosers, launchBrowser } from "./browser.mjs";

const port = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 8437);
const root = resolve(import.meta.dirname, "../..");
const devserver = devserverBinary(root);
const work = mkdtempSync(join(tmpdir(), "taktloft-tabs-"));
const sessionDir = join(work, "session");
const fixture = join(root, "crates/io-gp/tests/alphatab/gp/drum-tabs.gp");
const url = `http://127.0.0.1:${port}/`;

let server;
// However the script ends, the devserver it started doesn't stay behind on its port.
process.on("exit", () => server?.kill("SIGKILL"));
function start() {
  server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist"), "--test-song", "--session-dir", sessionDir], {
    cwd: root,
    stdio: "ignore",
  });
}
async function waitForServer() {
  for (let i = 0; i < 100; i++) {
    try {
      if ((await fetch(`${url}api/song`)).ok) return;
    } catch {
      // not yet
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error("the devserver didn't start");
}
function kill() {
  server.kill("SIGKILL");
  return new Promise((r) => server.once("exit", r));
}

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

start();
await waitForServer();
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const context = await browser.newContext({ viewport: { width: 1500, height: 950 } });
await context.grantPermissions(["clipboard-read", "clipboard-write"], { origin: url });
const page = await context.newPage();
const choosers = fileChoosers(page);
page.on("pageerror", (e) => console.log("page error:", e.message));

/** Loads the page with the demo song (`?demo`), or with `restore` from the start page's
 * "Restore last session". */
async function load(restore = false) {
  await page.goto(restore ? url : `${url}?demo`);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  if (restore) {
    await page.waitForSelector("#landing-restore", { timeout: 10000 });
    await page.locator("#landing-restore").click();
  }
  await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length > 0);
  await page.waitForFunction(() => window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
}
const settle = () => page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
/** The tabs as the strip shows them. */
const tabs = () =>
  page.evaluate(() =>
    [...document.querySelectorAll("#song-tabs [role=tab]")].map((t) => ({
      id: t.dataset.song,
      name: t.querySelector(".song-tab-name").textContent,
      active: t.getAttribute("aria-selected") === "true",
      dirty: t.dataset.dirty === "true",
    })),
  );
const active = async () => (await tabs()).find((t) => t.active);
/** Waits until the song `id` is in front and its first page is drawn. */
async function inFront(id) {
  await page.waitForFunction(
    (id) => document.querySelector("#song-tabs [aria-selected=true]")?.dataset.song === id && window.taktloft.view.system !== null,
    id,
    { timeout: 10000 },
  );
  await page.waitForTimeout(300);
  await settle();
}
const trackCount = () => page.evaluate(() => window.taktloft.view.system?.tracks.length ?? 0);
const zoom = () => page.evaluate(() => window.taktloft.view.zoom);
/** The frets of the first track's notes in bar `column`. */
const frets = (column) =>
  page.evaluate(
    (column) =>
      window.taktloft.view
        .beatsWithNotes()
        .filter((b) => b.column === column && b.beat.staff === 0)
        .map((b) => b.note.fret),
    column,
  );
/** Types a fret at the end of the first bar of the first staff. */
async function typeInFirstBar(fret) {
  await page.evaluate(() => {
    const v = window.taktloft.view;
    v.setCursor(v.endSlot(v.columns.get(0), 0, 0, 0));
  });
  await page.keyboard.press(String(fret));
  await settle();
}
/** Whether the inspector shows "Demo" as the song's title (within 3 s). The title is an input
 * on the Edit panel's Song tab; the other tabs have none, so the Song tab comes first. */
async function inspectorShowsDemo(wanted) {
  await page.locator('.edit-tabs [data-tab="song"]').click();
  return page
    .waitForFunction(
      (wanted) =>
        [...(document.querySelector('.tl-panel[data-panel="inspector"]')?.querySelectorAll("input") ?? [])].some((i) => i.value === "Demo") === wanted,
      wanted,
      { timeout: 3000 },
    )
    .then(() => true)
    .catch(() => false);
}
const mixerVolume = async () => (await (await fetch(`${url}api/mixer`)).json()).tracks[0].volume;

// ---- One tab at start; New song ------------------------------------------------------------------
await load();
let list = await tabs();
check("the demo starts in a tab of its own", list.length === 1 && list[0].name === "Demo", list);
const demo = list[0].id;
await page.locator("#score").click({ position: { x: 5, y: 5 } });
// The cursor on the demo's first beat (the inspector shows the song's title while it's there).
await page.evaluate(() => {
  const v = window.taktloft.view;
  const t = v.beatsWithNotes()[0];
  v.setCursor(v.cursorOn(v.columns.get(t.column), t.beat, t.note.string));
});
await page.evaluate(() => window.taktloft.view.setZoom(1.5));
const demoZoom = await zoom();
await fetch(`${url}api/mixer?track=0&volume=-12`, { method: "POST" });

const demoView = await page.evaluate(() => window.taktloft.view.generation);
await page.locator("#new-song").click();
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2);
const blank = (await active()).id;
await inFront(blank);
list = await tabs();
check("+ opens a new song after the demo, in front", list.length === 2 && list[1].id === blank && list[1].active, list);
check("the new song is called Untitled", list[1].name === "Untitled", list[1]);
check("it has one guitar track", (await trackCount()) === 1);
check("the cursor is in its first bar", await page.evaluate(() => window.taktloft.view.cursor?.column === 0));
check("the inspector shows the new song", await inspectorShowsDemo(false));
check("its mixer is its own", (await mixerVolume()) !== -12, await mixerVolume());
await typeInFirstBar(5);
check("typing works in the new song", (await frets(0))[0] === 5, await frets(0));
await page.waitForFunction(() => document.querySelector("#song-tabs [aria-selected=true]").dataset.dirty === "true");
check("its tab shows the unsaved mark", (await active()).dirty);
await page.evaluate(() => window.taktloft.view.setZoom(0.8));
const blankZoom = await zoom();

// ---- Switching keeps each song's view, edits and mixer -------------------------------------------
await page.locator(`#song-tabs [data-song="${demo}"]`).click();
await inFront(demo);
check("clicking a tab brings its song to the front", (await trackCount()) === 4);
check(
  "its view comes back as it was kept, not laid out and sent again",
  await page.evaluate((kept) => window.taktloft.view.generation === kept && window.taktloft.view.columns.size === window.taktloft.view.offsets.length - 1, demoView),
);
check("the inspector follows", await inspectorShowsDemo(true));
check("the demo's zoom came back", Math.abs((await zoom()) - demoZoom) < 1e-6, [await zoom(), demoZoom]);
check("the demo's mixer came back", (await mixerVolume()) === -12, await mixerVolume());
check("the other tab keeps its mark", (await tabs())[1].dirty);

// Copy the demo's first bar of guitar 1, paste it into the new song's second bar.
await page.evaluate(() => {
  const v = window.taktloft.view;
  v.selectBars(0, 0);
});
const source = await frets(0);
await page.keyboard.press("Control+c");
await page.waitForFunction(() => /copied/.test([...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")), null, { timeout: 10000 });

await page.keyboard.press("Control+PageDown");
await inFront(blank);
check("Ctrl+Page down goes to the next tab", (await trackCount()) === 1);
check("the new song's zoom came back", Math.abs((await zoom()) - blankZoom) < 1e-6, [await zoom(), blankZoom]);
check("its edit is still there", (await frets(0))[0] === 5, await frets(0));
await page.evaluate(() => {
  const v = window.taktloft.view;
  v.setCursor(v.endSlot(v.columns.get(1), 0, 0, 0));
});
await page.keyboard.press("Control+v");
await page.waitForTimeout(500);
await settle();
const pasted = await frets(1);
check("what was copied in one song pastes into another", pasted.length > 0 && pasted.join() === source.join(), { pasted, source });

// ---- Opening a file opens one more tab; the same file again just comes to the front --------------
const chooser = choosers.next();
await page.keyboard.press("Control+o");
await (await chooser).setFiles(fixture);
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 3, null, { timeout: 10000 });
const imported = (await active()).id;
await inFront(imported);
list = await tabs();
check("an opened file gets a tab after the one in front", list[2].id === imported && list[2].name === "drum-tabs.gp", list);
// The UI sends the metronome's level to the engine a moment after a song opens; that is the
// user's setting, not an edit of the song (#462).
await page.waitForTimeout(2000);
const openedSong = await (await fetch(`${url}api/song`)).json();
check("an opened file that was not touched has no unsaved mark", !(await active()).dirty && openedSong.dirty === false, { tab: await active(), dirty: openedSong.dirty });
await page.keyboard.press("Control+PageUp");
await inFront(blank);
const again = choosers.next();
await page.keyboard.press("Control+o");
await (await again).setFiles(fixture);
await inFront(imported);
check("opening it again brings its tab to the front", (await tabs()).length === 3);

// ---- Moving a tab ------------------------------------------------------------------------------------
await page.locator(`#song-tabs [data-song="${imported}"]`).dragTo(page.locator(`#song-tabs [data-song="${demo}"]`), {
  targetPosition: { x: 4, y: 8 },
});
await page.waitForFunction((id) => document.querySelector("#song-tabs [role=tab]").dataset.song === id, imported, { timeout: 5000 }).catch(() => undefined);
list = await tabs();
check("dragging a tab moves it", list.map((t) => t.id).join() === [imported, demo, blank].join(), list);

// ---- Closing: a clean tab closes, an unsaved one asks -------------------------------------------------
await page.locator(`#song-tabs [data-song="${blank}"] .song-tab-close`).click();
await page.waitForSelector("#unsaved");
check("closing an unsaved song asks", (await page.locator("#unsaved button").count()) === 3);
check("the song comes to the front for that", (await active()).id === blank);
await page.locator("#unsaved button[data-choice=cancel]").click();
await page.waitForTimeout(300);
check("cancel keeps the tab", (await tabs()).length === 3);
await page.locator(`#song-tabs [data-song="${blank}"] .song-tab-close`).click();
await page.waitForSelector("#unsaved");
await page.locator("#unsaved button[data-choice=discard]").click();
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2);
list = await tabs();
await inFront(list.find((t) => t.active).id);
check("discarding closes it; the tab on its left comes to the front", (await active()).id === demo, list);
await page.locator(`#song-tabs [data-song="${imported}"] .song-tab-close`).click();
const closed = await page
  .waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 1, null, { timeout: 5000 })
  .then(() => true)
  .catch(() => false);
check("a clean tab in the back closes without asking", closed && !(await page.$("#unsaved")) && (await active()).id === demo);

// ---- Keyboard: Ctrl+N, Ctrl+W ------------------------------------------------------------------------
await page.keyboard.press("Control+n");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2);
const second = (await active()).id;
await inFront(second);
check("Ctrl+N starts a new song", (await trackCount()) === 1);
await page.keyboard.press("Control+w");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 1);
await inFront(demo);
check("Ctrl+W closes an unchanged song without asking", !(await page.$("#unsaved")) && (await active()).id === demo);

// ---- Ctrl+Shift+T reopens closed tabs, newest first; Ctrl+T is a second Ctrl+N (#705) ---------------
// Closed so far: the imported file (a clean tab in the back, first in the row); the new songs
// have no file and are not remembered.
await page.keyboard.press("Control+Shift+T");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2, null, { timeout: 10000 });
// The tab goes back to its old place a moment after it opened.
await page
  .waitForFunction(() => document.querySelector("#song-tabs [role=tab] .song-tab-name")?.textContent === "drum-tabs.gp", null, { timeout: 5000 })
  .catch(() => undefined);
list = await tabs();
await inFront(list.find((t) => t.active).id);
check("Ctrl+Shift+T reopens the closed file in its old place, in front", list[0].name === "drum-tabs.gp" && list[0].active, list);
await page.keyboard.press("Control+Shift+T");
await page.waitForFunction(() => /No closed song|Kein geschlossener/.test(document.getElementById("status")?.textContent ?? ""), null, { timeout: 5000 }).catch(() => undefined);
check("pressed again with nothing left, it does nothing", (await tabs()).length === 2);
await page.keyboard.press("Control+t");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 3);
await inFront((await active()).id);
check("Ctrl+T starts a new song like Ctrl+N", (await trackCount()) === 1 && (await active()).name === "Untitled", await tabs());
await page.keyboard.press("Control+w");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2);
await inFront((await active()).id);
const fileTab = (await tabs()).find((t) => t.name === "drum-tabs.gp").id;
await page.locator(`#song-tabs [data-song="${fileTab}"]`).click();
await inFront(fileTab);
await page.keyboard.press("Control+w");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 1);
await inFront(demo);
await page.keyboard.press("Control+Shift+T");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2, null, { timeout: 10000 });
await page
  .waitForFunction(() => document.querySelector("#song-tabs [role=tab] .song-tab-name")?.textContent === "drum-tabs.gp", null, { timeout: 5000 })
  .catch(() => undefined);
check("the song with a file comes back", (await tabs())[0]?.name === "drum-tabs.gp", await tabs());
await inFront((await active()).id);
await page.keyboard.press("Control+Shift+T");
await page.waitForTimeout(500);
check("the new songs closed before it are not remembered", (await tabs()).length === 2, await tabs());
await page.keyboard.press("Control+w");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 1);
await inFront(demo);

// ---- All tabs come back after a restart --------------------------------------------------------------
await page.keyboard.press("Control+n");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2);
const third = (await active()).id;
await inFront(third);
await typeInFirstBar(7);
await page.locator(`#song-tabs [data-song="${demo}"]`).click();
await inFront(demo);
await page.waitForTimeout(1500);
const before = await tabs();
await kill();
start();
await waitForServer();
await load(true);
const after = await tabs();
check(
  "after a restart the tabs are back in order, with the same one in front",
  after.map((t) => `${t.id}${t.active}`).join() === before.map((t) => `${t.id}${t.active}`).join(),
  { before, after },
);
// The restored view is applied after the tabs show.
await page.waitForFunction((wanted) => Math.abs(window.taktloft.view.zoom - wanted) < 1e-6, demoZoom, { timeout: 10000 }).catch(() => undefined);
check("the demo's view came back with it", Math.abs((await zoom()) - demoZoom) < 1e-6, await zoom());
check("the unsaved new song is marked", after.find((t) => t.id === third)?.dirty === true, after);
await page.locator(`#song-tabs [data-song="${third}"]`).click();
await inFront(third);
check("and its edit is back", (await frets(0))[0] === 7, await frets(0));

// ---- The last tab closed: the start page ----------------------------------------------------------------
// The demo's mixer was changed: it asks too.
await page.locator(`#song-tabs [data-song="${demo}"] .song-tab-close`).click();
await page.waitForSelector("#unsaved");
await page.locator("#unsaved button[data-choice=discard]").click();
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 1);
await inFront(third);
await page.locator(`#song-tabs [data-song="${third}"] .song-tab-close`).click();
await page.waitForSelector("#unsaved");
await page.locator("#unsaved button[data-choice=discard]").click();
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 0);
await page.waitForSelector("#landing:not([hidden])", { timeout: 5000 });
check("closing the last song shows the start page", (await tabs()).length === 0);

await browser.close();
await kill();
const failed = results.filter((r) => !r.ok);
console.log(`${results.length - failed.length} of ${results.length} passed`);
process.exit(failed.length === 0 ? 0 : 1);
