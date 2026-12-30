// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The inspector's Sound section in a real browser (M2, ADR 0006): a drum track offers the
// kit, the SoundFont and instrument plugins and starts on the kit, its default (there is no
// "Automatic", #482); choices are taken and kept across a reload; on the SoundFont a dropdown
// chooses its kit, e.g. Brush (#487); an instrument plugin can be searched, chosen and its window toggled (only when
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
// Drum tracks offer the kit even while it isn't there (#482): wait for it to load.
const sounds = await poll(async () => {
  const s = await api(page, "api/sounds");
  return s.kit.state === "loading" ? null : s;
}, { timeout: 60000 });
const drums = sounds?.kit.state === "ready" ? sounds.tracks.findIndex((t) => t.options.includes("kit")) : -1;
if (drums < 0) {
  // Without the drum kit (`./build.sh sounds` fetches it).
  console.log("skip sound.mjs: needs `tools/devserver --kit <the drum kit folder>` (`./build.sh sounds` fetches the kit); the kit isn't loaded here");
  await browser.close();
  process.exit(0);
}
check(drums >= 0, "the demo song has a drum track the kit knows");
await selectTrack(page, drums);
await page.waitForSelector("fieldset.sound");
const section = page.locator("fieldset.sound");
const radio = (kind) => section.locator(`input[value="${kind}"]`);

check((await section.locator("legend").innerText()).length > 0, "the section names the track");
check((await radio("auto").count()) === 0, "there is no Automatic");
check(await radio("kit").isChecked(), "a drum track starts on its default, the kit");
check((await section.innerText()).includes("Taktloft Rock Kit"), "the kit is named");
check((await section.innerText()).includes("DrumGizmo.org"), "the kit's credit is shown");
// What there is to say about the chosen option stands directly under it (#572).
const choiceOf = (kind) => section.locator(".sound-choice", { has: page.locator(`input[value="${kind}"]`) });
check((await choiceOf("kit").innerText()).includes("DrumGizmo.org"), "the kit's credit is under the kit option");
check((await radio("kit").count()) === 1 && (await radio("soundfont").count()) === 1, "the kit and the SoundFont are offered");
check((await radio("guitar").count()) === 0, "the guitar sounds are not offered on drums");

// The SoundFont: chosen, taken by the player, kept across a reload.
await radio("soundfont").check();
check(await trackSound(drums, (t) => t.choice === "soundfont" && t.plays === "soundfont", 30000), "the SoundFont is taken by the player");
// The page hears of the change after the server: wait for it too.
const creditGone = await poll(async () => !(await section.innerText()).includes("DrumGizmo.org"), { timeout: 10000 });
check(creditGone !== null, "the credit is gone with the kit");
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await selectTrack(page, drums);
await page.waitForSelector("fieldset.sound");
// The section fills in from the engine a moment after it appears.
check((await poll(() => radio("soundfont").isChecked(), { timeout: 10000 })) !== null, "the choice is still there after a reload");
// The SoundFont's drum kits (#487): a dropdown names the kit that plays; Brush is one of them.
const kitSelect = section.locator(".sound-preset select");
check((await poll(async () => (await kitSelect.count()) === 1, { timeout: 30000 })) !== null, "the SoundFont offers its kits");
const kitNames = await kitSelect.locator("option").allInnerTexts();
check((await choiceOf("soundfont").locator(".sound-preset select").count()) === 1, "the kit dropdown is under the SoundFont option");
check(kitNames.length >= 30 && kitNames.includes("Brush") && kitNames.includes("Jazz"), `the kits are listed (${kitNames.length})`);
check(!kitNames.some((name) => name.endsWith("Expr.")), "no Expr. presets");
check((await kitSelect.inputValue()) === "0", "the Standard kit plays at first");
await kitSelect.selectOption({ label: "Brush" });
check(await trackSound(drums, (t) => t.bank === 40, 30000), "the track plays the Brush kit (128:40)");
check((await poll(async () => (await kitSelect.inputValue()) === "40", { timeout: 10000 })) !== null, "the dropdown names Brush");
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await selectTrack(page, drums);
await page.waitForSelector("fieldset.sound");
check((await poll(async () => (await kitSelect.count()) === 1 && (await kitSelect.inputValue()) === "40", { timeout: 15000 })) !== null, "Brush is still the kit after a reload");
// Undo takes the kit back (it is an edit of the song).
await page.locator("fieldset.sound").evaluate(() => window.taktloft.app.actions.focusScore());
await page.keyboard.press("Control+z");
check(await trackSound(drums, (t) => t.bank === 0, 15000), "undo goes back to the Standard kit");
check((await poll(async () => (await kitSelect.inputValue()) === "0", { timeout: 10000 })) !== null, "the dropdown follows the undo");
await radio("kit").check();
check(await trackSound(drums, (t) => t.choice === "kit" && t.plays === "kit", 30000), "the kit can be chosen again");
// The API has the kit before the page has its own reply: wait for the page (on a busy runner the
// check raced it), then it must be gone.
check((await poll(async () => (await kitSelect.count()) === 0, { timeout: 10000 })) !== null, "the kit dropdown is only there for the SoundFont");

// An impossible choice is refused by the server and reported; so is "auto" (#482).
const status = (kind) => page.evaluate(async ([t, k]) => (await fetch(`api/sounds/set?track=${t}&kind=${k}`, { method: "POST" })).status, [drums, kind]);
check((await status("guitar")) === 400, "the guitar sound on drums is refused");
check((await status("auto")) === 400, "there is no auto in the API");
const guitarTrack = (await api(page, "api/sounds")).tracks.findIndex((t) => t.options.includes("guitar"));
check(guitarTrack >= 0 && (await api(page, "api/sounds")).tracks[guitarTrack].choice === "guitar", "a guitar starts on its default, Taktloft Guitar");
// The option is named and explained by what Taktloft's sound plays the track as (#344).
for (const [model, name, note] of [
  ["electric", "Taktloft Guitar", "A modelled electric guitar"],
  ["bass", "Taktloft Bass", "A modelled bass"],
]) {
  const track = (await api(page, "api/sounds")).tracks.findIndex((t) => t.model === model);
  if (track < 0) {
    check(false, `the demo song has a track that plays as ${model}`);
    continue;
  }
  await selectTrack(page, track);
  const option = section.locator(".sound-option", { hasText: name });
  const description = await option.getAttribute("aria-description");
  check(description?.startsWith(note), `the ${model} track's option reads ${name} and is explained: ${description}`);
}

// An instrument plugin, if the server found one.
const state = await api(page, "api/sounds");
if (state.instruments.length > 0 && !state.scanning) {
  const first = state.instruments[0];
  const keys = state.tracks.findIndex((t, i) => i !== drums && t.options.includes("plugin"));
  // A clean start: the plugin radio only opens the picker when it isn't checked yet.
  await api(page, `api/sounds/set?track=${keys}&kind=soundfont`, "POST");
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
  check(await trackSound(keys, (t) => t.plugin === null, 30000), "going back to the SoundFont unloads the plugin");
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
