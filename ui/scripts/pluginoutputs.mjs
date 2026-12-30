// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// An instrument plugin with several outputs that plays on more than one of them (as Surge XT
// does, #695): the track's volume, mute and solo hold for all of it, also once its separate
// outputs have strips of their own. Listens to the master meter while the song plays. Starts its
// own `tools/devserver` with the CLAP test plugins (`tools/testplugin`); needs an audio device
// (a null sink is fine) and a SoundFont.
//
//   cargo build -p testplugin && node scripts/pluginoutputs.mjs [PORT]
//
// Environment: as for mixer.mjs.

import { spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { devserverBinary, launchBrowser, needPlayer, poll } from "./browser.mjs";

const port = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 8439);
const root = resolve(import.meta.dirname, "../..");
const devserver = devserverBinary(root);
const pluginFile = { win32: "testplugin.dll", darwin: "libtestplugin.dylib" }[process.platform] ?? "libtestplugin.so";
const plugin = process.env.TESTPLUGIN ?? join(root, "target/debug", pluginFile);
const work = mkdtempSync(join(tmpdir(), "taktloft-outputs-"));
const clap = join(work, "clap");
mkdirSync(clap);
copyFileSync(plugin, join(clap, "Taktloft Test Plugins.clap"));
const url = `http://127.0.0.1:${port}/`;

// The player needs a SoundFont: the one
// `build.sh` uses, if the sounds were fetched (else TAKTLOFT_SOUNDFONT or the devserver's own search).
const soundfont = join(root, "apps/desktop/sounds/MuseScore_General.sf3");
const server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist"), "--test-song", ...(existsSync(soundfont) ? ["--soundfont", soundfont] : [])], {
  cwd: root,
  stdio: "ignore",
  env: { ...process.env, TAKTLOFT_PLUGIN_PATH_ONLY: clap },
});
// However the script ends, the devserver it started doesn't stay behind on its port.
process.on("exit", () => server.kill("SIGKILL"));
// The devserver loads the SoundFont before it answers.
if (!(await poll(async () => fetch(`${url}api/song`).then((r) => r.ok, () => false), { timeout: 60000 }))) {
  throw new Error("the devserver didn't start");
}

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1500, height: 1000 } });
page.setDefaultTimeout(8000);
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(`${url}?demo`);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await needPlayer(url, browser);
await page.evaluate(() => window.taktloft.dock.show("mixer", true));

const json = async (path) => await (await page.request.get(new URL(path, url).href)).json();
const strip = (track) => page.locator(`.console.mixer .channel-strip[data-track="${track}"]`);

// The first track plays the test synth.
const synth = await poll(async () => (await json("api/sounds")).instruments.find((i) => i.name === "Taktloft Test Scenes") ?? null, { timeout: 20000 });
check(!!synth, "the test instrument is found");
await page.evaluate(async (key) => {
  const { app } = window.taktloft;
  await fetch(`api/sounds/set?track=0&kind=plugin&plugin=${encodeURIComponent(key)}`, { method: "POST" });
  await app.inserts.refresh();
}, synth.key);
const plays = await poll(async () => ((await json("api/sounds")).tracks[0].plays === "plugin" ? true : null), { timeout: 15000 });
check(plays === true, "the first track plays it", (await json("api/sounds")).tracks[0]);
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.evaluate(() => window.taktloft.dock.show("mixer", true));

// Only this track is heard: the others' faders are down.
for (const track of [1, 2, 3]) {
  await strip(track).locator(".fader-input").focus();
  await page.keyboard.press("End");
}
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await page.locator("#play").click();
/** The master's loudest peak over a moment. */
const master = () =>
  page.evaluate(async () => {
    let peak = 0;
    const until = performance.now() + 900;
    while (performance.now() < until) {
      peak = Math.max(peak, ...(window.taktloft.app.state.meters?.master ?? [0]));
      await new Promise((r) => setTimeout(r, 25));
    }
    return peak;
  });
const settle = () => page.waitForTimeout(900);
const heard = await poll(async () => ((await master()) > 0.01 ? true : null), { timeout: 20000 });
check(heard === true, "the instrument is heard");

/** Volume, mute and solo of the track, against what the master plays. */
async function obeys(when) {
  const before = await master();
  await strip(0).locator(".mute").click();
  await settle();
  const muted = await master();
  await strip(0).locator(".mute").click();
  await settle();
  const again = await master();
  check(before > 0.01 && muted < 1e-4 && again > before / 2, `${when}: mute silences the whole instrument`, { before, muted, again });
  await strip(0).locator(".fader-input").focus();
  await page.keyboard.press("End");
  await settle();
  const down = await master();
  await page.locator('.console.mixer .channel-strip[data-track="0"] .fader-input').dblclick();
  await settle();
  check(down < 1e-4, `${when}: the fader at its lowest does too`, down);
  await strip(0).locator(".solo").click();
  await settle();
  const alone = await master();
  await strip(0).locator(".solo").click();
  await settle();
  check(alone > before / 2, `${when}: solo plays it`, { before, alone });
  await strip(1).locator(".solo").click();
  await settle();
  const other = await master();
  await strip(1).locator(".solo").click();
  await settle();
  check(other < 1e-4, `${when}: another track's solo silences it`, other);
}
await obeys("one strip");

// Its other outputs get strips of their own, into the track.
const strips = () => page.locator(".console.mixer .channel-strip").count();
const count = await strips();
await strip(0).locator(".scribble").click({ button: "right" });
await page.locator("dialog.route-menu button", { hasText: "Use the separate outputs" }).click();
check((await poll(async () => ((await strips()) > count ? true : null), { timeout: 8000 })) === true, "the separate outputs show as strips", [count, await strips()]);
await settle();
await obeys("separate outputs");
await strip(0).locator(".scribble").click({ button: "right" });
await page.locator("dialog.route-menu button", { hasText: "Leave the separate outputs out" }).click();
check((await poll(async () => ((await strips()) === count ? true : null), { timeout: 8000 })) === true, "and go again", [count, await strips()]);

await page.locator("#stop").click();
check(errors.length === 0, "no page errors", errors);
await browser.close();
server.kill();
console.log(failed ? `${failed} checks failed` : "all checks passed");
process.exit(failed ? 1 : 0);
