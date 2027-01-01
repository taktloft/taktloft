// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Undo and redo of everything in the mixer (#867): buses, their faders, trims, sends, inserts and
// sounds are one step each, undo takes them back in the player too, and the control that was
// used gets the focus, whose panel comes back if it was closed. Starts its own `tools/devserver`
// with the CLAP test plugin, like `mixer.mjs`.
//
//   cargo build -p testplugin && node scripts/mixerundo.mjs [PORT]

import { spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

import { devserverBinary, launchBrowser } from "./browser.mjs";

const root = resolve(import.meta.dirname, "../..");
const port = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 8419);
const devserver = devserverBinary(root);
const pluginFile = { win32: "testplugin.dll", darwin: "libtestplugin.dylib" }[process.platform] ?? "libtestplugin.so";
const plugin = process.env.TESTPLUGIN ?? join(root, "target/debug", pluginFile);
const work = mkdtempSync(join(tmpdir(), "taktloft-mixerundo-"));
const clap = join(work, "clap");
mkdirSync(clap);
copyFileSync(plugin, join(clap, "Taktloft Test Gain.clap"));
const url = `http://127.0.0.1:${port}/`;
// The amp and the routing need a SoundFont.
const soundfont = join(root, "apps/desktop/sounds/MuseScore_General.sf3");
const server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist"), "--test-song", "--demo", ...(existsSync(soundfont) ? ["--soundfont", soundfont] : [])], {
  cwd: root,
  stdio: "ignore",
  env: { ...process.env, TAKTLOFT_PLUGIN_PATH_ONLY: clap },
});
process.on("exit", () => {
  server.kill("SIGKILL");
  rmSync(work, { recursive: true, force: true });
});

let failed = 0;
function check(name, ok, detail) {
  if (!ok) failed++;
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
/** Waits until `read` gives a value `want` accepts; the last value either way. */
async function until(read, want, tries = 100) {
  let last;
  for (let i = 0; i < tries; i++) {
    last = await read();
    if (want(last)) break;
    await new Promise((done) => setTimeout(done, 50));
  }
  return last;
}
const up = () => fetch(`${url}api/song`).then((r) => r.ok, () => false);
if (!(await until(up, Boolean, 1200))) throw new Error("the devserver didn't start");

const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
const showMixer = async () => {
  await page.evaluate(() => window.taktloft.dock.show("mixer"));
  await page.evaluate(() => window.taktloft.dock.api.getPanel("mixer").group.api.setSize({ height: 600 }));
  await page.locator('.console.mixer[data-view="full"]').waitFor();
};
await showMixer();

const json = (path) => page.evaluate((p) => fetch(p).then((r) => r.json()), path);
const inserts = () => json("api/inserts");
const routing = async () => JSON.parse((await inserts()).routing);
const steps = async () => (await page.evaluate(() => window.taktloft.view.queued(() => window.taktloft.app.transport.history()))).undo.map((s) => s.kind);
const key = async (name) => {
  await page.keyboard.press(name);
  await page.evaluate(() => window.taktloft.view.settled());
};
const strip = (id) => page.locator(`.console:not(.inspector-strip) .channel-strip[data-track="${id}"]`);
/** What has the focus: its strip, its class and the insert it belongs to. */
const focus = () =>
  page.evaluate(() => {
    const e = document.activeElement;
    return { strip: e?.closest("[data-track]")?.dataset.track ?? null, class: e?.getAttribute("class") ?? "", insert: e?.closest("[data-insert]")?.dataset.insert ?? null };
  });
/** One undo and one redo of a step: what `read` gives goes back to `before` and again to `after`. */
async function thereAndBack(name, read, before, after, control) {
  const same = (wanted) => (value) => JSON.stringify(value) === JSON.stringify(wanted);
  await key("Control+z");
  const undone = await until(read, same(before));
  check(`undo takes back ${name}`, same(before)(undone), undone);
  if (control) {
    const at = await until(focus, control);
    check(`... on the control that was used`, control(at), at);
  }
  await key("Control+Shift+z");
  const redone = await until(read, same(after));
  check(`redo makes ${name} again`, same(after)(redone), redone);
}

// ---- A bus -----------------------------------------------------------------------------------
const BUS = 1000000;
const count = (await steps()).length;
await strip(0).locator(".scribble").click({ button: "right" });
await page.locator(".route-menu input").first().fill("Hall");
await page.locator(".route-menu .route-action").nth(1).click();
await strip(BUS).waitFor();
check("a new FX channel is one step", (await steps()).length === count + 1 && (await steps())[0] === "bus", await steps());
const shape = async () => {
  const r = await routing();
  return [r.buses.map((b) => b.name), r.sends.length];
};
await thereAndBack("the FX channel with its send", shape, [[], 0], [["Hall"], 1]);
await strip(BUS).waitFor();

// ---- Its fader, dragged: heard on the way, one step ---------------------------------------------
const level = async () => (await routing()).buses[0].db;
const fader = strip(BUS).locator(".fader-input");
const box = await fader.boundingBox();
const x = box.x + box.width / 2;
await page.mouse.move(x, box.y + box.height * 0.3);
await page.mouse.down();
await page.mouse.move(x, box.y + box.height * 0.4, { steps: 4 });
const way = await until(level, (db) => db !== 0);
await page.mouse.move(x, box.y + box.height * 0.6, { steps: 4 });
const low = await until(level, (db) => db < way);
check("a bus's fader is heard while it moves", way < 0 && low < way, { way, low });
await page.mouse.up();
check("a drag of it is one step", (await steps()).length === count + 2 && (await steps())[0] === "volume", await steps());
const rest = await level();
await thereAndBack("the whole drag", level, 0, rest, (at) => at.strip === String(BUS) && at.class.includes("fader"));

// Undo right after a key, before the hand has rested.
await fader.focus();
await page.keyboard.press("ArrowUp");
await key("Control+z");
check("undo right after a key takes back the key", (await until(level, (db) => db === rest)) === rest, { now: await level(), rest });

// ---- Input trim and polarity ----------------------------------------------------------------------
const input = async () => (await routing()).inputs?.find((i) => i.id === 1) ?? null;
await strip(1).locator(".input-stage .knob").focus();
await page.keyboard.press("ArrowUp");
await page.keyboard.press("ArrowUp");
const trimmed = await until(input, (i) => i !== null && i.db > 0);
await until(steps, (list) => list[0] === "inputGain");
await thereAndBack("the trim", async () => (await input())?.db ?? 0, 0, (await input()).db, (at) => at.strip === "1" && at.class.includes("knob"));
check("the trim was set", trimmed?.db > 0, trimmed);
await strip(1).locator(".phase").click();
await until(input, (i) => i?.invert);
await thereAndBack("the polarity", async () => !!(await input())?.invert, false, true, (at) => at.strip === "1" && at.class.includes("phase"));

// ---- Inserts ---------------------------------------------------------------------------------------
const chain = async (track = 0) => (await inserts()).tracks[track].map((i) => [i.name, i.bypass]);
await until(() => json("api/plugins"), (list) => !list.scanning && list.plugins.length > 0);
const before = await chain();
await strip(0).locator(".rack-add").click();
await page.waitForSelector(".insert-popover .picker-item");
await page.locator(".insert-popover .picker-search").fill("test gain");
await page.locator(".insert-popover .picker-search").press("Enter");
const added = await until(chain, (c) => c.length === before.length + 1);
await until(steps, (list) => list[0] === "inserts");
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await thereAndBack("an added plugin", chain, before, added);
const last = added.length - 1;
const row = strip(0).locator(".rack-effect").nth(last);
await row.locator(".rack-power").click();
const bypassed = await until(chain, (c) => c[last][1]);
const ids = (await inserts()).tracks[0].map((i) => String(i.id));
await thereAndBack("a bypass", chain, added, bypassed, (at) => at.insert === ids[last] && at.class.includes("rack-power"));
await row.locator(".rack-name").focus();
await page.keyboard.press("Alt+ArrowUp");
const moved = await until(chain, (c) => c[last][0] !== bypassed[last][0]);
await thereAndBack("a move", chain, bypassed, moved, (at) => at.insert === ids[last]);
const first = strip(0).locator(".rack-effect").first();
await first.hover();
await first.locator(".rack-remove").click();
const removed = await until(chain, (c) => c.length === before.length);

// The mixer is closed: undo brings it back, with the plugin in its old place.
await page.evaluate(() => window.taktloft.dock.hide("mixer"));
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await thereAndBack("a removed plugin, at its place and bypassed", chain, moved, removed, (at) => at.strip === "0" && at.insert === ids[last]);
check("the mixer came back for it", await page.evaluate(() => window.taktloft.dock.isVisible("mixer")));

// ---- A bus with an effect goes, and comes back with it ----------------------------------------------
await showMixer();
await strip(BUS).locator(".rack-add").click();
await page.waitForSelector(".insert-popover .picker-item");
await page.locator(".insert-popover .picker-search").fill("test gain");
await page.locator(".insert-popover .picker-search").press("Enter");
const full = async () => [...(await shape()), (await inserts()).buses.flat().length];
await until(full, (f) => f[2] === 1);
await strip(BUS).locator(".scribble").click({ button: "right" });
await page.locator(".route-line:not(.route-color) button").first().click();
await until(full, (f) => f[0].length === 0);
await thereAndBack("a deleted bus with its send and effect", full, [["Hall"], 1, 1], [[], 0, 0]);

// ---- The sound of a track ---------------------------------------------------------------------------
const sound = async () => (await json("api/sounds")).tracks[0].choice;
const was = await sound();
const other = was === "soundfont" ? "guitar" : "soundfont";
await page.evaluate((kind) => window.taktloft.app.actions.recorded(() => window.taktloft.app.transport.setSound(0, kind)), other);
check("a sound is one step", (await steps())[0] === "sound", await steps());
await thereAndBack("a sound", sound, was, other);

// ---- The menu of the undo button -----------------------------------------------------------------------
await key("Control+z"); // the sound
await key("Control+z"); // the deleted bus
await until(full, (f) => f[0].length === 1);
await page.locator("#undo").hover();
await page.mouse.down();
const menu = page.locator('[role="menu"]');
await menu.waitFor();
await page.mouse.up();
const items = await menu.innerText();
for (const text of ["Inserts, Hall", "Polarity", "Input trim", "Volume, Hall", "Bus or FX channel, Hall"]) {
  check(`the menu lists "${text}"`, items.includes(text), items);
}
await menu.getByText("Polarity").click();
await until(input, (i) => i?.invert === false);
const now = await input();
check("the polarity alone is taken back from it", now?.invert === false && now.db > 0 && (await full())[2] === 1, now);

check("no page errors", errors.length === 0, errors);
await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
