// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The start page (issue #113): shown at start and after the last tab is closed; New song,
// Open file…, Demo song, Restore last session and the recent songs (opening, a file that is
// gone, removing entries), with the mouse and the keyboard. Starts its own `tools/devserver`
// with a session folder, kills it and starts it again.
//
//   node scripts/landing.mjs [PORT]
//
// Environment: DEVSERVER (default: the newer of target/release and target/debug), CHROMIUM.

import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { devserverBinary, fileChoosers, launchBrowser, poll } from "./browser.mjs";

const port = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 8438);
const root = resolve(import.meta.dirname, "../..");
const devserver = devserverBinary(root);
const work = mkdtempSync(join(tmpdir(), "taktloft-landing-"));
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
const context = await browser.newContext({ viewport: { width: 1400, height: 900 }, acceptDownloads: true });
const page = await context.newPage();
const choosers = fileChoosers(page);
page.on("pageerror", (e) => console.log("page error:", e.message));

const tabCount = () => page.evaluate(() => document.querySelectorAll("#song-tabs [role=tab]").length);
const landingShown = () => page.evaluate(() => !document.getElementById("landing").hidden && document.body.dataset.landing === "true");
const waitLanding = () => page.waitForFunction(() => document.getElementById("landing")?.hidden === false && document.body.dataset.landing === "true", null, { timeout: 10000 });
const waitSong = (count = 1) =>
  page.waitForFunction(
    (count) => document.querySelectorAll("#song-tabs [role=tab]").length === count && document.getElementById("landing").hidden && window.taktloft.view.system !== null,
    count,
    { timeout: 10000 },
  );
const focused = () => page.evaluate(() => document.activeElement?.id || document.activeElement?.className || "");
const tabNames = () => page.evaluate(() => [...document.querySelectorAll("#song-tabs .song-tab-name")].map((t) => t.textContent));
const recent = () =>
  page.evaluate(() =>
    [...document.querySelectorAll("#landing .recent-item")].map((item) => ({
      name: item.querySelector(".recent-name").textContent,
      exists: item.dataset.exists === "true",
      disabled: item.querySelector(".recent-open").disabled,
    })),
  );
/** Waits until the start page lists `count` recent songs. */
const waitRecent = (count) => page.waitForFunction((count) => document.querySelectorAll("#landing .recent-item").length === count, count, { timeout: 5000 });
async function load() {
  await page.goto(url);
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 60000 });
}
const settle = () => page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
async function typeFret(fret) {
  await page.evaluate(() => {
    const v = window.taktloft.view;
    v.setCursor(v.endSlot(v.columns.get(0), 0, 0, 0));
  });
  await page.keyboard.press(String(fret));
  await settle();
}
/** Closes the song in front with Ctrl+W, throwing its changes away if it asks. */
async function closeFront() {
  await page.locator("#score").focus();
  await page.keyboard.press("Control+w");
  const asked = await page.waitForSelector("#unsaved", { timeout: 1000 }).catch(() => null);
  if (asked) await page.locator("#unsaved button[data-choice=discard]").click();
}

// ---- A first start: the start page, nothing to restore, no recent songs ---------------------------
await load();
await waitLanding();
check("the start page is shown at start", await landingShown());
check("no song is open", (await tabCount()) === 0);
check("the window title is the app's", (await page.title()) === "Taktloft", await page.title());
check("nothing to restore on a first start", !(await page.$("#landing-restore")));
check("the recent list says how it fills", (await page.locator("#landing .landing-empty").count()) === 1);
await page.waitForFunction(() => document.activeElement?.id === "landing-new", null, { timeout: 3000 }).catch(() => undefined);
check("the focus is on New song", (await focused()) === "landing-new", await focused());
check("the transport row is out of reach", await page.evaluate(() => document.getElementById("transport").inert && document.getElementById("workspace").inert));
await page.keyboard.press("ArrowDown");
check("the arrow keys move between the actions", (await focused()) === "landing-open", await focused());
await page.keyboard.press("ArrowDown");
check("… down to Demo song", (await focused()) === "landing-demo", await focused());
await page.keyboard.press("5");
await page.keyboard.press("Delete");
check("other keys do nothing on the start page", (await tabCount()) === 0 && (await landingShown()));

// ---- Demo song, and closing the last tab brings the start page back --------------------------------
await page.keyboard.press("Enter");
await waitSong();
check("Demo song opens the demo in a tab", (await tabNames()).join() === "Demo", await tabNames());
check("the start page is gone", !(await landingShown()));
check(
  "the score has the focus",
  await page
    .waitForFunction(() => document.activeElement?.id === "score", null, { timeout: 3000 })
    .then(() => true)
    .catch(() => false),
);
await closeFront();
await waitLanding();
check("closing the last tab shows the start page again", (await tabCount()) === 0);
await page.waitForFunction(() => document.activeElement?.id === "landing-new", null, { timeout: 3000 }).catch(() => undefined);
check("… with the focus on New song", (await focused()) === "landing-new", await focused());

// ---- New song (Ctrl+N), saved: it is a recent song ---------------------------------------------------
await page.keyboard.press("Control+n");
await waitSong();
check("Ctrl+N on the start page starts a new song", (await tabNames()).join() === "Untitled", await tabNames());
await typeFret(3);
page.once("dialog", (dialog) => void dialog.accept("landing song"));
const download = page.waitForEvent("download");
await page.keyboard.press("Control+s");
await download;
await page.waitForFunction(() => document.getElementById("title").dataset.dirty === "false", null, { timeout: 5000 });
await closeFront();
await waitLanding();
await waitRecent(1);
let list = await recent();
check("a saved song is a recent song", list.length === 1 && list[0].name === "landing song.tlft" && list[0].exists, list);
check("the recent song says when", await page.evaluate(() => document.querySelector("#landing .recent-when").textContent.length > 0));

// ---- Open file… (the file chooser): the button, then Ctrl+O --------------------------------------
const cancelled = choosers.next();
await page.locator("#landing-open").click();
await (await cancelled).setFiles([]);
await page.waitForTimeout(300);
check("Open file… shows the file chooser; nothing chosen, nothing opens", (await tabCount()) === 0 && (await landingShown()));
await page.locator("#landing-new").focus();
const chooser = choosers.next();
await page.keyboard.press("Control+o");
await (await chooser).setFiles(fixture);
await waitSong();
check("Open file… opens the chosen file", (await tabNames()).join() === "drum-tabs.gp", await tabNames());
await closeFront();
await waitLanding();
await waitRecent(2);
list = await recent();
check("an opened file is a recent song too, the last first", list.map((f) => f.name).join() === "drum-tabs.gp,landing song.tlft", list);

// ---- Opening a recent song --------------------------------------------------------------------------
await page.locator("#landing .recent-open", { hasText: "landing song.tlft" }).click();
await waitSong();
check("clicking a recent song opens it", (await tabNames()).join() === "landing song.tlft", await tabNames());
const hasNotes = () => page.waitForFunction(() => window.taktloft.view.beatsWithNotes().length > 0, null, { timeout: 10000 }).then(() => true).catch(() => false);
await hasNotes();
check("it is the saved song", await page.evaluate(() => window.taktloft.view.beatsWithNotes().some((b) => b.note.fret === 3)));
await closeFront();
await waitLanding();
await waitRecent(2);
check("it comes first again", (await recent())[0].name === "landing song.tlft", await recent());

// ---- A recent song whose file is gone; removing entries ---------------------------------------------
rmSync(join(saveDir, "landing song.tlft"));
await page.locator("#landing-demo").click();
await waitSong();
await closeFront();
await waitLanding();
await page.waitForFunction(() => document.querySelector("#landing .recent-item")?.dataset.exists === "false", null, { timeout: 5000 }).catch(() => undefined);
list = await recent();
check("a recent song whose file is gone is shown as missing, and can't be opened", list[0].name === "landing song.tlft" && !list[0].exists && list[0].disabled, list);
await page.locator("#landing .recent-item").first().locator(".recent-remove").click();
await waitRecent(1);
check("its remove button takes it out of the list", (await recent()).map((f) => f.name).join() === "drum-tabs.gp", await recent());
await page.locator("#landing .recent-open").first().focus();
await page.keyboard.press("Delete");
await page.waitForSelector("#landing .landing-empty", { timeout: 5000 }).catch(() => undefined);
check("Delete on a focused recent song removes it", (await recent()).length === 0, await recent());
const listed = await (await fetch(`${url}api/recent`)).json();
check("the host forgot them too", listed.length === 0, listed);
const refused = await fetch(`${url}api/open-recent?path=${encodeURIComponent(fixture)}`, { method: "POST" });
check("the devserver only opens files of the recent list", refused.status === 404, refused.status);

// ---- Restore last session -----------------------------------------------------------------------------
await page.locator("#landing-demo").click();
await waitSong();
await hasNotes();
// A fret on the demo's first note.
await page.evaluate(() => {
  const v = window.taktloft.view;
  const t = v.beatsWithNotes()[0];
  v.setCursor(v.cursorOn(v.columns.get(t.column), t.beat, t.note.string));
});
await page.keyboard.press(String(((await page.evaluate(() => window.taktloft.view.beatsWithNotes()[0].note.fret)) + 3) % 10));
await settle();
await page.waitForFunction(() => document.getElementById("title").dataset.dirty === "true", null, { timeout: 5000 });
await page.waitForTimeout(1500);
await kill();
start();
await waitForServer();
await load();
await waitLanding();
check("after a restart the start page is shown, not the last songs", (await tabCount()) === 0);
const restore = page.locator("#landing-restore");
check("it offers to restore the last session", (await restore.count()) === 1);
const hint = await restore.textContent();
check("… naming the song and its unsaved changes", /1 song: Demo \(unsaved changes\)/.test(hint), hint);

// Starting with something else keeps the last session for later.
await page.keyboard.press("Control+n");
await waitSong();
await closeFront();
await waitLanding();
check("after another song the last session is still offered", (await page.locator("#landing-restore").count()) === 1);

await restore.click();
await waitSong();
check("Restore brings the song back in its tab", (await tabNames()).join() === "Demo", await tabNames());
check("with its unsaved changes", await page.evaluate(() => document.querySelector("#song-tabs [role=tab]").dataset.dirty === "true"));
// The message follows the song a moment later.
const told = await poll(() => page.evaluate(() => !document.getElementById("message").hidden && document.getElementById("message-text").textContent.length > 0), { timeout: 5000 });
check("the user is told", told === true);
await closeFront();
await waitLanding();
check("once restored, there is nothing left to restore", (await page.locator("#landing-restore").count()) === 0);

// ---- A file given at start opens directly ------------------------------------------------------------
await kill();
server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist"), "--session-dir", sessionDir, fixture], { cwd: root, stdio: "ignore" });
await waitForServer();
await load();
await waitSong();
check("a file given at start opens without the start page", (await tabNames()).join() === "drum-tabs.gp", await tabNames());

// ---- The logo brings the start page back over the open songs (#556) ---------------------------------
await page.locator("#app-mark").click();
await waitLanding();
check("the logo shows the start page with a song open", (await landingShown()) && (await tabCount()) === 1);
check("the song stays open in its tab", (await tabNames()).join() === "drum-tabs.gp", await tabNames());
check("no tab is in front meanwhile", await page.evaluate(() => !document.querySelector('#song-tabs [role=tab][aria-selected="true"]')));
check("the logo has a label", (await page.locator("#app-mark").getAttribute("aria-label")) === "Show the start page");
await page.waitForFunction(() => document.activeElement?.id === "landing-new", null, { timeout: 3000 }).catch(() => undefined);
check("the focus is on New song", (await focused()) === "landing-new", await focused());
await page.keyboard.press("5");
await page.keyboard.press("Delete");
check("editing keys do nothing meanwhile", (await landingShown()) && (await tabCount()) === 1);
await page.locator("#song-tabs [role=tab]").first().click();
await waitSong();
check("a click on the tab goes back to the song", !(await landingShown()) && (await tabNames()).join() === "drum-tabs.gp");
await page.locator("#app-mark").click();
await waitLanding();
await page.locator("#landing-new").click();
await waitSong(2);
check("New song from the start page opens a second tab", (await tabCount()) === 2 && !(await landingShown()), await tabNames());
await page.locator("#app-mark").click();
await waitLanding();
await page.locator("#landing-demo").click();
await waitSong(3);
check("Demo song from the start page opens it too", !(await landingShown()) && (await tabNames()).includes("Demo"), await tabNames());

await browser.close();
await kill();
if (existsSync(work)) rmSync(work, { recursive: true, force: true });
const failed = results.filter((r) => !r.ok);
console.log(`${results.length - failed.length} of ${results.length} passed`);
process.exit(failed.length === 0 ? 0 : 1);
