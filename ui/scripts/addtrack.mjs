// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Add Track dialog in a real browser (#484, part of #481): it opens from the search
// (Ctrl+K) and the Song tab's "Add track…", works with the keyboard alone, and adds a violin,
// "Violins Pizzicato" (a variation of the SoundFont), an overdriven guitar with the High gain
// amp, a bass with no amp, the Rock Kit and the Jazz kit. For each it checks the track list,
// the Sound section's choice and the amp insert's preset; the guitar track and its amp are one
// undo step. Needs `tools/devserver` with the demo song, a SoundFont (`--soundfont`) and, for
// the Rock Kit, `--kit`; without the SoundFont it says so and skips. Start a fresh devserver
// for it: one that has served a session restores that song.
//
//   node scripts/addtrack.mjs [URL]
//
// Not part of `build.sh uitest`; run it after touching the dialog (`npm run test:addtrack`).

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
const get = async (path) => (await fetch(new URL(path, url))).json();

// The variations come from the SoundFont: without it there is nothing to try.
const presets = await poll(async () => (await get("api/sounds/presets")).presets, { timeout: 60000 }).catch(() => null);
if (!presets || presets.length === 0) {
  console.log("skip addtrack.mjs: needs `tools/devserver --soundfont <MuseScore_General.sf3>` (the SoundFont isn't loaded here)");
  await browser.close();
  process.exit(0);
}
const kit = await poll(async () => (await get("api/sounds")).kit.state !== "loading", { timeout: 60000 });
check(kit !== null, "the drum kit has finished loading (or isn't there)");

const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const dialog = page.locator("dialog.add-track");
const items = page.locator(".add-track-instruments .add-track-item");
const tracks = () => page.evaluate(() => window.taktloft.app.state.song.tracks.map((t) => t.name));
const selected = () => page.evaluate(() => window.taktloft.app.state.selection.track);
const playing = () => page.evaluate(() => window.taktloft.app.state.playback.playing);
const focusScore = () => page.evaluate(() => document.getElementById("score").focus());
const settle = () => page.evaluate(() => window.taktloft.view.settled());

/** Opens the dialog from the Edit panel's Song tab. */
async function openFromPanel() {
  await focusScore();
  await page.keyboard.press("Shift+F4");
  await page.locator("#add-track-open").click();
  await dialog.waitFor({ timeout: 5000 });
}
/** Presses the keys of the dialog's "Add" and waits until it is gone and the track is there. */
async function finish(expected) {
  const before = (await tracks()).length;
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => !document.querySelector("dialog.add-track"), null, { timeout: 15000 });
  const added = await poll(async () => (await tracks()).length === before + 1, { timeout: 10000 });
  check(added !== null, `Enter adds the track "${expected}"`);
  const list = await tracks();
  check(list[list.length - 1] === expected, `the track list ends with "${expected}"`, list);
  await settle();
  return list.length - 1;
}
/** From the dialog's search: types `text`, then moves down to the row whose text is `row`. */
async function find(text, row) {
  await page.keyboard.type(text);
  // The list filters as the letters arrive: wait until it has the row and has stopped changing
  // (read too early, a later update moved the selection and reset the dialog's choices).
  let previous = null;
  const rows =
    (await poll(
      async () => {
        const now = (await items.allTextContents()).join("\n");
        const stable = now === previous && now.split("\n").includes(row);
        previous = now;
        return stable ? now.split("\n") : null;
      },
      { timeout: 5000, every: 150 },
    )) ?? (await items.allTextContents());
  const at = rows.indexOf(row);
  check(at >= 0, `the search "${text}" lists ${row}`, rows);
  for (let k = 0; k < at; k++) await page.keyboard.press("ArrowDown");
  check((await page.locator('.add-track-instruments [aria-selected="true"]').textContent()) === row, `the arrow keys reach ${row}`);
}
/** The sound and the inserts the engine has for a track. */
const engine = async (track) => {
  const sound = (await get("api/sounds")).tracks[track];
  const inserts = (await get("api/inserts")).tracks[track].map((i) => i.amp?.preset ?? i.name);
  return { choice: sound.choice, plays: sound.plays, bank: sound.bank, inserts };
};
/** The Sound section of the Edit panel for the selected track: its choice and the preset list. */
async function soundSection(name) {
  await page.locator('.edit-tabs [data-tab="track"]').click();
  const section = page.locator("fieldset.sound");
  await poll(async () => ((await section.locator("legend").textContent().catch(() => "")) ?? "").includes(name), { timeout: 10000 });
  const choice = await poll(() => section.locator("input:checked").getAttribute("value").catch(() => null), { timeout: 10000 });
  const preset = section.locator(".sound-preset select");
  const shown = (await preset.count()) === 1 ? await preset.evaluate((s) => s.selectedOptions[0]?.textContent) : null;
  return { choice, preset: shown };
}

const start = (await tracks()).length;

// ---- Opening, closing and typing --------------------------------------------------------------

// The search palette's "Add track" opens the same dialog.
await focusScore();
await page.keyboard.press("Control+k");
await page.keyboard.type("add track");
await page.keyboard.press("Enter");
await dialog.waitFor({ timeout: 5000 });
check(await dialog.evaluate((d) => d.open && d.matches(":modal")), "Ctrl+K, Add track: opens the dialog, modal");
check(await page.evaluate(() => document.activeElement?.id === "add-track-search"), "the search field has the focus");
check((await page.locator("#add-track-name").inputValue()) === "Clean guitar", "the name is prefilled with the instrument's: an electric guitar to start with");
check((await page.locator("#add-track-amp").inputValue()) === "clean", "the amp picker starts on the instrument's preset");
check((await page.locator("#add-track-short-name").inputValue()) === "E.Gtr.", "the short name is the instrument's abbreviation, not the name's first letters (#573)");

// Typing here is not the score's keys: a space doesn't play, and nothing else happens.
await page.keyboard.type("x z 1 p");
check((await page.locator("#add-track-search").inputValue()) === "x z 1 p", "typing goes into the search");
check(!(await playing()), "a space doesn't start playing");
check((await items.count()) === 0 && (await page.locator(".add-track-none").count()) === 1, "nothing matches: the list says so");
await page.keyboard.press("Enter");
check(await dialog.isVisible(), "Enter with nothing found adds nothing");
check((await tracks()).length === start, "and the song has no new track");
await page.keyboard.press("Escape");
check((await dialog.waitFor({ state: "detached", timeout: 5000 }).then(() => true, () => false)), "Escape closes the dialog (also with text in the search)");
check((await tracks()).length === start && !(await playing()), "closing it changes nothing");
check(await page.evaluate(() => document.activeElement !== null && document.activeElement !== document.body), "the focus isn't lost");

// Cancel closes it too.
await openFromPanel();
await page.locator("#add-track-cancel").click();
await dialog.waitFor({ state: "detached", timeout: 5000 });
check((await dialog.count()) === 0 && (await tracks()).length === start, "Cancel closes the dialog without a track");

// The families: arrow keys in their list choose the instruments shown.
await openFromPanel();
await page.locator("#add-track-families").focus();
await page.keyboard.press("ArrowDown");
check((await page.locator("#add-track-families [aria-selected=true]").textContent()) === "Bass", "ArrowDown in the families goes to Bass");
check((await items.allTextContents())[0] === "Acoustic bass", "and the instruments are the bass family's", await items.allTextContents());
await page.locator("#add-track-families [data-family=strings]").click();
check((await items.allTextContents()).includes("Violin"), "a click on a family shows its instruments");
await page.keyboard.press("Escape");

// ---- A violin ---------------------------------------------------------------------------------

await openFromPanel();
await find("violin", "ViolinStrings");
check((await page.locator("#add-track-name").inputValue()) === "Violin", "the name follows the instrument");
check((await page.locator("#add-track-short-name").inputValue()) === "Vln.", "the short name follows it too");
check((await page.locator("#add-track-amp").count()) === 0, "a violin has no amp picker");
const violin = await finish("Violin");
const shortNameOf = async (track) => (await page.evaluate(async (t) => (await window.taktloft.editorApi.inspectTrackBar(t, 0))?.track?.shortName, track));
check((await shortNameOf(violin)) === "Vln.", "the new track has the short name Vln.", await shortNameOf(violin));
// The Edit panel's track follows the cursor, which the dialog put on the new track; the store
// catches up when typing pauses.
check((await poll(async () => (await selected()) === violin, { timeout: 5000 })) !== null, "the new track is selected");
check(JSON.stringify(await engine(violin)) === JSON.stringify({ choice: "soundfont", plays: "soundfont", bank: 0, inserts: [] }), "it plays the SoundFont, bank 0, no amp", await engine(violin));
const violinUi = await soundSection("Violin");
check(violinUi.choice === "soundfont", "the Sound section has the SoundFont chosen", violinUi);

// ---- Violins Pizzicato: a variation of the SoundFont -----------------------------------------

await openFromPanel();
await find("violins pizz", "Pizzicato stringsViolins Pizzicato");
check((await page.locator("#add-track-variation").evaluate((s) => s.selectedOptions[0].textContent)) === "Violins Pizzicato", "the variation list names the hit");
const pizzicato = await finish("Pizzicato strings");
const pizzicatoSound = await engine(pizzicato);
check(pizzicatoSound.choice === "soundfont" && pizzicatoSound.bank === 20 && pizzicatoSound.inserts.length === 0, "the track plays the SoundFont's bank 20", pizzicatoSound);
check((await page.evaluate(async (t) => (await window.taktloft.editorApi.inspectTrackBar(t, 0))?.track?.instrument.program, pizzicato)) === 45, "of the program Pizzicato Strings (45)");
const pizzicatoUi = await soundSection("Pizzicato strings");
check(pizzicatoUi.choice === "soundfont" && pizzicatoUi.preset === "Violins Pizzicato", "the Sound section names Violins Pizzicato", pizzicatoUi);

// ---- An overdriven guitar with the High gain amp: one undo step ------------------------------

await openFromPanel();
await find("overdriven", "Overdriven guitarGuitar");
check((await page.locator("#add-track-amp").inputValue()) === "crunch", "an overdriven guitar's amp starts on Crunch");
const ampOptions = await page.locator("#add-track-amp option").allTextContents();
check(ampOptions.join() === "Clean,Crunch,High gain,Bass,No amp", "the amp picker offers the four presets and No amp", ampOptions);
await page.locator("#add-track-amp").selectOption("high-gain");
await page.locator("#add-track-name").fill("Lead");
await page.locator("#add-track-short-name").fill("Ld.");
const lead = await finish("Lead");
const leadSound = await engine(lead);
check((await shortNameOf(lead)) === "Ld.", "a short name typed in the dialog is the track's", await shortNameOf(lead));
check(leadSound.choice === "guitar" && leadSound.plays === "guitar" && leadSound.bank === 0, "it plays Taktloft's DI guitar", leadSound);
check(leadSound.inserts.join() === "high-gain", "its first insert is the amp on High gain", leadSound.inserts);
const leadUi = await soundSection("Lead");
check(leadUi.choice === "guitar", "the Sound section has Taktloft DI chosen", leadUi);
// One undo takes the track and its amp away; redo brings both back.
await focusScore();
await page.keyboard.press("Control+z");
await settle();
check((await tracks()).length === lead && (await get("api/inserts")).tracks.length === lead, "one undo removes the track and its amp");
await page.keyboard.press("Control+Shift+z");
await settle();
check((await tracks()).length === lead + 1 && (await engine(lead)).inserts.join() === "high-gain", "redo brings the track back with the amp on High gain");

// ---- A bass without an amp ------------------------------------------------------------------

await openFromPanel();
await find("finger", "Finger bassBass");
check((await page.locator("#add-track-amp").inputValue()) === "bass", "a bass's amp starts on Bass");
await page.locator("#add-track-amp").selectOption("none");
const bass = await finish("Finger bass");
const bassSound = await engine(bass);
check(bassSound.choice === "guitar" && bassSound.inserts.length === 0, "the bass plays the DI without an amp insert", bassSound);

// ---- The Rock Kit and the Jazz kit ----------------------------------------------------------

await openFromPanel();
await page.locator("#add-track-families [data-family=drums]").click();
check((await items.allTextContents()).join() === "Drum kit", "the drums family has the drum kit");
const kitOptions = await page.locator("#add-track-variation option").allTextContents();
check(kitOptions[0] === "Taktloft Rock Kit" && kitOptions.length === 38 && kitOptions.includes("Jazz"), `the kits: the Rock Kit and the SoundFont's 37 (${kitOptions.length})`);
check((await page.locator("#add-track-amp").count()) === 0, "drums have no amp picker");
await page.locator("#add-track-name").fill("Rock drums");
const rock = await finish("Rock drums");
const rockSound = await engine(rock);
check(rockSound.choice === "kit" && rockSound.bank === 0 && rockSound.inserts.length === 0, "the Rock Kit track plays the Taktloft Rock Kit", rockSound);
check((await soundSection("Rock drums")).choice === "kit", "the Sound section has the Rock Kit chosen");

await openFromPanel();
await find("jazz", "Drum kitJazz");
check((await page.locator("#add-track-variation").evaluate((s) => s.selectedOptions[0].textContent)) === "Jazz", "the kit list names Jazz");
await page.locator("#add-track-name").fill("Jazz drums");
const jazz = await finish("Jazz drums");
const jazzSound = await engine(jazz);
check(jazzSound.choice === "soundfont" && jazzSound.bank === 32, "the Jazz kit track plays the SoundFont's kit 32", jazzSound);
const jazzUi = await soundSection("Jazz drums");
check(jazzUi.choice === "soundfont" && jazzUi.preset === "Jazz", "the Sound section has the SoundFont and the Jazz kit", jazzUi);

// ---- The track list shows all of them ---------------------------------------------------------

check(
  (await tracks()).slice(start).join() === "Violin,Pizzicato strings,Lead,Finger bass,Rock drums,Jazz drums",
  "the track list has the six new tracks in order",
  await tracks(),
);
check(errors.length === 0, "no page errors", errors);

await browser.close();
console.log(failed === 0 ? "all checks passed" : `${failed} checks failed`);
process.exit(failed === 0 ? 0 : 1);
