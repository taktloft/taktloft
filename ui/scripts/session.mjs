// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Saving, the unsaved-changes mark and prompt, and session restore (ADR 0007). Starts its own
// `tools/devserver` with a session folder, kills it and starts it again.
//
//   node scripts/session.mjs [PORT]
//
// The last part is the update restart (#661): the devserver pretends to update (`--fake-updates`)
// and, with a session folder, ends the way the app does when it installs (the songs close keeping
// their unsaved changes, the program exits); the next start opens the songs by itself.
//
// Environment: DEVSERVER (default: the newer of target/release and target/debug), CHROMIUM.

import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, copyFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { devserverBinary, fileChoosers, launchBrowser } from "./browser.mjs";

const port = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 8436);
const root = resolve(import.meta.dirname, "../..");
const devserver = devserverBinary(root);
const work = mkdtempSync(join(tmpdir(), "taktloft-session-"));
const sessionDir = join(work, "session");
const saveDir = join(work, "saved");
const fixture = join(root, "crates/io-gp/tests/alphatab/gp/drum-tabs.gp");
const url = `http://127.0.0.1:${port}/`;

let server;
// However the script ends, the devserver it started doesn't stay behind on its port.
process.on("exit", () => server?.kill("SIGKILL"));
function start(extra = []) {
  server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist"), "--test-song", "--session-dir", sessionDir, "--save-dir", saveDir, ...extra], {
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
const context = await browser.newContext({ viewport: { width: 1500, height: 950 }, acceptDownloads: true });
const page = await context.newPage();
const choosers = fileChoosers(page);
page.on("pageerror", (e) => console.log("page error:", e.message));

/** Loads the page: with the demo song at first (`?demo`; a reload keeps the open songs), or
 * after a restart with `restore`, from the start page's "Restore last session". */
async function load(restore = false) {
  await page.goto(restore ? url : `${url}?demo`);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  if (!restore) return;
  await page.waitForSelector("#landing-restore", { timeout: 10000 });
  check("after a restart the start page offers the last session", true);
  await page.locator("#landing-restore").click();
  await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length > 0, null, { timeout: 10000 });
  await page.waitForFunction(() => window.taktloft.view.allColumnsAt > 0 && window.taktloft.view.system !== null, null, { timeout: 60000 });
  await page.waitForTimeout(300);
}
const settle = () => page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
const dirty = () => page.evaluate(() => document.getElementById("title").dataset.dirty === "true");
const title = () => page.evaluate(() => document.getElementById("title").textContent);
const firstFret = () => page.evaluate(() => window.taktloft.view.beatsWithNotes()[0]?.note.fret);
const viewState = () => page.evaluate(() => window.taktloft.view.viewState());
const waitDirty = (value) => page.waitForFunction((v) => (document.getElementById("title").dataset.dirty === "true") === v, value, { timeout: 5000 });
/** Puts the cursor on the first note and types a fret. */
async function typeFret(fret) {
  await page.evaluate(() => {
    const v = window.taktloft.view;
    const t = v.beatsWithNotes()[0];
    v.setCursor(v.cursorOn(v.columns.get(t.column), t.beat, t.note.string));
  });
  await page.keyboard.press(String(fret));
  await settle();
}

// ---- A fresh start ---------------------------------------------------------------------------
await load();
check("a fresh song is not marked", !(await dirty()), await title());
const before = await firstFret();
await page.locator("#score").click({ position: { x: 5, y: 5 } });
await typeFret((before + 3) % 10);
const edited = await firstFret();
check("typing changes the note", edited !== before, { before, edited });
check("an edit marks the song unsaved", await dirty());
check("the title shows the mark", (await title()).includes("•"), await title());
check("the window title shows it too", (await page.title()).includes("•"), await page.title());

// ---- View: page mode, zoom ---------------------------------------------------------------------
await page.keyboard.press("v");
await settle();
await page.waitForFunction(() => window.taktloft.view.isPage);
await page.keyboard.press("Control+=");
await settle();
const zoomed = (await viewState()).zoom;
check("zoom changed", zoomed > 1, zoomed);
await page.waitForTimeout(1500);

// ---- Save: the first time it asks for a name -----------------------------------------------------
let prompted = null;
page.once("dialog", (dialog) => {
  prompted = dialog.message();
  void dialog.accept("my song");
});
const download = page.waitForEvent("download");
await page.keyboard.press("Control+s");
const file = await download;
check("Ctrl+S asked for a name", prompted !== null, prompted);
check("the download has the native extension", file.suggestedFilename() === "my song.tlft", file.suggestedFilename());
await waitDirty(false);
check("saving clears the mark", !(await dirty()));
const savedPath = join(saveDir, "my song.tlft");
const savedBytes = existsSync(savedPath) ? readFileSync(savedPath) : Buffer.alloc(0);
check("the file is a ZIP that starts with the mimetype entry", savedBytes.subarray(0, 4).toString("latin1") === "PK\x03\x04" && savedBytes.includes("application/x-taktloft"));
check("the title is the file name now or the song's", (await title()).length > 0);

// ---- Save again: no prompt --------------------------------------------------------------------
let asked = false;
page.on("dialog", (d) => {
  asked = true;
  void d.dismiss();
});
await typeFret((edited + 1) % 10);
await waitDirty(true);
const second = page.waitForEvent("download");
await page.keyboard.press("Control+s");
await second;
await waitDirty(false);
check("a second Ctrl+S saves without asking", !asked);
page.removeAllListeners("dialog");

// ---- Another song's file has the name (#881) ----------------------------------------------------
const other = join(saveDir, "other.tlft");
copyFileSync(savedPath, other);
const kept = readFileSync(other);
const saveAsOther = async () => {
  page.once("dialog", (d) => void d.accept("other"));
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Control+Shift+s");
  return page.waitForSelector("#replace-song", { timeout: 5000 }).then(() => true, () => false);
};
const untouched = () => readFileSync(other).equals(kept);
await typeFret((edited + 4) % 10);
check("saving as another song's file asks first", await saveAsOther());
check("and names it", /other\.tlft/.test(await page.locator("#replace-song").innerText()));
check("the focus is on the safe answer", (await page.evaluate(() => document.activeElement?.dataset.choice)) === "other");
await page.keyboard.press("Escape");
const gone = await page.waitForSelector("#replace-song", { state: "detached", timeout: 3000 }).then(() => true, () => false);
check("Escape closes the question", gone);
check("and leaves the other song alone", untouched());
check("and the song unsaved", await dirty());
await saveAsOther();
page.once("dialog", (d) => void d.accept("third"));
let written = page.waitForEvent("download");
await page.click("#replace-song [data-choice=other]");
check("Other name… asks for a name and saves there", (await written).suggestedFilename() === "third.tlft" && untouched());
await waitDirty(false);
await typeFret((edited + 5) % 10);
await waitDirty(true);
await saveAsOther();
written = page.waitForEvent("download");
await page.click("#replace-song [data-choice=replace]");
check("Replace saves there", (await written).suggestedFilename() === "other.tlft" && !untouched());
await waitDirty(false);

// ---- Reload the page: song and view come back --------------------------------------------------
await typeFret((edited + 2) % 10);
const afterEdit = await firstFret();
await waitDirty(true);
await page.waitForTimeout(1500);
const wanted = await viewState();
await load();
check("after a reload the edit is there", (await firstFret()) === afterEdit, { got: await firstFret(), afterEdit });
check("after a reload the song is still unsaved", await dirty());
const reloaded = await viewState();
check("after a reload the page view is back", reloaded.mode === "page", reloaded.mode);
check("after a reload the zoom is back", Math.abs(reloaded.zoom - wanted.zoom) < 1e-6, [reloaded.zoom, wanted.zoom]);
check("after a reload the cursor is back", reloaded.cursor !== null && reloaded.cursor.bar === wanted.cursor.bar && reloaded.cursor.beat === wanted.cursor.beat, [reloaded.cursor, wanted.cursor]);

// ---- Kill the server: the journal brings the unsaved edit back -----------------------------------
await page.waitForTimeout(1500);
await kill();
const journals = existsSync(join(sessionDir, "songs")) ? readdirSync(join(sessionDir, "songs")) : [];
check("the session folder holds the song's journal", journals.length === 1, journals);
start();
await waitForServer();
await load(true);
check("after a restart the unsaved edit is back", (await firstFret()) === afterEdit, { got: await firstFret(), afterEdit });
check("after a restart the song is marked unsaved", await dirty());
const restored = await viewState();
check("after a restart the view is back", restored.mode === "page" && Math.abs(restored.zoom - wanted.zoom) < 1e-6, restored);
check("the user is told", await page.evaluate(() => document.querySelectorAll(".message-stack .msg-text").length > 0));

// ---- Save into the same file, then it is clean -----------------------------------------------------
const third = page.waitForEvent("download");
await page.keyboard.press("Control+s");
await third;
await waitDirty(false);
check("saving a restored song clears the mark", !(await dirty()));

// ---- Opening another song opens a tab of its own; the first keeps its changes -----------------
await typeFret((afterEdit + 1) % 10);
await waitDirty(true);
const chooser = choosers.next();
await page.keyboard.press("Control+o");
await (await chooser).setFiles(fixture);
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2, null, { timeout: 10000 });
await page.waitForFunction(() => window.taktloft.view.system?.tracks.length > 0);
await page.waitForTimeout(500);
check("opening another song doesn't ask", !(await page.$("#unsaved")));
check("the other song opens in front, unchanged", !(await dirty()));
check(
  "the first song's tab keeps its unsaved mark",
  await page.evaluate(() => document.querySelector("#song-tabs [role=tab]").dataset.dirty === "true"),
);
const info = await (await fetch(`${url}api/song`)).json();
check("it is a Guitar Pro import", info.imported !== null && info.file === null, info);

// ---- A Guitar Pro import is never overwritten ------------------------------------------------------------
const fixtureBytes = readFileSync(fixture);
page.once("dialog", (dialog) => void dialog.accept("drum-tabs.gp"));
const fourth = page.waitForEvent("download");
await page.keyboard.press("Control+s");
const saved = await fourth;
check("saving an import asks for a Taktloft name", saved.suggestedFilename() === "drum-tabs.tlft", saved.suggestedFilename());
check("the Guitar Pro file was not written", !existsSync(join(saveDir, "drum-tabs.gp")));
const uploaded = join(sessionDir, "uploads", "drum-tabs.gp");
check("the imported file is unchanged", existsSync(uploaded) && readFileSync(uploaded).equals(fixtureBytes));

// ---- A clean song restarts without prompts -------------------------------------------------------------
await page.waitForTimeout(1500);
await kill();
start();
await waitForServer();
await load(true);
const info2 = await (await fetch(`${url}api/song`)).json();
check("a saved song comes back from its file", info2.file?.endsWith("drum-tabs.tlft") === true && !info2.dirty, info2);

// ---- An update restarts the app: the songs come back by themselves, with their changes (#661) --------
await kill();
start(["--fake-updates"]);
await waitForServer();
await load(true);
const tabInfo = () =>
  page.evaluate(() => [...document.querySelectorAll("#song-tabs [role=tab]")].map((t) => ({ name: t.textContent.trim(), dirty: t.dataset.dirty === "true", on: t.getAttribute("aria-selected") === "true" })));
const frontFile = async () => {
  const info = await (await fetch(`${url}api/song`)).json();
  return info.file ?? info.imported;
};
const showTab = async (index) => {
  // The view still shows the song before until the new one has arrived: wait for another
  // system, not for notes (a drum song has no fretted notes, and the song before has them).
  const before = await page.evaluateHandle(() => window.taktloft.view.system);
  await page.locator("#song-tabs [role=tab]").nth(index).click();
  await page.waitForFunction((i) => document.querySelectorAll("#song-tabs [role=tab]")[i].getAttribute("aria-selected") === "true", index, { timeout: 5000 });
  await page.waitForFunction((old) => window.taktloft.view.system !== null && window.taktloft.view.system !== old && window.taktloft.view.allColumnsAt > 0, before, { timeout: 15000 });
  await before.dispose();
  await page.waitForTimeout(1000);
};
// Both songs have unsaved changes, the second is in front.
await showTab(0);
await typeFret((await firstFret()) === 7 ? 6 : 7);
const firstSong = await firstFret();
// The second is a drum song with no fret to type: it gets a bar.
await showTab(1);
const barsOfSecond = () => page.evaluate(() => window.taktloft.view.columns.size);
const barsBefore = await barsOfSecond();
await page.locator("#score").click({ position: { x: 5, y: 5 } });
await page.keyboard.press("Control+Insert");
await settle();
await page.waitForFunction((n) => window.taktloft.view.columns.size > n, barsBefore, { timeout: 5000 });
await page.waitForTimeout(1500);
const secondSong = await barsOfSecond();
const tabsBefore = await tabInfo();
check("two songs, both with unsaved changes, the second in front", tabsBefore.length === 2 && tabsBefore.every((t) => t.dirty) && tabsBefore[1].on, tabsBefore);

const updateButton = page.locator("#update-button");
await updateButton.waitFor({ state: "visible", timeout: 15000 });
await updateButton.click();
await page.locator("#update-install").click();
const popover = page.locator("#update-popover");
const restartButton = popover.locator("#update-restart");
await restartButton.waitFor({ state: "visible", timeout: 15000 });
check("nothing restarts by itself once downloaded", (await fetch(`${url}api/update`).then((r) => r.json())).phase === "ready");
check(
  "the panel lists both songs with their unsaved changes kept",
  (await popover.locator(".update-songs li").count()) === 2 && (await popover.locator('.update-songs li[data-dirty="true"]').count()) === 2 && (await popover.innerText()).includes("unsaved changes kept"),
  await popover.innerText(),
);
check("the button says what comes back", (await restartButton.innerText()) === "Restart and reopen 2 songs", await restartButton.innerText());
check("saving first is on offer", await popover.locator("#update-save").isVisible());
await page.waitForTimeout(3000);
check("it still waits for the click", (await fetch(`${url}api/update`).then((r) => r.json())).phase === "ready");

const ended = new Promise((resolve) => server.once("exit", resolve));
await restartButton.click();
await Promise.race([ended, new Promise((_, reject) => setTimeout(() => reject(new Error("the devserver didn't end")), 10000))]);
check("restarting asked nothing about unsaved changes", !(await page.$("dialog#unsaved")));
const journalsAfter = readdirSync(join(sessionDir, "songs"));
check("both journals stayed", journalsAfter.length === 2, journalsAfter);
check("the restart is noted", existsSync(join(sessionDir, "restart-after-update")));

start(["--fake-updates"]);
await waitForServer();
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2, null, { timeout: 15000 });
await page.waitForFunction(() => window.taktloft.view.allColumnsAt > 0 && window.taktloft.view.system !== null, null, { timeout: 60000 });
await page.waitForTimeout(500);
check("after the update the songs are open without the start page's offer", (await page.locator("#landing-restore").count()) === 0 && (await page.evaluate(() => document.body.dataset.landing)) !== "true");
const tabsAfter = await tabInfo();
check("same tabs, same song in front, all with unsaved changes", JSON.stringify(tabsAfter) === JSON.stringify(tabsBefore), { tabsBefore, tabsAfter });
check("the user is told what came back", await page.evaluate(() => document.querySelectorAll(".message-stack .msg-text").length > 0));
check("the song in front has its edit", (await barsOfSecond()) === secondSong, { got: await barsOfSecond(), secondSong });
await showTab(0);
check("the other song has its edit", (await firstFret()) === firstSong, { got: await firstFret(), firstSong });
check("the restart's note is used up", !existsSync(join(sessionDir, "restart-after-update")));

// A start that isn't after an update shows the start page: the restore is offered, not done.
await kill();
start();
await waitForServer();
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
check("a normal start still offers the last session on the start page", await page.waitForSelector("#landing-restore", { state: "visible", timeout: 10000 }).then(() => true, () => false));

// ---- A crash with several tabs: every tab comes back, in its order, with its changes (#667) ---------
// The start page offers the two songs of the crash above. Restore them, add a new song as a third
// tab and change it, bring the first tab to the front, then kill the devserver (a crash).
await page.locator("#landing-restore").click();
const tabCount = (n) => page.waitForFunction((count) => document.querySelectorAll("#song-tabs [role=tab]").length === count, n, { timeout: 15000 });
const viewReady = () => page.waitForFunction(() => window.taktloft.view.allColumnsAt > 0 && window.taktloft.view.system !== null, null, { timeout: 60000 });
await tabCount(2);
await viewReady();
await page.keyboard.press("Control+n");
await tabCount(3);
await viewReady();
await page.waitForTimeout(500);
const barsOfFront = () => page.evaluate(() => window.taktloft.view.columns.size);
const newBars = await barsOfFront();
await page.locator("#score").click({ position: { x: 5, y: 5 } });
await page.keyboard.press("Control+Insert");
await settle();
await page.waitForFunction((n) => window.taktloft.view.columns.size > n, newBars, { timeout: 5000 });
const bars = [];
const frets = [];
const showAny = async (index) => {
  await page.locator("#song-tabs [role=tab]").nth(index).click();
  await page.waitForFunction((i) => document.querySelectorAll("#song-tabs [role=tab]")[i].getAttribute("aria-selected") === "true", index, { timeout: 5000 });
  await viewReady();
  await page.waitForTimeout(1000);
};
for (const index of [2, 1, 0]) {
  await showAny(index);
  bars[index] = await barsOfFront();
  frets[index] = await firstFret();
}
await page.waitForTimeout(1500);
const tabsBeforeCrash = await tabInfo();
check("three tabs, all with unsaved changes, the first in front", tabsBeforeCrash.length === 3 && tabsBeforeCrash.every((t) => t.dirty) && tabsBeforeCrash[0].on, tabsBeforeCrash);

await kill();
start();
await waitForServer();
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
await page.waitForSelector("#landing-restore", { state: "visible", timeout: 10000 });
check("after the crash the start page offers the three songs", (await page.locator("#landing-restore").innerText()).includes("3"), await page.locator("#landing-restore").innerText());
await page.locator("#landing-restore").click();
await tabCount(3);
await viewReady();
await page.waitForTimeout(500);
const tabsAfterCrash = await tabInfo();
check("the same three tabs come back in the same order, the same one in front, all unsaved", JSON.stringify(tabsAfterCrash) === JSON.stringify(tabsBeforeCrash), { tabsBeforeCrash, tabsAfterCrash });
for (const index of [2, 1, 0]) {
  await showAny(index);
  check(`tab ${index + 1} has its changes`, (await barsOfFront()) === bars[index] && (await firstFret()) === frets[index], { bars: await barsOfFront(), wanted: bars[index], fret: await firstFret(), wantedFret: frets[index] });
}

await browser.close();
await kill();
const failed = results.filter((r) => !r.ok);
console.log(`${results.length - failed.length} of ${results.length} passed`);
process.exit(failed.length === 0 ? 0 : 1);
