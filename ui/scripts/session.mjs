// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Saving, the unsaved-changes mark and prompt, and session restore (ADR 0007). Starts its own
// `tools/devserver` with a session folder, kills it and starts it again.
//
//   node scripts/session.mjs [PORT]
//
// Environment: DEVSERVER (default: the newer of target/release and target/debug), CHROMIUM.

import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, copyFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { devserverBinary, launchBrowser } from "./browser.mjs";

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
function start() {
  server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist"), "--session-dir", sessionDir, "--save-dir", saveDir], {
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
check("the user is told", await page.evaluate(() => !document.getElementById("message").hidden && document.getElementById("message-text").textContent.length > 0));

// ---- Save into the same file, then it is clean -----------------------------------------------------
const third = page.waitForEvent("download");
await page.keyboard.press("Control+s");
await third;
await waitDirty(false);
check("saving a restored song clears the mark", !(await dirty()));

// ---- Opening another song opens a tab of its own; the first keeps its changes -----------------
await typeFret((afterEdit + 1) % 10);
await waitDirty(true);
const chooser = page.waitForEvent("filechooser");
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

await browser.close();
await kill();
const failed = results.filter((r) => !r.ok);
console.log(`${results.length - failed.length} of ${results.length} passed`);
process.exit(failed.length === 0 ? 0 : 1);
