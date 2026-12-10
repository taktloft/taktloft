// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The inspector's Sound section in a real browser (M2, ADR 0006): a drum track offers the
// kit, the General MIDI sound and instrument plugins; choices are taken, kept across a reload
// and undone; an instrument plugin can be searched, chosen and its window toggled (only when
// the devserver found an instrument: start it with TAKTLOFT_PLUGIN_PATH pointing at one). Needs
// `tools/devserver` with the demo song and `--kit`. With `--shots DIR` it also takes pictures
// of the inspector in both themes.
//
//   node scripts/sound.mjs [URL] [--shots DIR]

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

async function open(theme = "light") {
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, colorScheme: theme });
  const page = await context.newPage();
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(demoUrl(url));
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
  await page.waitForTimeout(300);
  return page;
}
const errors = [];
/** Selects a track and shows the Edit panel's Track tab, which has the Sound section. The
 * selection follows the score's cursor, so the cursor goes to the track too: selecting the track
 * alone was taken back by the next cursor update (after a reload: when the columns arrive). After
 * a reload the app also restores the cursor a moment later, so it tries again until the section is
 * the track's. */
const selectTrack = async (p, track) => {
  await p.locator('.edit-tabs [data-tab="track"]').click();
  const shown = await poll(
    async () => {
      await p.evaluate((track) => {
        window.taktloft.editorApi.goTo(track, 0);
        window.taktloft.app.actions.selectTrack(track);
      }, track);
      return p.evaluate(
        (track) => document.querySelector("fieldset.sound legend")?.textContent?.includes(window.taktloft.app.state.song.tracks[track].name),
        track,
      );
    },
    { timeout: 15000, every: 300 },
  );
  check(shown !== null, `the Sound section is the one of track ${track + 1}`);
};
/** Waits (polling the server, not the page: see `poll`) until `test` is true of a track's sound. */
const trackSound = async (track, test, timeout = 30000) =>
  (await poll(async () => test((await (await fetch(new URL("api/sounds", url))).json()).tracks[track]), { timeout })) !== null;
const api = async (page, path, method = "GET") =>
  page.evaluate(
    async ([path, method]) => {
      const r = await fetch(path, { method });
      return r.json();
    },
    [path, method],
  );

let page = await open();
// The demo song's drums.
const sounds = await api(page, "api/sounds");
const drums = sounds.tracks.findIndex((t) => t.options.includes("kit") || t.coverage !== null);
if (drums < 0) {
  // Without the drum kit no track offers it (`./build.sh sounds` fetches it).
  console.log("skip sound.mjs: needs `tools/devserver --kit <the drum kit folder>` (`./build.sh sounds` fetches the kit); no track offers the kit here");
  await browser.close();
  process.exit(0);
}
check(drums >= 0, "the demo song has a drum track the kit knows");
await selectTrack(page, drums);
await page.waitForSelector("fieldset.sound");
const section = page.locator("fieldset.sound");
const radio = (kind) => section.locator(`input[value="${kind}"]`);

check((await section.locator("legend").innerText()).length > 0, "the section names the track");
check(await radio("auto").isChecked(), "a track starts on Automatic");
check((await section.innerText()).includes("Taktloft Rock Kit"), "Automatic says the drums play the kit");
check((await section.innerText()).includes("DrumGizmo.org"), "the kit's credit is shown");
check((await radio("kit").count()) === 1 && (await radio("soundfont").count()) === 1, "the kit and General MIDI are offered");
check((await radio("guitar").count()) === 0, "the guitar sounds are not offered on drums");

// General MIDI: chosen, taken by the player, kept across a reload.
await radio("soundfont").check();
check(await trackSound(drums, (t) => t.choice === "soundfont", 30000), "the General MIDI sound is taken by the player");
// The page hears of the change after the server: wait for it too.
const creditGone = await poll(async () => !(await section.innerText()).includes("DrumGizmo.org"), { timeout: 10000 });
check(creditGone !== null, "the credit is gone with the kit");
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await selectTrack(page, drums);
await page.waitForSelector("fieldset.sound");
// The section fills in from the engine a moment after it appears.
check((await poll(() => radio("soundfont").isChecked(), { timeout: 10000 })) !== null, "the choice is still there after a reload");
await radio("kit").check();
check(await trackSound(drums, (t) => t.choice === "kit", 30000), "the kit can be chosen by hand");
await radio("auto").check();
check(await trackSound(drums, (t) => t.choice === "auto", 30000), "and Automatic comes back");

// An impossible choice is refused by the server and reported.
const refused = await page.evaluate(async (t) => (await fetch(`api/sounds/set?track=${t}&kind=guitar`, { method: "POST" })).status, drums);
check(refused === 400, "the guitar sound on drums is refused");

// An instrument plugin, if the server found one.
const state = await api(page, "api/sounds");
if (state.instruments.length > 0 && !state.scanning) {
  const first = state.instruments[0];
  const keys = state.tracks.findIndex((t, i) => i !== drums && t.options.includes("plugin"));
  // A clean start: the plugin radio only opens the picker when it isn't checked yet.
  await api(page, `api/sounds/set?track=${keys}&kind=auto`, "POST");
  await selectTrack(page, keys);
  await page.waitForSelector("fieldset.sound");
  // A click, not `check()`: the radio only opens the picker and is unchecked again until a
  // plugin is chosen.
  await radio("plugin").click();
  await page.waitForSelector(".sound-picker .picker-search");
  await page.keyboard.type(first.name.slice(0, 4));
  await page.keyboard.press("Enter");
  await trackSound(keys, (t) => t.plugin !== null, 60000);
  await section.locator(".sound-plugin-name").waitFor({ timeout: 60000 });
  check((await section.innerText()).includes(first.name), `${first.name} is chosen as the sound`);
  check(await radio("plugin").isChecked(), "the plugin option is checked");
  await page.reload();
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await selectTrack(page, keys);
  await page.waitForSelector("fieldset.sound");
  await section.locator(".sound-plugin-name").waitFor();
  check((await section.innerText()).includes(first.name), "the plugin is still the sound after a reload");
  await radio("soundfont").check();
  check(await trackSound(keys, (t) => t.plugin === null, 30000), "going back to General MIDI unloads the plugin");
} else {
  console.log("skip no instrument plugin found (set TAKTLOFT_PLUGIN_PATH)");
}

if (shots) {
  await page.close();
  for (const theme of ["light", "dark"]) {
    const p = await open(theme);
    await selectTrack(p, drums);
    await p.waitForSelector("fieldset.sound");
    await p.locator("fieldset.sound").scrollIntoViewIfNeeded();
    await p.waitForTimeout(300);
    const box = await p.locator('.tl-panel[data-panel="inspector"]').first().boundingBox();
    await p.screenshot({ path: `${shots}/sound-${theme}.png`, clip: box ?? undefined });
    await p.close();
  }
}

check(errors.length === 0, `no page errors ${errors.join("; ")}`);
await browser.close();
process.exit(failed ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
