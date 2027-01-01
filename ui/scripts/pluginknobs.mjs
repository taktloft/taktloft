// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Knobs turned in a plugin's own window are undo steps (#923): for an insert and an instrument,
// named in the undo button's menu, set back in the running plugin by undo, in any order, with the
// plugin's row in the mixer in focus. The test plugins (`tools/testplugin/src/knobs.rs`) turn a
// knob each time their window opens, and write where the knobs are. Starts its own
// `tools/devserver` with pretend sound devices.
//
//   cargo build -p testplugin && node scripts/pluginknobs.mjs [PORT]

import { spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

import { devserverBinary, launchBrowser } from "./browser.mjs";

const root = resolve(import.meta.dirname, "../..");
const port = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 8447);
const devserver = devserverBinary(root);
const pluginFile = { win32: "testplugin.dll", darwin: "libtestplugin.dylib" }[process.platform] ?? "libtestplugin.so";
const plugin = process.env.TESTPLUGIN ?? join(root, "target/debug", pluginFile);
const work = mkdtempSync(join(tmpdir(), "taktloft-pluginknobs-"));
const clap = join(work, "clap");
const knobs = join(work, "knobs");
mkdirSync(clap);
mkdirSync(knobs);
copyFileSync(plugin, join(clap, "Taktloft Test Plugins.clap"));
const url = `http://127.0.0.1:${port}/`;
// The amp and the routing need a SoundFont.
const soundfont = join(root, "apps/desktop/sounds/MuseScore_General.sf3");
const server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist"), "--test-song", "--demo", "--fake-audio", ...(existsSync(soundfont) ? ["--soundfont", soundfont] : [])], {
  cwd: root,
  stdio: "ignore",
  env: { ...process.env, TAKTLOFT_PLUGIN_PATH_ONLY: clap, TAKTLOFT_TEST_KNOBS: knobs },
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

const steps = async () => (await page.evaluate(() => window.taktloft.view.queued(() => window.taktloft.app.transport.history()))).undo;
const key = async (name) => {
  await page.keyboard.press(name);
  await page.evaluate(() => window.taktloft.view.settled());
};
const strip = page.locator('.console:not(.inspector-strip) .channel-strip[data-track="0"]');
/** Where the knobs "Gain" and "Tone" of a test plugin are now, as it says itself. */
const at = (plugin) => {
  try {
    return readFileSync(join(knobs, plugin), "utf8");
  } catch {
    return null;
  }
};
const reaches = async (what, plugin, want) => {
  const now = await until(async () => at(plugin), (v) => v === want);
  check(what, now === want, { now, want });
};
/** A step noted while nobody does anything in Taktloft's window: the panel asks. */
const turned = async (what, names) => {
  const before = (await steps())[0]?.step;
  return async () => {
    const list = await until(steps, (l) => l[0].step !== before && l[0].kind === "knobs");
    check(what, list[0].kind === "knobs" && [...list[0].knobs].sort().join() === names.join(), list[0]);
  };
};
const focused = () => page.evaluate(() => {
  const e = document.activeElement;
  return { insert: e?.closest("[data-insert]")?.dataset.insert ?? null, instrument: !!e?.closest(".rack-instrument"), strip: e?.closest("[data-track]")?.dataset.track ?? null };
});

// ---- An insert ---------------------------------------------------------------------------------
await until(() => page.evaluate(() => fetch("api/plugins").then((r) => r.json())), (l) => !l.scanning && l.plugins.length > 1, 400);
await strip.locator(".rack-add").click();
await page.locator(".insert-popover .picker-search").fill("test knobs");
await page.locator(".insert-popover .picker-item").first().waitFor();
await page.locator(".insert-popover .picker-search").press("Enter");
const row = strip.locator(".rack-effect").last();
await until(() => row.innerText(), (t) => t.includes("Test Knobs"));
const insert = await row.evaluate((e) => e.closest("[data-insert]").dataset.insert);
const windowOf = () => page.evaluate((id) => window.taktloft.app.transport.inserts().then((i) => i.tracks[0].find((x) => String(x.id) === id).editorOpen), insert);
const name = row.locator(".rack-name");
/** Opens the plugin's window (again). */
const open = async () => {
  if (await windowOf()) {
    await name.click();
    await until(windowOf, (o) => !o);
  }
  await name.click();
};

// Nothing has played yet, so no engine has the plugin.
let noted = await turned("a knob turned in the plugin's window is a step", ["Gain"]);
await open();
await noted();
await reaches("the knob was turned", "effect", "0.25 0");
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await key("Control+z");
await reaches("undo sets it back before anything has played", "effect", "0.5 0");
await key("Control+Shift+z");
await reaches("redo turns it again", "effect", "0.25 0");
// The engine runs once something has played.
await page.evaluate(() => window.taktloft.app.actions.togglePlay());
await page.evaluate(() => window.taktloft.app.actions.togglePlay());
check("the undo button is ready", await page.locator("#undo").isEnabled());
noted = await turned("so is the next", ["Tone"]);
await open();
await noted();
await reaches("the other knob was turned", "effect", "0.25 5");
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await key("Control+z");
await reaches("undo sets it back in the running plugin", "effect", "0.25 0");
const focus = await until(focused, (f) => f.insert === insert);
check("... with the plugin's row in focus", focus.insert === insert, focus);
await key("Control+Shift+z");
await reaches("redo turns it again", "effect", "0.25 5");

// The older one, from the menu: the newer stays.
await page.locator("#undo").hover();
await page.mouse.down();
const menu = page.locator('[role="menu"]');
await menu.waitFor();
await page.mouse.up();
const items = await menu.innerText();
check("the menu names the knobs", items.includes("Knob “Gain”") && items.includes("Knob “Tone”"), items);
await menu.getByText("Knob “Gain”").click();
await reaches("the older knob alone is set back", "effect", "0.5 5");

noted = await turned("a preset that the plugin reports is one step", ["Gain", "Tone"]);
await open();
await noted();
await reaches("the preset is there", "effect", "0.75 10");
await key("Control+z");
await reaches("undo takes the whole preset back", "effect", "0.5 5");

// Undone before the knob has come to rest: that is what is undone, and can be redone.
rmSync(join(knobs, "effect"));
await open();
await until(async () => at("effect"), Boolean);
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await key("Control+z");
await reaches("undo right after a turn takes that turn back", "effect", "0.5 5");
await new Promise((done) => setTimeout(done, 600));
await key("Control+Shift+z");
await reaches("... and redo brings it back", "effect", "0.75 10");
await key("Control+z");
await reaches("... and undo takes it again", "effect", "0.5 5");

// Bypassed, it isn't heard, but its knobs are steps all the same.
await row.locator(".rack-power[aria-pressed=true]").first().click();
await row.locator(".rack-power[aria-pressed=false]").first().waitFor();
noted = await turned("a knob of a bypassed plugin is a step", ["Gain", "Tone"]);
await open();
await noted();
await reaches("the bypassed plugin's knobs were turned", "effect", "0.75 10");
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await key("Control+z");
await reaches("undo sets them back in the bypassed plugin", "effect", "0.5 5");
await key("Control+Shift+z");
await reaches("redo turns them again in the bypassed plugin", "effect", "0.75 10");
await key("Control+z");
await reaches("... and undo sets them back again", "effect", "0.5 5");
// Bypassing was a step too: undone, the plugin plays again.
await key("Control+z");
await row.locator(".rack-power[aria-pressed=true]").first().waitFor();

// Removed and brought back, it still has its knobs, and the steps before go on.
await row.hover();
await row.locator(".rack-remove").click();
await until(steps, (l) => l[0].kind === "inserts");
rmSync(join(knobs, "effect"));
await key("Control+z");
await reaches("a removed plugin comes back with its knobs", "effect", "0.5 5");
await key("Control+z");
await reaches("... and the step before still sets one back", "effect", "0.5 0");

// The same when another song was open in between: the song itself has the knobs by then.
noted = await turned("another turn is a step", ["Gain"]);
await open();
await noted();
const before = await until(async () => at("effect"), (v) => v !== "0.5 0");
await row.hover();
await row.locator(".rack-remove").click();
await until(steps, (l) => l[0].kind === "inserts");
const active = () => page.evaluate(() => document.querySelector("#song-tabs [aria-selected=true]")?.dataset.song);
const first = await active();
await page.locator("#new-song").click();
await until(active, (id) => id !== first);
await page.locator(`#song-tabs [data-song="${first}"]`).click();
await until(active, (id) => id === first);
await page.evaluate(() => window.taktloft.view.settled());
rmSync(join(knobs, "effect"));
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await key("Control+z");
await page.evaluate(() => window.taktloft.app.actions.togglePlay());
await reaches("a removed plugin comes back with its knobs after another song", "effect", before);
await page.evaluate(() => window.taktloft.app.actions.togglePlay());

// ---- An instrument --------------------------------------------------------------------------------
const sounds = await page.evaluate(() => fetch("api/sounds").then((r) => r.json()));
const synth = sounds.instruments.find((p) => p.name === "Taktloft Test Knob Synth");
await page.evaluate((k) => window.taktloft.app.transport.setSound(0, "plugin", k), synth.key);
// The mixer hears of it when it is drawn.
await page.evaluate(() => window.taktloft.dock.hide("mixer"));
await showMixer();
await strip.locator(".rack-instrument .rack-name").waitFor();
noted = await turned("a knob of an instrument is a step", ["Gain"]);
await strip.locator(".rack-instrument .rack-name").click();
await noted();
await reaches("the synth's knob was turned", "synth", "0.25 0");
await page.evaluate(() => window.taktloft.dock.hide("mixer"));
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await key("Control+z");
await reaches("undo sets it back in the instrument", "synth", "0.5 0");
const shown = await until(focused, (f) => f.instrument);
check("... with the mixer back and the instrument in focus", shown.instrument && shown.strip === "0", shown);
await key("Control+Shift+z");
await reaches("redo turns it again in the instrument", "synth", "0.25 0");

check("no page errors", errors.length === 0, errors);
await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
